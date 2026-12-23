import { useEffect, useRef, useState } from "react";
import {
  Globe,
  ShieldBan,
  EyeOff,
  GlobeLock,
  ShieldAlert,
  Lock,
  Waypoints,
  Puzzle,
  ChevronRight,
  X,
} from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type { ClashSyncSnapshot, DashboardSnapshot, PageId } from "../types/ipc";
import { formatNumber } from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";
import { useDialogLightDismiss } from "../utils/dialog";

interface ProtectionPageProps {
  dict: Dict;
  snapshot: DashboardSnapshot;
  clashSnapshot: ClashSyncSnapshot | null;
  proxyTransition: "enabling" | "disabling" | null;
  onNavigate: (page: PageId) => void;
  onToggleAdBlock: (next: boolean) => void;
  onToggleStealth: (next: boolean) => void;
  onToggleDns: (next: boolean) => void;
  onToggleSecurity: (next: boolean) => void;
  onToggleHttps: (next: boolean) => void;
  onToggleProxy: (next: boolean) => void;
}

export function ProtectionPage({
  dict,
  snapshot,
  clashSnapshot,
  proxyTransition,
  onNavigate,
  onToggleAdBlock,
  onToggleStealth,
  onToggleDns,
  onToggleSecurity,
  onToggleHttps,
  onToggleProxy,
}: ProtectionPageProps) {
  const { settings, certStatus, coreStatus } = snapshot;
  const [extOpen, setExtOpen] = useState(false);
  const dialogRef = useRef<HTMLDialogElement>(null);
  useDialogLightDismiss(dialogRef);

  useEffect(() => {
    const d = dialogRef.current;
    if (!d) return;
    if (extOpen && !d.open) d.showModal();
    if (!extOpen && d.open) d.close();
  }, [extOpen]);

  const activeDns = settings.dns.servers.find((s) => s.id === settings.dns.selectedServerId);
  const ob = settings.outboundProxy;
  const activeProxyDesc = (() => {
    if (!ob.enabled) {
      return `${dict.proxy.proxyDisabled}${ob.nodes.length > 0 ? ` · ${ob.nodes.length} 节点` : ""}`;
    }
    if (clashSnapshot?.connected) {
      const grp =
        clashSnapshot.groups.find((g) => g.name === ob.selectedGroupName) ??
        clashSnapshot.groups[0];
      return `Clash API · ${grp?.now ?? "已连接"}`;
    }
    if (coreStatus.running) {
      const selNode = ob.nodes.find((n) => n.id === ob.selectedNodeId);
      return `Mihomo :${coreStatus.mixedPort} · ${selNode?.name ?? "运行中"}`;
    }
    if (ob.nodes.length > 0) {
      return `${ob.nodes.length} 节点 · ${dict.proxy.modes[ob.mode]}`;
    }
    return dict.protection.proxyRowDesc;
  })();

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
      id: "proxy",
      title: dict.protection.proxyRowTitle,
      desc: activeProxyDesc,
      icon: Waypoints,
      toggleable: true,
      checked: settings.outboundProxy.enabled,
      onToggle: onToggleProxy,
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
                    loading={row.id === "proxy" && proxyTransition !== null}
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
            <div className="card" style={{ padding: "12px 14px" }}>
              <div className="row-title" style={{ marginBottom: 4 }}>
                Chrome / Edge (Manifest V3)
              </div>
              <code className="mono selectable" style={{ fontSize: 12, color: "var(--accent)" }}>
                e:\WorkSpace\AdGod\extension\dist
              </code>
            </div>
            <div className="card" style={{ padding: "12px 14px" }}>
              <div className="row-title" style={{ marginBottom: 4 }}>
                Firefox (Manifest V3)
              </div>
              <code className="mono selectable" style={{ fontSize: 12, color: "var(--accent)" }}>
                e:\WorkSpace\AdGod\extension\adgod-firefox.xpi
              </code>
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
