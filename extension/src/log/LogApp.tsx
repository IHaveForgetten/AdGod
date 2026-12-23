import { useEffect, useMemo, useRef, useState } from "react";
import { Pause, Play, Trash2, X, ShieldBan, CheckCircle2 } from "lucide-react";
import type { FilteringLogEntry } from "../shared/types";
import { useExtTheme } from "../shared/useExtTheme";

export function LogApp() {
  const [logs, setLogs] = useState<FilteringLogEntry[]>([]);
  const [paused, setPaused] = useState(false);
  const [search, setSearch] = useState("");
  const [actionFilter, setActionFilter] = useState<"all" | "blocked" | "redirected" | "threat">("all");
  const [selected, setSelected] = useState<FilteringLogEntry | null>(null);
  const dialogRef = useRef<HTMLDialogElement>(null);

  useExtTheme("system");

  useEffect(() => {
    const load = async () => {
      const res = await chrome.runtime.sendMessage({ type: "GET_LOGS" });
      if (res?.ok) setLogs(res.logs ?? []);
    };
    void load();

    const onChanged = (
      changes: Record<string, chrome.storage.StorageChange>,
      area: string
    ) => {
      if (area === "session" && changes.rg_logs && !paused) {
        setLogs((changes.rg_logs.newValue as FilteringLogEntry[]) ?? []);
      }
    };
    chrome.storage.onChanged.addListener(onChanged);
    return () => chrome.storage.onChanged.removeListener(onChanged);
  }, [paused]);

  useEffect(() => {
    const d = dialogRef.current;
    if (!d) return;
    if (selected && !d.open) d.showModal();
    if (!selected && d.open) d.close();
  }, [selected]);

  const visible = useMemo(() => {
    const q = search.trim().toLowerCase();
    return logs.filter((entry) => {
      if (actionFilter !== "all" && entry.action !== actionFilter) return false;
      if (!q) return true;
      return (
        entry.url.toLowerCase().includes(q) ||
        entry.domain.toLowerCase().includes(q) ||
        entry.company.toLowerCase().includes(q) ||
        entry.rulesetId.toLowerCase().includes(q)
      );
    });
  }, [logs, actionFilter, search]);

  const quickRule = async (rule: string) => {
    await chrome.runtime.sendMessage({ type: "ADD_QUICK_RULE", rule, comment: "From Filtering Log" });
    setSelected(null);
  };

  return (
    <div style={{ padding: 20, maxWidth: 1280, margin: "0 auto" }}>
      <div className="row" style={{ marginBottom: 14 }}>
        <h1 style={{ margin: 0, fontSize: 20 }}>AdGod 实时过滤日志</h1>
        <div className="spacer" />
        <button type="button" className="btn btn-sm" onClick={() => setPaused((p) => !p)}>
          {paused ? <Play size={14} /> : <Pause size={14} />}
          {paused ? "恢复" : "暂停"}
        </button>
        <button
          type="button"
          className="btn btn-sm"
          onClick={async () => {
            await chrome.runtime.sendMessage({ type: "CLEAR_LOGS" });
            setLogs([]);
          }}
        >
          <Trash2 size={14} />
          清空
        </button>
      </div>

      <div className="row" style={{ marginBottom: 12, flexWrap: "wrap" }}>
        <input
          type="text"
          className="input"
          style={{ width: 280 }}
          placeholder="搜索域名、URL、公司或规则集..."
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
        {(["all", "blocked", "redirected", "threat"] as const).map((f) => (
          <button
            key={f}
            type="button"
            className={`btn btn-sm${actionFilter === f ? " btn-primary" : ""}`}
            onClick={() => setActionFilter(f)}
          >
            {f.toUpperCase()}
          </button>
        ))}
        <div className="spacer" />
        <span className="mono" style={{ fontSize: 12, color: "var(--text-muted)" }}>
          {visible.length} entries
        </span>
      </div>

      <div className="table-wrap scroller" style={{ maxHeight: "calc(100vh - 140px)" }}>
        <table className="tbl">
          <thead>
            <tr>
              <th>Time</th>
              <th>Action</th>
              <th>Type</th>
              <th>URL</th>
              <th>Company</th>
              <th>Ruleset / ID</th>
            </tr>
          </thead>
          <tbody>
            {visible.map((e) => (
              <tr key={e.id} onClick={() => setSelected(e)}>
                <td className="mono" style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                  {new Date(e.timestampMs).toLocaleTimeString()}
                </td>
                <td>
                  <span
                    className={`badge ${
                      e.action === "threat"
                        ? "badge-warn"
                        : e.action === "redirected"
                          ? "badge-info"
                          : "badge-danger"
                    }`}
                  >
                    {e.action}
                  </span>
                </td>
                <td className="mono">{e.resourceType}</td>
                <td className="mono truncate" title={e.url}>
                  {e.url}
                </td>
                <td>{e.company}</td>
                <td className="mono" style={{ fontSize: 11.5 }}>
                  {e.rulesetId} #{e.ruleId}
                </td>
              </tr>
            ))}
            {visible.length === 0 && (
              <tr>
                <td colSpan={6} style={{ textAlign: "center", padding: 36, color: "var(--text-muted)" }}>
                  等待捕获规则命中事件...（在 unpacked 开发者模式下启用 declarativeNetRequestFeedback 即可实时记录）
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>

      <dialog ref={dialogRef} onClose={() => setSelected(null)}>
        <div className="dialog-head">
          <h2 style={{ margin: 0, fontSize: 15 }}>请求详情</h2>
          <button type="button" className="icon-btn" onClick={() => setSelected(null)}>
            <X size={16} />
          </button>
        </div>
        {selected && (
          <>
            <div className="dialog-body stack">
              <div className="card mono" style={{ padding: 10, wordBreak: "break-all", fontSize: 12 }}>
                {selected.url}
              </div>
              <div style={{ fontSize: 12.5 }}>
                <strong>Domain:</strong> <span className="mono">{selected.domain}</span>
              </div>
              <div style={{ fontSize: 12.5 }}>
                <strong>Company:</strong> {selected.company} ({selected.category})
              </div>
              <div style={{ fontSize: 12.5 }}>
                <strong>Ruleset:</strong> <span className="mono">{selected.rulesetId} #{selected.ruleId}</span>
              </div>
            </div>
            <div className="dialog-foot">
              <button
                type="button"
                className="btn btn-danger btn-sm"
                onClick={() => quickRule(`||${selected.domain}^`)}
              >
                <ShieldBan size={14} />
                屏蔽域名
              </button>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={() => quickRule(`@@||${selected.domain}^`)}
              >
                <CheckCircle2 size={14} />
                放行域名
              </button>
            </div>
          </>
        )}
      </dialog>
    </div>
  );
}
