import { useEffect, useRef, useState } from "react";
import {
  Globe,
  ShieldBan,
  EyeOff,
  GlobeLock,
  ShieldAlert,
  Lock,
  Puzzle,
  ChevronRight,
  X,
  FolderOpen,
  Copy,
  MonitorCheck,
} from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type { DashboardSnapshot, PageId } from "../types/ipc";
import { formatNumber } from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";
import { useDialogLightDismiss } from "../utils/dialog";

interface ProtectionPageProps {
  dict: Dict;
  snapshot: DashboardSnapshot;
  onNavigate: (page: PageId) => void;
  onToggleAdBlock: (next: boolean) => void;
  onToggleStealth: (next: boolean) => void;
  onToggleDns: (next: boolean) => void;
  onToggleSecurity: (next: boolean) => void;
  onToggleHttps: (next: boolean) => void;
  onOpenLocalPath: (path: string, selectFile?: boolean) => void;
  onNotify: (text: string, kind?: "ok" | "err" | "info") => void;
}

function formatRelativeAgo(tsMs: number): string {
  const diffSec = Math.max(0, Math.floor((Date.now() - tsMs) / 1000));
  if (diffSec < 15) return "刚刚";
  if (diffSec < 60) return `${diffSec}s ago`;
  return `${Math.floor(diffSec / 60)}m ago`;
}

export function ProtectionPage({
  dict,
  snapshot,
  onNavigate,
  onToggleAdBlock,
  onToggleStealth,
  onToggleDns,
  onToggleSecurity,
  onToggleHttps,
  onOpenLocalPath,
  onNotify,
}: ProtectionPageProps) {
  const { settings, certStatus, extensionIntegration } = snapshot;
  const [extOpen, setExtOpen] = useState(false);
  const dialogRef = useRef<HTMLDialogElement>(null);
  useDialogLightDismiss(dialogRef);

  const copyPath = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      onNotify(dict.protection.extCopied, "ok");
    } catch {
      onNotify(text, "info");
    }
  };

  const connectedCount = extensionIntegration.connectedClients.length;

  useEffect(() => {
    const d = dialogRef.current;
    if (!d) return;
    if (extOpen && !d.open) d.showModal();
    if (!extOpen && d.open) d.close();
  }, [extOpen]);

  const activeDns = settings.dns.servers.find((s) => s.id === settings.dns.selectedServerId);

  const rows: Array<{
    id: PageId;
    title: string;
    desc: string;
    icon: typeof ShieldBan;
    toggleable?: boolean;
    checked?: boolean;
    onToggle?: (v: boolean) => void;
  }> = [
    {
      id: "ad-blocker",
      title: dict.home.modAdBlock,
      desc: `${dict.home.modAdBlockDesc} · ${formatNumber(snapshot.totalAdRules)} ${dict.adBlocker.rulesCount}`,
      icon: ShieldBan,
      toggleable: true,
      checked: settings.adBlocker.enabled,
      onToggle: onToggleAdBlock,
    },
    {
      id: "stealth",
      title: dict.home.modStealth,
      desc: dict.home.modStealthDesc,
      icon: EyeOff,
      toggleable: true,
      checked: settings.stealth.enabled,
      onToggle: onToggleStealth,
    },
    {
      id: "dns",
      title: dict.home.modDns,
      desc: `${dict.home.modDnsDesc} · ${activeDns?.name ?? "DoH"}`,
      icon: GlobeLock,
      toggleable: true,
      checked: settings.dns.enabled,
      onToggle: onToggleDns,
    },
    {
      id: "browsing-security",
      title: dict.home.modSecurity,
      desc: `${dict.home.modSecurityDesc} · ${formatNumber(settings.browsingSecurity.threatCount)}`,
      icon: ShieldAlert,
      toggleable: true,
      checked: settings.browsingSecurity.enabled,
      onToggle: onToggleSecurity,
    },
    {
      id: "settings",
      title: dict.protection.httpsRowTitle,
      desc: `${dict.protection.httpsRowDesc} · ${certStatus.installed ? dict.home.caInstalled : dict.home.caNotInstalled}`,
      icon: Lock,
      toggleable: true,
      checked: settings.network.httpsFiltering,
      onToggle: onToggleHttps,
    },
    {
      id: "extensions",
      title: dict.protection.extRowTitle,
      desc: `${dict.protection.extRowDesc} · ${settings.extensions.filter((e) => e.enabled).length}/${settings.extensions.length}`,
      icon: Puzzle,
    },
  ];

  return (
    <div style={{ maxWidth: 820 }}>
      <div className="page-header" style={{ marginBottom: 16 }}>
        <h1 className="page-title">{dict.protection.title}</h1>
      </div>

      {/* Top Browser Assistant Highlight Card (matches official AdGuard v8.0 protection_section.png) */}
      <button
        type="button"
        className="ag-row"
        style={{ marginBottom: 14 }}
        onClick={() => setExtOpen(true)}
      >
        <span className="ag-row-icon">
          <Globe size={21} strokeWidth={1.8} />
        </span>
        <span className="ag-row-body">
          <span className="ag-row-title">{dict.protection.browserCardTitle}</span>
          <span className="ag-row-desc" style={{ display: "block" }}>
            {dict.protection.browserCardDesc}
          </span>
        </span>
        <span
          className={`badge ${connectedCount > 0 ? "badge-ok" : "badge-info"}`}
          style={{ marginRight: 6 }}
        >
          {connectedCount > 0
            ? dict.protection.extConnectedCount.replace("{n}", String(connectedCount))
            : `${dict.protection.extBridgeReady} :${extensionIntegration.bridgePort}`}
        </span>
        <ChevronRight size={18} className="ag-row-chevron" />
      </button>

      {/* Feature List Rows */}
      <div className="stack-sm">
        {rows.map((row) => {
          const Icon = row.icon;
          return (
            <div
              key={row.id}
              className="ag-row"
              role="button"
              tabIndex={0}
              onClick={() => onNavigate(row.id)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  onNavigate(row.id);
                }
              }}
            >
              <span className="ag-row-icon">
                <Icon size={21} strokeWidth={1.8} />
              </span>
              <span className="ag-row-body">
                <span className="ag-row-title">{row.title}</span>
                <span className="ag-row-desc" style={{ display: "block" }}>
                  {row.desc}
                </span>
              </span>
              {row.toggleable && row.onToggle ? (
                <>
                  <span className="ag-row-divider" />
                  <FluentToggle
                    checked={Boolean(row.checked)}
                    onChange={row.onToggle}
                    ariaLabel={row.title}
                  />
                </>
              ) : (
                <ChevronRight size={18} className="ag-row-chevron" />
              )}
            </div>
          );
        })}
      </div>

      <dialog
        ref={dialogRef}
        aria-labelledby="browser-ext-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => setExtOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="browser-ext-title" className="dialog-title">
            {dict.protection.browserDialogTitle}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setExtOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <p style={{ margin: "0 0 12px", color: "var(--text-secondary)", fontSize: 13 }}>
            {dict.protection.browserDialogDesc}
          </p>
          <div className="stack-sm">
            {/* Live Bridge & Connected Browsers Card */}
            <div className="card" style={{ padding: "12px 14px" }}>
              <div className="inline-row" style={{ marginBottom: 8 }}>
                <MonitorCheck
                  size={16}
                  style={{
                    color: extensionIntegration.bridgeRunning
                      ? "var(--accent)"
                      : "var(--text-muted)",
                  }}
                />
                <span className="row-title" style={{ flex: 1 }}>
                  {dict.protection.extConnectedBrowsers}
                </span>
                <span
                  className={`badge ${extensionIntegration.bridgeRunning ? "badge-ok" : "badge-warn"}`}
                >
                  {extensionIntegration.bridgeRunning
                    ? dict.protection.extBridgeRunning
                    : dict.protection.extBridgeStopped}{" "}
                  (127.0.0.1:{extensionIntegration.bridgePort})
                </span>
              </div>
              {connectedCount === 0 ? (
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                  {dict.protection.extNoBrowsers}
                </div>
              ) : (
                <div className="stack-sm" style={{ marginTop: 6 }}>
                  {extensionIntegration.connectedClients.map((client) => (
                    <div
                      key={client.clientId}
                      className="inline-row"
                      style={{
                        padding: "6px 10px",
                        borderRadius: 8,
                        background: "var(--bg-hover)",
                        fontSize: 12.5,
                      }}
                    >
                      <span style={{ fontWeight: 600, textTransform: "capitalize" }}>
                        {client.browser}
                      </span>
                      <span className="mono" style={{ color: "var(--text-muted)" }}>
                        v{client.version}
                      </span>
                      <span className="badge badge-ok" style={{ fontSize: 10.5 }}>
                        {client.mode}
                      </span>
                      <span style={{ flex: 1 }} />
                      <span style={{ color: "var(--text-muted)", fontSize: 11.5 }}>
                        {formatRelativeAgo(client.lastSeenMs)}
                      </span>
                    </div>
                  ))}
                </div>
              )}
              <div style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 8 }}>
                {dict.protection.extStandaloneNote}
              </div>
            </div>

            {/* Chrome / Edge MV3 Card */}
            <div className="card" style={{ padding: "12px 14px" }}>
              <div className="inline-row" style={{ marginBottom: 4 }}>
                <div className="row-title" style={{ flex: 1 }}>
                  Chrome / Edge (Manifest V3)
                </div>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => void copyPath(extensionIntegration.chromeExtPath)}
                >
                  <Copy size={13} />
                  {dict.protection.extCopyPath}
                </button>
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  disabled={!extensionIntegration.chromeExtExists}
                  onClick={() => onOpenLocalPath(extensionIntegration.chromeExtPath, false)}
                >
                  <FolderOpen size={13} />
                  {dict.protection.extOpenFolder}
                </button>
              </div>
              <code className="mono selectable" style={{ fontSize: 12, color: "var(--accent)", wordBreak: "break-all" }}>
                {extensionIntegration.chromeExtPath}
              </code>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 4 }}>
                {dict.protection.extChromeHint}
              </div>
            </div>

            {/* Firefox MV3 Card */}
            <div className="card" style={{ padding: "12px 14px" }}>
              <div className="inline-row" style={{ marginBottom: 4 }}>
                <div className="row-title" style={{ flex: 1 }}>
                  Firefox (Manifest V3)
                </div>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => void copyPath(extensionIntegration.firefoxXpiPath)}
                >
                  <Copy size={13} />
                  {dict.protection.extCopyPath}
                </button>
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  disabled={!extensionIntegration.firefoxXpiExists}
                  onClick={() => onOpenLocalPath(extensionIntegration.firefoxXpiPath, true)}
                >
                  <FolderOpen size={13} />
                  {dict.protection.extRevealFile}
                </button>
              </div>
              <code className="mono selectable" style={{ fontSize: 12, color: "var(--accent)", wordBreak: "break-all" }}>
                {extensionIntegration.firefoxXpiPath}
              </code>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 4 }}>
                {dict.protection.extFirefoxHint}
              </div>
            </div>
          </div>
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn btn-primary" onClick={() => setExtOpen(false)}>
            OK
          </button>
        </div>
      </dialog>
    </div>
  );
}
