import { useState } from "react";
import {
  CheckCircle2,
  AlertTriangle,
  Download,
  RefreshCw,
  Trash2,
  ShieldCheck,
  RotateCcw,
  Plus,
} from "lucide-react";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { enable as enableAutostart, disable as disableAutostart } from "@tauri-apps/plugin-autostart";
import type { Dict } from "../i18n/zh-CN";
import type {
  AppSettings,
  DashboardSnapshot,
  NetworkSettings,
  ThemeMode,
} from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";

interface SettingsPageProps {
  dict: Dict;
  snapshot: DashboardSnapshot;
  osDark: boolean;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onUpdateNetwork: (next: NetworkSettings) => Promise<void>;
  onThemeChange: (mode: ThemeMode) => void;
  onInstallCa: () => Promise<void>;
  onUninstallCa: () => Promise<void>;
  onRegenerateCa: () => Promise<void>;
  onExportCa: (path: string) => Promise<void>;
  onSetFirefoxRoots: (enabled: boolean) => Promise<void>;
  onClearPinned: () => Promise<void>;
  onExportDiagnostics: (path: string) => Promise<void>;
  onEmergencyResetProxy: () => Promise<void>;
}

type SettingsTab = "general" | "network" | "support";

export function SettingsPage({
  dict,
  snapshot,
  osDark,
  onSaveSettings,
  onUpdateNetwork,
  onThemeChange,
  onInstallCa,
  onUninstallCa,
  onRegenerateCa,
  onExportCa,
  onSetFirefoxRoots,
  onClearPinned,
  onExportDiagnostics,
  onEmergencyResetProxy,
}: SettingsPageProps) {
  const [tab, setTab] = useState<SettingsTab>("general");
  const { settings, certStatus } = snapshot;
  const [portInput, setPortInput] = useState(String(settings.network.proxyPort));
  const [newExcl, setNewExcl] = useState("");

  const patchGeneral = (partial: Partial<AppSettings["general"]>) => {
    onSaveSettings({
      ...settings,
      general: { ...settings.general, ...partial },
    });
  };

  const handleAutostart = async (next: boolean) => {
    try {
      if (next) await enableAutostart();
      else await disableAutostart();
    } catch {
      // ignore in dev
    }
    patchGeneral({ autostart: next });
  };

  const handleExportCa = async () => {
    try {
      const target = await saveDialog({
        defaultPath: "adgod-ca.crt",
        filters: [{ name: "Certificate", extensions: ["crt", "pem"] }],
      });
      if (target) await onExportCa(target);
    } catch {
      // canceled
    }
  };

  const handleExportDiag = async () => {
    try {
      const target = await saveDialog({
        defaultPath: `adgod-diagnostics-${Date.now()}.json`,
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (target) await onExportDiagnostics(target);
    } catch {
      // canceled
    }
  };

  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">{dict.settings.title}</h1>
          <p className="page-subtitle">{dict.settings.subtitle}</p>
        </div>
      </div>

      <div className="tablist" role="tablist">
        {(["general", "network", "support"] as SettingsTab[]).map((t) => (
          <button
            key={t}
            type="button"
            role="tab"
            aria-selected={tab === t}
            className="tab-btn"
            onClick={() => setTab(t)}
          >
            {dict.settings.tabs[t]}
          </button>
        ))}
      </div>

      {tab === "general" && (
        <div role="tabpanel" className="stack-sm">
          <div className="card-row">
            <div>
              <div className="row-title">{dict.settings.theme}</div>
              <div className="row-desc">
                {dict.settings.themeSystem} ({osDark ? dict.settings.themeDark : dict.settings.themeLight})
              </div>
            </div>
            <div className="segmented">
              {(
                [
                  ["system", dict.settings.themeSystem],
                  ["light", dict.settings.themeLight],
                  ["dark", dict.settings.themeDark],
                ] as Array<[ThemeMode, string]>
              ).map(([mode, label]) => (
                <button
                  key={mode}
                  type="button"
                  className={settings.general.theme === mode ? "active" : ""}
                  onClick={() => {
                    onThemeChange(mode);
                    patchGeneral({ theme: mode });
                  }}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div className="card-row">
            <div className="row-title">{dict.settings.language}</div>
            <div className="segmented">
              <button
                type="button"
                className={settings.general.language === "zh-CN" ? "active" : ""}
                onClick={() => patchGeneral({ language: "zh-CN" })}
              >
                简体中文
              </button>
              <button
                type="button"
                className={settings.general.language === "en-US" ? "active" : ""}
                onClick={() => patchGeneral({ language: "en-US" })}
              >
                English
              </button>
            </div>
          </div>

          <div className="card-row">
            <div className="row-title">{dict.settings.autostart}</div>
            <FluentToggle
              checked={settings.general.autostart}
              onChange={handleAutostart}
              ariaLabel={dict.settings.autostart}
            />
          </div>

          <div className="card-row">
            <div className="row-title">{dict.settings.closeToTray}</div>
            <FluentToggle
              checked={settings.general.closeToTray}
              onChange={(v) => patchGeneral({ closeToTray: v })}
              ariaLabel={dict.settings.closeToTray}
            />
          </div>

          <div className="card-row">
            <div className="row-title">{dict.settings.startMinimized}</div>
            <FluentToggle
              checked={settings.general.startMinimized}
              onChange={(v) => patchGeneral({ startMinimized: v })}
              ariaLabel={dict.settings.startMinimized}
            />
          </div>
        </div>
      )}

      {tab === "network" && (
        <div role="tabpanel" className="stack-sm">
          <div className="card">
            <div className="inline-row" style={{ marginBottom: 10 }}>
              <span
                className="metric-icon-box"
                style={{
                  width: 38,
                  height: 38,
                  borderRadius: 10,
                  background: certStatus.installed ? "var(--accent-soft)" : "var(--warning-soft)",
                  color: certStatus.installed ? "var(--accent)" : "var(--warning)",
                }}
              >
                {certStatus.installed ? <CheckCircle2 size={20} /> : <AlertTriangle size={20} />}
              </span>
              <div>
                <div className="row-title">{dict.settings.caTitle}</div>
                <div className="row-desc">
                  {certStatus.installed ? dict.settings.caInstalled : dict.settings.caNotInstalled}
                </div>
              </div>
              <div className="spacer" />
              {!certStatus.installed ? (
                <button type="button" className="btn btn-primary btn-sm" onClick={onInstallCa}>
                  <ShieldCheck size={14} />
                  {dict.settings.caInstall}
                </button>
              ) : (
                <button type="button" className="btn btn-danger btn-sm" onClick={onUninstallCa}>
                  <Trash2 size={14} />
                  {dict.settings.caUninstall}
                </button>
              )}
            </div>

            <div className="mono" style={{ fontSize: 11.5, color: "var(--text-muted)", marginBottom: 10 }}>
              FP: {certStatus.fingerprint}
            </div>

            <div className="inline-row" style={{ gap: 8, flexWrap: "wrap", marginBottom: 12 }}>
              <button type="button" className="btn btn-sm" onClick={handleExportCa}>
                <Download size={14} />
                {dict.settings.caExport}
              </button>
              <button type="button" className="btn btn-sm" onClick={onRegenerateCa}>
                <RefreshCw size={14} />
                {dict.settings.caRegen}
              </button>
            </div>
            <div
              className="inline-row"
              style={{
                paddingTop: 10,
                borderTop: "1px solid var(--border)",
                gap: 12,
              }}
            >
              <div style={{ flex: 1 }}>
                <div className="row-title" style={{ fontSize: 13 }}>
                  {dict.settings.firefoxTrust}
                </div>
                <div className="row-desc">{dict.settings.firefoxTrustDesc}</div>
              </div>
              <FluentToggle
                checked={certStatus.firefoxRootsEnabled}
                onChange={onSetFirefoxRoots}
                ariaLabel={dict.settings.firefoxTrust}
              />
            </div>
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.settings.httpsFiltering}</div>
              <div className="row-desc">{dict.settings.httpsFilteringDesc}</div>
            </div>
            <FluentToggle
              checked={settings.network.httpsFiltering}
              onChange={(v) => onUpdateNetwork({ ...settings.network, httpsFiltering: v })}
              ariaLabel={dict.settings.httpsFiltering}
            />
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.settings.httpsBrowsersOnly}</div>
              <div className="row-desc">{dict.settings.httpsBrowsersOnlyDesc}</div>
            </div>
            <FluentToggle
              checked={settings.network.httpsBrowsersOnly}
              onChange={(v) => onUpdateNetwork({ ...settings.network, httpsBrowsersOnly: v })}
              ariaLabel={dict.settings.httpsBrowsersOnly}
            />
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.settings.builtinExclusions}</div>
              <div className="row-desc">{dict.settings.builtinExclusionsDesc}</div>
            </div>
            <FluentToggle
              checked={settings.network.useBuiltinHttpsExclusions}
              onChange={(v) =>
                onUpdateNetwork({ ...settings.network, useBuiltinHttpsExclusions: v })
              }
              ariaLabel={dict.settings.builtinExclusions}
            />
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.settings.manageProxy}</div>
              <div className="row-desc">{dict.settings.manageProxyDesc}</div>
            </div>
            <FluentToggle
              checked={settings.network.manageSystemProxy}
              onChange={(v) => onUpdateNetwork({ ...settings.network, manageSystemProxy: v })}
              ariaLabel={dict.settings.manageProxy}
            />
          </div>

          <div className="card-row">
            <div className="row-title">{dict.settings.bypassPinned}</div>
            <FluentToggle
              checked={settings.network.bypassPinnedCerts}
              onChange={(v) => onUpdateNetwork({ ...settings.network, bypassPinnedCerts: v })}
              ariaLabel={dict.settings.bypassPinned}
            />
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.settings.proxyPort}</div>
              <div className="row-desc mono">
                Current system proxy: {snapshot.activeSystemProxy ?? "Direct (Off)"}
              </div>
            </div>
            <div className="inline-row">
              <input
                type="number"
                className="input mono"
                style={{ width: 98 }}
                value={portInput}
                onChange={(e) => setPortInput(e.target.value)}
              />
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => {
                  const p = Number(portInput);
                  if (p > 1024 && p < 65535) {
                    onUpdateNetwork({ ...settings.network, proxyPort: p });
                  }
                }}
              >
                {dict.adBlocker.save}
              </button>
            </div>
          </div>

          <div className="card">
            <div className="row-title" style={{ marginBottom: 4 }}>
              {dict.settings.exclusionsTitle}
            </div>
            <div className="row-desc" style={{ marginBottom: 10 }}>
              {dict.settings.exclusionsDesc}
            </div>
            <div className="tag-list" style={{ marginBottom: 10 }}>
              {settings.network.httpsExclusions.map((ex) => (
                <span key={ex} className="tag">
                  {ex}
                  <button
                    type="button"
                    onClick={() =>
                      onUpdateNetwork({
                        ...settings.network,
                        httpsExclusions: settings.network.httpsExclusions.filter((x) => x !== ex),
                      })
                    }
                  >
                    ×
                  </button>
                </span>
              ))}
            </div>
            <div className="inline-row">
              <input
                type="text"
                className="input mono"
                style={{ width: 240 }}
                placeholder="*.bank.example.com"
                value={newExcl}
                onChange={(e) => setNewExcl(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && newExcl.trim()) {
                    onUpdateNetwork({
                      ...settings.network,
                      httpsExclusions: Array.from(
                        new Set([...settings.network.httpsExclusions, newExcl.trim()])
                      ),
                    });
                    setNewExcl("");
                  }
                }}
              />
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => {
                  if (newExcl.trim()) {
                    onUpdateNetwork({
                      ...settings.network,
                      httpsExclusions: Array.from(
                        new Set([...settings.network.httpsExclusions, newExcl.trim()])
                      ),
                    });
                    setNewExcl("");
                  }
                }}
              >
                <Plus size={14} />
                {dict.adBlocker.add}
              </button>
            </div>
          </div>

          {snapshot.pinnedHosts.length > 0 && (
            <div className="card">
              <div className="inline-row" style={{ marginBottom: 8 }}>
                <div className="row-title">
                  {dict.settings.pinnedTitle} ({snapshot.pinnedHosts.length})
                </div>
                <div className="spacer" />
                <button type="button" className="btn btn-sm" onClick={onClearPinned}>
                  <Trash2 size={13} />
                  {dict.settings.clearPinned}
                </button>
              </div>
              <div className="tag-list">
                {snapshot.pinnedHosts.map((h) => (
                  <span key={h} className="tag">
                    {h}
                  </span>
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {tab === "support" && (
        <div role="tabpanel" className="stack-sm">
          <div className="card">
            <div className="row-title" style={{ marginBottom: 6 }}>
              {dict.settings.diagTitle}
            </div>
            <div className="row-desc" style={{ marginBottom: 12 }}>
              {dict.settings.resetProxyDesc}
            </div>
            <div className="inline-row" style={{ gap: 10 }}>
              <button type="button" className="btn btn-sm" onClick={handleExportDiag}>
                <Download size={14} />
                {dict.settings.exportDiag}
              </button>
              <button type="button" className="btn btn-danger btn-sm" onClick={onEmergencyResetProxy}>
                <RotateCcw size={14} />
                {dict.settings.resetProxy}
              </button>
            </div>
          </div>

          <div className="card">
            <div className="row-title">AdGod for Windows 11</div>
            <div className="row-desc" style={{ marginTop: 4 }}>
              Version 1.0.0 · Tauri v2 + Rust (Hyper 1 / Tokio-Rustls / Rcgen / Adblock-Rust / Hickory DNS / SQLite) + React 19
            </div>
            <div className="mono selectable" style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 10 }}>
              {dict.settings.dataDir}: {snapshot.dataDir}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
