import { useEffect, useState } from "react";
import {
  Plus,
  RefreshCw,
  Search,
  Trash2,
  AppWindow,
  ShieldCheck,
  ShieldBan,
  Lock,
  ChevronLeft,
  ChevronRight,
} from "lucide-react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type { Dict } from "../i18n/zh-CN";
import type { ManagedApp } from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";

interface AppManagementPageProps {
  dict: Dict;
  apps: ManagedApp[];
  onRefresh: () => void;
  onUpdateApp: (
    exeName: string,
    exePath: string,
    filterTraffic: boolean,
    filterHttps: boolean
  ) => void;
  onRemoveApp: (exeName: string) => void;
}

export function AppManagementPage({
  dict,
  apps,
  onRefresh,
  onUpdateApp,
  onRemoveApp,
}: AppManagementPageProps) {
  const [query, setQuery] = useState("");
  const [selectedExe, setSelectedExe] = useState<string | null>(null);

  useEffect(() => {
    onRefresh();
  }, [onRefresh]);

  const handleAddApp = async () => {
    try {
      const selected = await openDialog({
        multiple: false,
        filters: [{ name: "Executable", extensions: ["exe"] }],
      });
      if (typeof selected === "string" && selected) {
        const parts = selected.split(/[/\\]/);
        const exeName = parts[parts.length - 1];
        onUpdateApp(exeName, selected, true, true);
      }
    } catch {
      // user canceled
    }
  };

  const selectedApp = selectedExe
    ? apps.find((a) => a.exeName.toLowerCase() === selectedExe.toLowerCase()) ?? null
    : null;

  // AdGuard v8.0 App Detail Subview (matches official stats_app.png)
  if (selectedApp) {
    const letter = (selectedApp.displayName || selectedApp.exeName || "?").charAt(0).toUpperCase();
    return (
      <div style={{ maxWidth: 820 }}>
        <button
          type="button"
          className="subpage-back"
          onClick={() => setSelectedExe(null)}
        >
          <ChevronLeft size={15} />
          <span>{dict.apps.back}</span>
        </button>

        <div className="page-header" style={{ alignItems: "center" }}>
          <div className="inline-row" style={{ gap: 14 }}>
            <div
              style={{
                width: 44,
                height: 44,
                borderRadius: 12,
                background: "var(--accent-soft)",
                color: "var(--accent)",
                fontWeight: 700,
                fontSize: 18,
                display: "grid",
                placeItems: "center",
              }}
            >
              {letter}
            </div>
            <div>
              <h1 className="page-title" style={{ fontSize: 22 }}>
                {selectedApp.displayName}
              </h1>
              <p className="page-subtitle mono selectable" style={{ fontSize: 12 }}>
                {selectedApp.exePath || selectedApp.exeName}
              </p>
            </div>
          </div>
          <button
            type="button"
            className="btn btn-danger btn-sm"
            onClick={() => {
              onRemoveApp(selectedApp.exeName);
              setSelectedExe(null);
            }}
          >
            <Trash2 size={14} />
            {dict.apps.remove}
          </button>
        </div>

        <div className="stack-sm">
          <div className="ag-row" style={{ cursor: "default" }}>
            <span className="ag-row-icon">
              <ShieldBan size={20} />
            </span>
            <span className="ag-row-body">
              <span className="ag-row-title">{dict.apps.filterTraffic}</span>
              <span className="ag-row-desc" style={{ display: "block" }}>
                {dict.apps.filterTrafficDesc}
              </span>
            </span>
            <FluentToggle
              checked={selectedApp.filterTraffic}
              onChange={(v) =>
                onUpdateApp(selectedApp.exeName, selectedApp.exePath, v, selectedApp.filterHttps)
              }
              ariaLabel={dict.apps.filterTraffic}
            />
          </div>

          <div className="ag-row" style={{ cursor: "default" }}>
            <span className="ag-row-icon">
              <Lock size={20} />
            </span>
            <span className="ag-row-body">
              <span className="ag-row-title">{dict.apps.filterHttps}</span>
              <span className="ag-row-desc" style={{ display: "block" }}>
                {dict.apps.filterHttpsDesc}
              </span>
            </span>
            <FluentToggle
              checked={selectedApp.filterHttps}
              disabled={!selectedApp.filterTraffic}
              onChange={(v) =>
                onUpdateApp(selectedApp.exeName, selectedApp.exePath, selectedApp.filterTraffic, v)
              }
              ariaLabel={dict.apps.filterHttps}
            />
          </div>

          <div className="card" style={{ marginTop: 6 }}>
            <div className="inline-row" style={{ gap: 28 }}>
              <div>
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{dict.apps.requests}</div>
                <div className="mono" style={{ fontSize: 22, fontWeight: 700 }}>
                  {selectedApp.requestsCount.toLocaleString()}
                </div>
              </div>
              <div>
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{dict.apps.blocked}</div>
                <div className="mono" style={{ fontSize: 22, fontWeight: 700, color: "var(--danger)" }}>
                  {selectedApp.blockedCount.toLocaleString()}
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    );
  }

  const filtered = apps.filter((a) => {
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return (
      a.exeName.toLowerCase().includes(q) ||
      a.displayName.toLowerCase().includes(q) ||
      a.exePath.toLowerCase().includes(q)
    );
  });

  return (
    <div style={{ maxWidth: 860 }}>
      <div className="page-header">
        <div>
          <h1 className="page-title">{dict.apps.title}</h1>
          <p className="page-subtitle">{dict.apps.subtitle}</p>
        </div>
        <div className="inline-row">
          <button type="button" className="btn btn-sm" onClick={onRefresh}>
            <RefreshCw size={14} />
          </button>
          <button type="button" className="btn btn-primary btn-sm" onClick={handleAddApp}>
            <Plus size={14} />
            {dict.apps.addApp}
          </button>
        </div>
      </div>

      <div style={{ position: "relative", maxWidth: 380, marginBottom: 14 }}>
        <Search
          size={14}
          style={{
            position: "absolute",
            left: 11,
            top: "50%",
            transform: "translateY(-50%)",
            color: "var(--text-muted)",
          }}
        />
        <input
          type="text"
          className="input"
          style={{ width: "100%", paddingLeft: 32 }}
          placeholder={dict.apps.search}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </div>

      {filtered.length === 0 ? (
        <div className="card empty-state">
          <AppWindow size={32} style={{ opacity: 0.4 }} />
          <p>{dict.apps.empty}</p>
        </div>
      ) : (
        <div className="stack-sm">
          {filtered.map((app) => {
            const letter = (app.displayName || app.exeName || "?").charAt(0).toUpperCase();
            return (
              <button
                key={app.exeName}
                type="button"
                className="ag-row"
                onClick={() => setSelectedExe(app.exeName)}
              >
                <div
                  style={{
                    width: 36,
                    height: 36,
                    borderRadius: 10,
                    background: app.filterTraffic ? "var(--accent-soft)" : "var(--warning-soft)",
                    color: app.filterTraffic ? "var(--accent)" : "var(--warning)",
                    fontWeight: 700,
                    fontSize: 15,
                    display: "grid",
                    placeItems: "center",
                    flexShrink: 0,
                  }}
                >
                  {letter}
                </div>
                <div className="ag-row-body">
                  <div className="ag-row-title">
                    {app.displayName}
                    <span
                      className="mono"
                      style={{ fontSize: 11.5, color: "var(--text-muted)", fontWeight: 400 }}
                    >
                      {app.exeName}
                    </span>
                  </div>
                  <div className="ag-row-desc" style={{ color: app.filterTraffic ? "var(--text-secondary)" : "var(--warning)" }}>
                    {app.filterTraffic ? dict.apps.routed : dict.apps.bypassed} · {app.requestsCount}{" "}
                    {dict.apps.requests} · {app.blockedCount} {dict.apps.blocked}
                  </div>
                </div>
                <div className="inline-row" style={{ gap: 8 }}>
                  <ShieldCheck
                    size={16}
                    style={{ color: app.filterTraffic ? "var(--accent)" : "var(--text-muted)", opacity: app.filterTraffic ? 1 : 0.35 }}
                  />
                  <Lock
                    size={15}
                    style={{
                      color: app.filterTraffic && app.filterHttps ? "var(--accent)" : "var(--text-muted)",
                      opacity: app.filterTraffic && app.filterHttps ? 1 : 0.35,
                    }}
                  />
                </div>
                <ChevronRight size={17} className="ag-row-chevron" />
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
