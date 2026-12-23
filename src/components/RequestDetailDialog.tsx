import { useEffect, useRef } from "react";
import { ShieldBan, CheckCircle2, X } from "lucide-react";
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

export function RequestDetailDialog({
  entry,
  onClose,
  onQuickRule,
  dict,
}: RequestDetailDialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  useDialogLightDismiss(ref);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (entry && !dialog.open) dialog.showModal();
    if (!entry && dialog.open) dialog.close();
  }, [entry]);

  return (
    <dialog
      ref={ref}
      aria-labelledby="req-detail-title"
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
              marginBottom: 14,
            }}
          >
            {entry.url}
          </div>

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
