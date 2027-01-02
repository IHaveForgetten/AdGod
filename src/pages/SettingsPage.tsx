import { useRef, useState } from "react";
import {
  CheckCircle2,
  AlertTriangle,
  Download,
  Upload,
  RefreshCw,
  Trash2,
  ShieldCheck,
  RotateCcw,
  Plus,
  Waypoints,
  Activity,
  Cpu,
} from "lucide-react";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import type { Dict } from "../i18n/zh-CN";
import type {
  AppSettings,
  DashboardSnapshot,
  NetworkSettings,
  OutboundProxySettings,
  ThemeMode,
  WebDavBackupEntry,
  WebDavBackupResult,
  WebDavDeleteResult,
  WebDavRestoreResult,
  WebDavSettings,
  WebDavSyncResult,
  WebDavTestResult,
} from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";
import { WebDavBackupCard } from "../components/WebDavBackupCard";
import pkg from "../../package.json";

interface SettingsPageProps {
  dict: Dict;
  snapshot: DashboardSnapshot;
  osDark: boolean;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onUpdateNetwork: (next: NetworkSettings) => Promise<void>;
  onUpdateOutbound: (next: OutboundProxySettings) => Promise<void>;
  onDetectProxy: () => Promise<string | null>;
  onTestUpstream: (uri: string) => Promise<number | null>;
  onThemeChange: (mode: ThemeMode) => void;
  onInstallCa: () => Promise<void>;
  onUninstallCa: () => Promise<void>;
  onRegenerateCa: () => Promise<void>;
  onExportCa: (path: string) => Promise<void>;
  onSetFirefoxRoots: (enabled: boolean) => Promise<void>;
  onClearPinned: () => Promise<void>;
  onDownloadWinDivert: () => Promise<void>;
  onRelaunchAdmin: () => Promise<void>;
  onConfigureAutostart: (enabled: boolean, elevated: boolean) => Promise<void>;
  onRerunOnboarding: () => void;
  onExportDiagnostics: (path: string) => Promise<void>;
  onExportPortableConfig: (path: string) => Promise<void>;
  onImportPortableConfig: (rawJson: string) => Promise<unknown>;
  onOpenHomeImport: (raw: string) => Promise<boolean>;
  onEmergencyResetProxy: () => Promise<void>;
  onSaveWebDav: (next: WebDavSettings) => Promise<boolean>;
  onTestWebDav: (draft: WebDavSettings) => Promise<WebDavTestResult | null>;
  onWebDavBackupNow: () => Promise<WebDavBackupResult | null>;
  onWebDavListBackups: () => Promise<WebDavBackupEntry[] | null>;
  onWebDavRestoreBackup: (
    fileName: string,
    decryptionPassword?: string
  ) => Promise<WebDavRestoreResult | null>;
  onWebDavDeleteBackup: (fileName: string) => Promise<WebDavDeleteResult | null>;
  onWebDavSyncNow: (encryptionPassword?: string) => Promise<WebDavSyncResult>;
  onWebDavResetSyncBaseline: () => Promise<boolean>;
}

type SettingsTab = "general" | "network" | "support";

export function SettingsPage({
  dict,
  snapshot,
  osDark,
  onSaveSettings,
  onUpdateNetwork,
  onUpdateOutbound,
  onDetectProxy,
  onTestUpstream,
  onThemeChange,
  onInstallCa,
  onUninstallCa,
  onRegenerateCa,
  onExportCa,
  onSetFirefoxRoots,
  onClearPinned,
  onDownloadWinDivert,
  onRelaunchAdmin,
  onConfigureAutostart,
  onRerunOnboarding,
  onExportDiagnostics,
  onExportPortableConfig,
  onImportPortableConfig,
  onOpenHomeImport,
  onEmergencyResetProxy,
  onSaveWebDav,
  onTestWebDav,
  onWebDavBackupNow,
  onWebDavListBackups,
  onWebDavRestoreBackup,
  onWebDavDeleteBackup,
  onWebDavSyncNow,
  onWebDavResetSyncBaseline,
}: SettingsPageProps) {
  const [tab, setTab] = useState<SettingsTab>("general");
  const { settings, certStatus, chainedUpstream, windivertStatus } = snapshot;
  const isMac = snapshot.platform === "macos";
  const ob = settings.outboundProxy;
  const [delay, setDelay] = useState(String(settings.general.releaseDelaySeconds));
  const [portInput, setPortInput] = useState(String(settings.network.proxyPort));
  const [manualProxyInput, setManualProxyInput] = useState(ob.manualProxy ?? "");
  const [detecting, setDetecting] = useState(false);
  const [testingUpstream, setTestingUpstream] = useState(false);
  const [downloadingWd, setDownloadingWd] = useState(false);
  const [newExcl, setNewExcl] = useState("");
  const portableFileRef = useRef<HTMLInputElement>(null);

  const patchGeneral = (partial: Partial<AppSettings["general"]>) => {
    onSaveSettings({
      ...settings,
      general: { ...settings.general, ...partial },
    });
  };

  const handleAutostart = async (next: boolean) => {
    await onConfigureAutostart(next, !isMac && settings.network.captureMode === "winDivert");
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

  const handleExportPortable = async () => {
    try {
      const target = await saveDialog({
        defaultPath: "adgod-config-v1.json",
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (target) await onExportPortableConfig(target);
    } catch {
      // canceled
    }
  };

  const handleImportPortableFile = async (file: File) => {
    const raw = (await file.text()).replace(/^\uFEFF/, "").trim();
    try {
      const parsed = JSON.parse(raw) as { type?: unknown };
      if (parsed && parsed.type === "adgod-home-connect") {
        await onOpenHomeImport(raw);
        return;
      }
    } catch {
      // fall through so Rust reports exact parse error
    }
    await onImportPortableConfig(raw);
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
            <div>
              <div className="inline-row" style={{ gap: 8 }}>
                <span className="row-title">
                  {isMac ? dict.settings.autostartMac : dict.settings.autostart}
                </span>
                {settings.general.autostart && (
                  <span
                    className={`badge ${
                      isMac || snapshot.autostartElevated ? "badge-allowed" : "badge-bypassed"
                    }`}
                  >
                    {isMac
                      ? dict.settings.autostartMacBadge
                      : snapshot.autostartElevated
                        ? dict.settings.autostartElevatedBadge
                        : dict.settings.autostartStandardBadge}
                  </span>
                )}
              </div>
              {!isMac && settings.network.captureMode === "winDivert" && (
                <div className="row-desc">{dict.settings.autostartWinDivertHint}</div>
              )}
            </div>
            <div className="inline-row" style={{ gap: 8 }}>
              {!isMac &&
                settings.general.autostart &&
                settings.network.captureMode === "winDivert" &&
                !snapshot.autostartElevated && (
                  <button
                    type="button"
                    className="btn btn-sm btn-primary"
                    onClick={() => onConfigureAutostart(true, true)}
                  >
                    <ShieldCheck size={13} />
                    {dict.settings.autostartUpgradeBtn}
                  </button>
                )}
              <FluentToggle
                checked={settings.general.autostart}
                onChange={handleAutostart}
                ariaLabel={isMac ? dict.settings.autostartMac : dict.settings.autostart}
              />
            </div>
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

          <div className="card-row">
            <div>
              <div className="row-title">{dict.settings.lightweightMode}</div>
              <div className="row-desc">{dict.settings.lightweightDesc}</div>
            </div>
            {settings.general.lightweightMode && (
              <form
                className="inline-row"
                style={{ flexShrink: 0 }}
                onSubmit={(event) => {
                  event.preventDefault();
                  patchGeneral({ releaseDelaySeconds: Number(delay) });
                }}
              >
                <label htmlFor="release-delay">{dict.settings.releaseDelay}</label>
                <input
                  id="release-delay"
                  type="number"
                  min={0}
                  max={4294967295}
                  required
                  className="input mono"
                  style={{ width: 82 }}
                  value={delay}
                  onChange={(event) => setDelay(event.target.value)}
                />
                <button type="submit" className="btn btn-sm"
                  disabled={delay === String(settings.general.releaseDelaySeconds)}>
                  {dict.adBlocker.save}
                </button>
              </form>
            )}
            <FluentToggle
              checked={settings.general.lightweightMode}
              onChange={(v) => patchGeneral({ lightweightMode: v })}
              ariaLabel={dict.settings.lightweightMode}
            />
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.settings.autoUpdateLabel}</div>
              <div className="row-desc">{dict.settings.autoUpdateDesc}</div>
            </div>
            <select
              className="select"
              style={{ width: 150 }}
              value={settings.general.autoUpdateFiltersHours}
              onChange={(e) => patchGeneral({ autoUpdateFiltersHours: Number(e.target.value) })}
            >
              <option value={0}>{dict.settings.autoUpdateOff}</option>
              <option value={6}>{dict.settings.autoUpdateEveryHours.replace("{h}", "6")}</option>
              <option value={12}>{dict.settings.autoUpdateEveryHours.replace("{h}", "12")}</option>
              <option value={24}>{dict.settings.autoUpdateEveryHours.replace("{h}", "24")}</option>
              <option value={48}>{dict.settings.autoUpdateEveryHours.replace("{h}", "48")}</option>
            </select>
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.settings.rerunOnboarding}</div>
              <div className="row-desc">{dict.settings.rerunOnboardingDesc}</div>
            </div>
            <button type="button" className="btn btn-sm" onClick={onRerunOnboarding}>
              <RotateCcw size={13} />
              {dict.settings.rerunOnboarding}
            </button>
          </div>

          <div className="card">
            <div className="row-title" style={{ marginBottom: 4 }}>
              {dict.settings.portableTitle}
            </div>
            <div className="row-desc" style={{ marginBottom: 12 }}>
              {dict.settings.portableDesc}
            </div>
            <div className="inline-row" style={{ gap: 8, flexWrap: "wrap" }}>
              <input
                ref={portableFileRef}
                type="file"
                accept=".json"
                style={{ display: "none" }}
                onChange={async (e) => {
                  const file = e.target.files?.[0];
                  e.target.value = "";
                  if (file) await handleImportPortableFile(file);
                }}
              />
              <button type="button" className="btn btn-sm" onClick={handleExportPortable}>
                <Download size={14} />
                {dict.settings.portableExport}
              </button>
              <button
                type="button"
                className="btn btn-sm btn-primary"
                onClick={() => portableFileRef.current?.click()}
              >
                <Upload size={14} />
                {dict.settings.portableImport}
              </button>
            </div>
          </div>

          <WebDavBackupCard
            dict={dict}
            webdav={settings.webdav}
            onSave={onSaveWebDav}
            onTest={onTestWebDav}
            onBackupNow={onWebDavBackupNow}
            onListBackups={onWebDavListBackups}
            onRestoreBackup={onWebDavRestoreBackup}
            onDeleteBackup={onWebDavDeleteBackup}
            onSyncNow={onWebDavSyncNow}
            onResetSyncBaseline={onWebDavResetSyncBaseline}
          />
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
                  {certStatus.installed
                    ? isMac
                      ? dict.settings.caInstalledMac
                      : dict.settings.caInstalled
                    : dict.settings.caNotInstalled}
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
            {!isMac && (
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
            )}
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

          {/* Anti-Conflict Upstream Proxy Auto-Chaining Card */}
          <div className="card">
            <div className="inline-row" style={{ marginBottom: 10 }}>
              <span
                className="metric-icon-box"
                style={{
                  width: 36,
                  height: 36,
                  borderRadius: 10,
                  background: chainedUpstream ? "var(--accent-soft)" : "var(--bg-hover)",
                  color: chainedUpstream ? "var(--accent)" : "var(--text-muted)",
                }}
              >
                <Waypoints size={18} />
              </span>
              <div style={{ flex: 1 }}>
                <div className="row-title">{dict.settings.antiConflictTitle}</div>
                <div className="row-desc">
                  {chainedUpstream
                    ? `${dict.settings.antiConflictDetected}: ${chainedUpstream}`
                    : dict.settings.antiConflictDirect}
                </div>
              </div>
              <button
                type="button"
                className="btn btn-sm"
                disabled={detecting}
                onClick={async () => {
                  setDetecting(true);
                  try {
                    await onDetectProxy();
                  } finally {
                    setDetecting(false);
                  }
                }}
              >
                <RefreshCw size={13} className={detecting ? "spin" : undefined} />
                {dict.settings.antiConflictRedetect}
              </button>
            </div>

            <div className="stack-sm">
              <div className="inline-row" style={{ padding: "4px 0" }}>
                <div style={{ flex: 1 }}>
                  <div className="row-title" style={{ fontSize: 13 }}>
                    {dict.settings.antiConflictAutoChain}
                  </div>
                  <div className="row-desc">{dict.settings.antiConflictAutoChainDesc}</div>
                </div>
                <FluentToggle
                  checked={ob.autoChain}
                  onChange={(v) => onUpdateOutbound({ ...ob, autoChain: v })}
                  ariaLabel={dict.settings.antiConflictAutoChain}
                />
              </div>

              <div className="inline-row" style={{ gap: 8 }}>
                <input
                  type="text"
                  className="input mono"
                  style={{ flex: 1 }}
                  placeholder={dict.settings.antiConflictManualPlaceholder}
                  value={manualProxyInput}
                  onChange={(e) => setManualProxyInput(e.target.value)}
                />
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  onClick={() =>
                    onUpdateOutbound({ ...ob, manualProxy: manualProxyInput.trim() })
                  }
                >
                  {dict.adBlocker.save}
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={testingUpstream || !(manualProxyInput.trim() || chainedUpstream)}
                  onClick={async () => {
                    const uri = manualProxyInput.trim() || chainedUpstream || "";
                    if (!uri) return;
                    setTestingUpstream(true);
                    try {
                      await onTestUpstream(uri);
                    } finally {
                      setTestingUpstream(false);
                    }
                  }}
                >
                  <Activity size={13} className={testingUpstream ? "spin" : undefined} />
                  {dict.settings.antiConflictTest}
                </button>
              </div>

              <div className="inline-row" style={{ padding: "4px 0" }}>
                <div style={{ flex: 1 }}>
                  <div className="row-title" style={{ fontSize: 13 }}>
                    {dict.settings.antiConflictBypassLan}
                  </div>
                  <div className="row-desc">{dict.settings.antiConflictBypassLanDesc}</div>
                </div>
                <FluentToggle
                  checked={ob.bypassLan}
                  onChange={(v) => onUpdateOutbound({ ...ob, bypassLan: v })}
                  ariaLabel={dict.settings.antiConflictBypassLan}
                />
              </div>

              <div className="inline-row" style={{ padding: "4px 0" }}>
                <div style={{ flex: 1 }}>
                  <div className="row-title" style={{ fontSize: 13 }}>
                    {dict.settings.antiConflictFallback}
                  </div>
                  <div className="row-desc">{dict.settings.antiConflictFallbackDesc}</div>
                </div>
                <FluentToggle
                  checked={ob.fallbackToDirect}
                  onChange={(v) => onUpdateOutbound({ ...ob, fallbackToDirect: v })}
                  ariaLabel={dict.settings.antiConflictFallback}
                />
              </div>

              <div className="inline-row" style={{ padding: "4px 0" }}>
                <div style={{ flex: 1 }}>
                  <div className="row-title" style={{ fontSize: 13 }}>
                    {dict.settings.antiConflictInternal}
                  </div>
                  <div className="row-desc">{dict.settings.antiConflictInternalDesc}</div>
                </div>
                <FluentToggle
                  checked={ob.proxyInternalTraffic}
                  onChange={(v) => onUpdateOutbound({ ...ob, proxyInternalTraffic: v })}
                  ariaLabel={dict.settings.antiConflictInternal}
                />
              </div>
            </div>
          </div>

          {/* Traffic Capture Mode: System Proxy vs Optional WinDivert Kernel Capture (Windows only) */}
          {!isMac && (
          <div className="card">
            <div className="inline-row" style={{ marginBottom: 10 }}>
              <span
                className="metric-icon-box"
                style={{
                  width: 36,
                  height: 36,
                  borderRadius: 10,
                  background: windivertStatus?.running ? "var(--accent-soft)" : "var(--bg-hover)",
                  color: windivertStatus?.running ? "var(--accent)" : "var(--text-muted)",
                }}
              >
                <Cpu size={18} />
              </span>
              <div style={{ flex: 1 }}>
                <div className="row-title">{dict.settings.captureModeTitle}</div>
                <div className="row-desc">{dict.settings.captureModeDesc}</div>
              </div>
              <div className="segmented">
                <button
                  type="button"
                  className={settings.network.captureMode !== "winDivert" ? "active" : ""}
                  onClick={() => onUpdateNetwork({ ...settings.network, captureMode: "systemProxy" })}
                >
                  {dict.settings.captureSystemProxy}
                </button>
                <button
                  type="button"
                  className={settings.network.captureMode === "winDivert" ? "active" : ""}
                  onClick={() => onUpdateNetwork({ ...settings.network, captureMode: "winDivert" })}
                >
                  {dict.settings.captureWinDivert}
                </button>
              </div>
            </div>

            {settings.network.captureMode === "winDivert" && (
              <div className="stack-sm" style={{ paddingTop: 10, borderTop: "1px solid var(--border)" }}>
                <div className="inline-row" style={{ gap: 8, flexWrap: "wrap" }}>
                  <span className={`badge ${windivertStatus?.running ? "badge-allowed" : "badge-bypassed"}`}>
                    {windivertStatus?.running ? dict.settings.wdRunning : dict.settings.wdStopped}
                  </span>
                  <span className={`badge ${windivertStatus?.isElevated ? "badge-allowed" : "badge-threat"}`}>
                    {windivertStatus?.isElevated ? dict.settings.wdAdminOk : dict.settings.wdAdminNeeded}
                  </span>
                  <span className={`badge ${windivertStatus?.driverPresent ? "badge-allowed" : "badge-threat"}`}>
                    {windivertStatus?.driverPresent ? dict.settings.wdDriverOk : dict.settings.wdDriverMissing}
                  </span>
                  {windivertStatus?.proxyPortIntercepted != null && (
                    <span className="badge badge-allowed mono">
                      {dict.settings.wdProxyIntercepted}: 127.0.0.1:{windivertStatus.proxyPortIntercepted}
                    </span>
                  )}
                  <div className="spacer" />
                  {!windivertStatus?.driverPresent && (
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      disabled={downloadingWd}
                      onClick={async () => {
                        setDownloadingWd(true);
                        try {
                          await onDownloadWinDivert();
                        } finally {
                          setDownloadingWd(false);
                        }
                      }}
                    >
                      <Download size={13} className={downloadingWd ? "spin" : undefined} />
                      {dict.settings.wdDownloadDriver}
                    </button>
                  )}
                  {!windivertStatus?.isElevated && (
                    <button type="button" className="btn btn-sm" onClick={onRelaunchAdmin}>
                      <ShieldCheck size={13} />
                      {dict.settings.wdRelaunchAdmin}
                    </button>
                  )}
                </div>

                {windivertStatus?.lastError && (
                  <div style={{ fontSize: 12, color: "var(--danger)" }}>
                    {windivertStatus.lastError}
                  </div>
                )}

                <div className="inline-row" style={{ padding: "4px 0" }}>
                  <div style={{ flex: 1 }}>
                    <div className="row-title" style={{ fontSize: 13 }}>{dict.settings.wdBlockQuic}</div>
                    <div className="row-desc">{dict.settings.wdBlockQuicDesc}</div>
                  </div>
                  <FluentToggle
                    checked={settings.network.windivertBlockQuic}
                    onChange={(v) => onUpdateNetwork({ ...settings.network, windivertBlockQuic: v })}
                    ariaLabel={dict.settings.wdBlockQuic}
                  />
                </div>

                <div className="inline-row" style={{ padding: "4px 0" }}>
                  <div style={{ flex: 1 }}>
                    <div className="row-title" style={{ fontSize: 13 }}>{dict.settings.wdRedirectTcp}</div>
                    <div className="row-desc">{dict.settings.wdRedirectTcpDesc}</div>
                  </div>
                  <FluentToggle
                    checked={settings.network.windivertRedirectTcp}
                    onChange={(v) => onUpdateNetwork({ ...settings.network, windivertRedirectTcp: v })}
                    ariaLabel={dict.settings.wdRedirectTcp}
                  />
                </div>

                <div className="inline-row" style={{ gap: 16, fontSize: 12, color: "var(--text-muted)", flexWrap: "wrap" }}>
                  <span className="mono">{dict.settings.wdStatsQuic}: {windivertStatus?.quicDropped ?? 0}</span>
                  <span className="mono">{dict.settings.wdStatsTcp}: {windivertStatus?.tcpRedirected ?? 0}</span>
                  <span className="mono">{dict.settings.wdStatsProxy}: {windivertStatus?.proxyRedirected ?? 0}</span>
                </div>

                <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                  {dict.settings.wdNote}
                </div>
              </div>
            )}
          </div>
          )}

          <div className="card-row">
            <div>
              <div className="row-title">
                {isMac ? dict.settings.manageProxyMac : dict.settings.manageProxy}
              </div>
              <div className="row-desc">{dict.settings.manageProxyDesc}</div>
            </div>
            <FluentToggle
              checked={settings.network.manageSystemProxy}
              onChange={(v) => onUpdateNetwork({ ...settings.network, manageSystemProxy: v })}
              ariaLabel={isMac ? dict.settings.manageProxyMac : dict.settings.manageProxy}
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
              Version {pkg.version} · Tauri v2 + Rust (Hyper 1 / Tokio-Rustls / Rcgen / Adblock-Rust / Hickory DNS / SQLite) + React 19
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
