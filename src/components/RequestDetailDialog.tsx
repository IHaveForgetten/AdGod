import { useEffect, useRef, useState } from "react";
import { ShieldBan, CheckCircle2, X, Copy, Check } from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type { FilterLogEvent } from "../types/ipc";
import { formatBytes } from "../types/ipc";
import { useDialogLightDismiss } from "../utils/dialog";

interface RequestDetailDialogProps {
  entry: FilterLogEvent | null;
  onClose: () => void;
  onQuickRule: (rule: string, comment?: string) => void;
  dict: Dict;
}

type DetailTab = "overview" | "reqHeaders" | "respHeaders";

export function RequestDetailDialog({
  entry,
  onClose,
  onQuickRule,
  dict,
}: RequestDetailDialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const [tab, setTab] = useState<DetailTab>("overview");
  const [copied, setCopied] = useState(false);
  useDialogLightDismiss(ref);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (entry) {
      setTab("overview");
      setCopied(false);
      if (!dialog.open) dialog.showModal();
    } else if (dialog.open) {
      dialog.close();
    }
  }, [entry]);

  const reqHeaders = entry?.requestHeaders ?? [];
  const respHeaders = entry?.responseHeaders ?? [];

  const handleCopyHeaders = async (list: [string, string][]) => {
    try {
      const text = list.map(([k, v]) => `${k}: ${v}`).join("\n");
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // ignore clipboard errors
    }
  };

  return (
    <dialog
      ref={ref}
      aria-labelledby="req-detail-title"
      style={{ maxWidth: 680, width: "min(680px, 94vw)" }}
      {...({ closedby: "any" } as Record<string, string>)}
      onClose={onClose}
    >
      <div className="dialog-header">
        <h1 id="req-detail-title" className="dialog-title">
          {dict.log.detailTitle}
        </h1>
        <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
          <X size={16} />
        </button>
      </div>

      {entry && (
        <div className="dialog-body">
          <div
            className="mono selectable"
            style={{
              padding: "10px 12px",
              borderRadius: "var(--radius-sm)",
              background: "var(--bg-card-subtle)",
              border: "1px solid var(--border)",
              wordBreak: "break-all",
              fontSize: 12,
              marginBottom: 12,
            }}
          >
            {entry.url}
          </div>

          <div className="tablist" role="tablist" style={{ marginBottom: 12 }}>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "overview"}
              className="tab-btn"
              onClick={() => setTab("overview")}
            >
              {dict.log.tabOverview}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "reqHeaders"}
              className="tab-btn"
              onClick={() => setTab("reqHeaders")}
            >
              {dict.log.tabReqHeaders} ({reqHeaders.length})
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "respHeaders"}
              className="tab-btn"
              onClick={() => setTab("respHeaders")}
            >
              {dict.log.tabRespHeaders} ({respHeaders.length})
            </button>
          </div>

          {tab === "overview" && (
            <>
              <div className="grid-2" style={{ gap: 10, fontSize: 12.5 }}>
                <div>
                  <div style={{ color: "var(--text-muted)" }}>Status</div>
                  <div style={{ fontWeight: 600, marginTop: 2 }}>{entry.status.toUpperCase()} {entry.statusCode ?? ""}</div>
                </div>
                <div>
                  <div style={{ color: "var(--text-muted)" }}>Protocol / Method</div>
                  <div className="mono" style={{ marginTop: 2 }}>{entry.protocol} / {entry.method}</div>
                </div>
                <div>
                  <div style={{ color: "var(--text-muted)" }}>App</div>
                  <div style={{ marginTop: 2 }}>{entry.appName}</div>
                </div>
                <div>
                  <div style={{ color: "var(--text-muted)" }}>Company / Category</div>
                  <div style={{ marginTop: 2 }}>{entry.company} · {entry.category}</div>
                </div>
                <div>
                  <div style={{ color: "var(--text-muted)" }}>Type / Latency</div>
                  <div className="mono" style={{ marginTop: 2 }}>{entry.requestType} · {entry.durationMs} ms</div>
                </div>
                <div>
                  <div style={{ color: "var(--text-muted)" }}>Bytes Saved</div>
                  <div className="mono" style={{ marginTop: 2 }}>{formatBytes(entry.bytesSaved)}</div>
                </div>
              </div>

              {entry.rule && (
                <div style={{ marginTop: 14 }}>
                  <div style={{ fontSize: 12, color: "var(--text-muted)", marginBottom: 4 }}>
                    Matched Rule ({entry.filterList ?? "Engine"})
                  </div>
                  <div
                    className="mono selectable"
                    style={{
                      padding: "8px 10px",
                      borderRadius: "var(--radius-sm)",
                      background: "var(--danger-soft)",
                      color: "var(--danger)",
                      fontSize: 12,
                      wordBreak: "break-all",
                    }}
                  >
                    {entry.rule}
                  </div>
                </div>
              )}

              {entry.stealthActions.length > 0 && (
                <div style={{ marginTop: 14 }}>
                  <div style={{ fontSize: 12, color: "var(--text-muted)", marginBottom: 4 }}>
                    Stealth / Injection Actions
                  </div>
                  <div className="stack-sm">
                    {entry.stealthActions.map((a, i) => (
                      <div
                        key={i}
                        style={{
                          padding: "6px 10px",
                          borderRadius: "var(--radius-sm)",
                          background: "var(--info-soft)",
                          color: "var(--info)",
                          fontSize: 12,
                        }}
                      >
                        {a}
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </>
          )}

          {(tab === "reqHeaders" || tab === "respHeaders") && (() => {
            const list = tab === "reqHeaders" ? reqHeaders : respHeaders;
            if (list.length === 0) {
              return (
                <div style={{ padding: "22px 12px", textAlign: "center", fontSize: 12.5, color: "var(--text-muted)" }}>
                  {dict.log.noHeaders}
                </div>
              );
            }
            return (
              <div>
                <div className="inline-row" style={{ justifyContent: "flex-end", marginBottom: 8 }}>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => handleCopyHeaders(list)}
                  >
                    {copied ? <Check size={13} /> : <Copy size={13} />}
                    {copied ? dict.log.headersCopied : dict.log.copyHeaders}
                  </button>
                </div>
                <div
                  style={{
                    maxHeight: 280,
                    overflowY: "auto",
                    border: "1px solid var(--border)",
                    borderRadius: "var(--radius-sm)",
                    background: "var(--bg-card-subtle)",
                  }}
                >
                  <table className="data-table" style={{ fontSize: 11.5 }}>
                    <tbody>
                      {list.map(([k, v], i) => (
                        <tr key={`${k}-${i}`} style={{ cursor: "default" }}>
                          <td
                            className="mono selectable"
                            style={{
                              width: 190,
                              fontWeight: 600,
                              color: "var(--accent)",
                              verticalAlign: "top",
                              wordBreak: "break-word",
                            }}
                          >
                            {k}
                          </td>
                          <td className="mono selectable" style={{ wordBreak: "break-all" }}>
                            {v}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            );
          })()}
        </div>
      )}

      {entry && (
        <div className="dialog-footer">
          <button
            type="button"
            className="btn btn-danger btn-sm"
            onClick={() => {
              onQuickRule(`||${entry.domain}^`, "Blocked from Filtering Log");
              onClose();
            }}
          >
            <ShieldBan size={14} />
            {dict.log.blockDomain}
          </button>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => {
              onQuickRule(`||${entry.url.replace(/^https?:\/\//, "")}`, "Exact URL blocked");
              onClose();
            }}
          >
            {dict.log.blockUrl}
          </button>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={() => {
              onQuickRule(`@@||${entry.domain}^`, "Allowed from Filtering Log");
              onClose();
            }}
          >
            <CheckCircle2 size={14} />
            {dict.log.allowDomain}
          </button>
        </div>
      )}
    </dialog>
  );
}
