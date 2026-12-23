import {
  ShieldBan,
  EyeOff,
  GlobeLock,
  ShieldAlert,
  Waypoints,
  AlertTriangle,
  BarChart3,
  Loader2,
} from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type { ClashSyncSnapshot, DashboardSnapshot, PageId } from "../types/ipc";
import { formatBytes, formatNumber } from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";

interface HomePageProps {
  dict: Dict;
  snapshot: DashboardSnapshot;
  clashSnapshot: ClashSyncSnapshot | null;
  protectionTransition: "enabling" | "disabling" | null;
  proxyTransition: "enabling" | "disabling" | null;
  onToggleProtection: (next: boolean) => void;
  onToggleProxy: (next: boolean) => void;
  onInstallCa: () => void;
  onNavigate: (page: PageId) => void;
}

export function HomePage({
  dict,
  snapshot,
  clashSnapshot,
  protectionTransition,
  proxyTransition,
  onToggleProtection,
  onToggleProxy,
  onInstallCa,
  onNavigate,
}: HomePageProps) {
  const { settings, certStatus, stats24h, coreStatus } = snapshot;
  const ov = stats24h.overview;
  const protectedOn = settings.protectionEnabled;
  const ob = settings.outboundProxy;

  // Determine active proxy node summary for the bottom pill
  let proxyLabel = dict.proxy.proxyDisabled;
  const proxyActive = ob.enabled;
  if (ob.enabled) {
    if (ob.mode === "direct") {
      proxyLabel = dict.proxy.engineDirect;
    } else if (clashSnapshot?.connected) {
      const grp =
        clashSnapshot.groups.find((g) => g.name === ob.selectedGroupName) ??
        clashSnapshot.groups[0];
      const nowName = grp?.now ?? "";
      const nodeDelay = clashSnapshot.nodes.find((n) => n.name === nowName)?.delayMs;
      proxyLabel = nowName
        ? `${nowName}${nodeDelay ? ` · ${nodeDelay}ms` : ""}`
        : `Clash :${clashSnapshot.mixedPort ?? ""}`;
    } else if (coreStatus.running) {
      const selNode = ob.nodes.find((n) => n.id === ob.selectedNodeId);
      proxyLabel = selNode
        ? `${selNode.name}${selNode.latencyMs ? ` · ${selNode.latencyMs}ms` : ""}`
        : `Mihomo :${coreStatus.mixedPort}`;
    } else if (ob.selectedNodeId) {
      const selNode = ob.nodes.find((n) => n.id === ob.selectedNodeId);
      proxyLabel = selNode
        ? `${selNode.name}${selNode.latencyMs ? ` · ${selNode.latencyMs}ms` : ""}`
        : dict.proxy.proxyEnabled;
    } else if (ob.selectedProfileId && (ob.mode === "global" || ob.mode === "rules")) {
      const prof = ob.profiles.find((p) => p.id === ob.selectedProfileId);
      proxyLabel = prof ? prof.name : dict.proxy.proxyEnabled;
    } else if (ob.autoDetectedProxy) {
      proxyLabel = ob.autoDetectedProxy.replace(/^https?:\/\//, "");
    } else {
      proxyLabel = dict.proxy.proxyEnabled;
    }
  }

  const statusModules = [
    {
      id: "ad-blocker" as PageId,
      label: dict.home.modAdBlock,
      icon: ShieldBan,
      on: protectedOn && settings.adBlocker.enabled,
    },
    {
      id: "stealth" as PageId,
      label: dict.home.modStealth,
      icon: EyeOff,
      on: protectedOn && settings.stealth.enabled,
    },
    {
      id: "dns" as PageId,
      label: dict.home.modDns,
      icon: GlobeLock,
      on: protectedOn && settings.dns.enabled,
    },
    {
      id: "browsing-security" as PageId,
      label: dict.home.modSecurity,
      icon: ShieldAlert,
      on: protectedOn && settings.browsingSecurity.enabled,
    },
    {
      id: "proxy" as PageId,
      label: dict.nav.proxy,
      icon: Waypoints,
      on: proxyActive,
    },
  ];

  const totalBlocked = ov.adsBlocked + ov.trackersBlocked + ov.threatsBlocked + ov.dnsBlocked;

  return (
    <div className={`ag-home${protectedOn ? " protected" : ""}`}>
      <div className="ag-home-center">
        <div className="ag-status-icons">
          {statusModules.map((m) => {
            const Icon = m.icon;
            return (
              <button
                key={m.id}
                type="button"
                className={`ag-status-icon-btn${m.on ? " on" : ""}`}
                title={m.label}
                aria-label={m.label}
                onClick={() => onNavigate(m.id)}
              >
                <Icon size={24} strokeWidth={1.8} />
              </button>
            );
          })}
        </div>

        <h1 className="ag-home-headline">
          {protectionTransition === "enabling"
            ? dict.home.enablingTitle
            : protectionTransition === "disabling"
              ? dict.home.disablingTitle
              : protectedOn
                ? dict.home.heroOnTitle
                : dict.home.heroOffTitle}
        </h1>
        <p className="ag-home-subtitle">
          {protectionTransition === "enabling"
            ? dict.home.enablingDesc
            : protectionTransition === "disabling"
              ? dict.home.disablingDesc
              : protectedOn
                ? dict.home.heroOnDesc
                : dict.home.heroOffDesc}
        </p>

        <FluentToggle
          hero
          checked={protectedOn}
          loading={protectionTransition !== null}
          onChange={onToggleProtection}
          ariaLabel={
            protectionTransition === "enabling"
              ? dict.home.enablingTitle
              : protectionTransition === "disabling"
                ? dict.home.disablingTitle
                : protectedOn
                  ? dict.statusProtected
                  : dict.statusPaused
          }
        />

        {protectionTransition !== null && (
          <div className="ag-loading-bar" aria-hidden="true">
            <span />
          </div>
        )}
      </div>

      <div className="ag-home-dock">
        {snapshot.engineLoading && (
          <span className="dock-pill ok" style={{ cursor: "default" }}>
            <Loader2 size={13} className="spin" />
            <span>{dict.home.engineLoading}</span>
          </span>
        )}
        <div className={`dock-pill-group${proxyActive ? " ok" : ""}`}>
          <button
            type="button"
            className="dock-pill-link"
            onClick={() => onNavigate("proxy")}
          >
            <Waypoints size={13} />
            <span>
              {proxyTransition === "enabling"
                ? dict.proxy.proxyEnabling
                : proxyTransition === "disabling"
                  ? dict.proxy.proxyDisabling
                  : proxyLabel}
            </span>
          </button>
          <FluentToggle
            small
            checked={proxyActive}
            loading={proxyTransition !== null}
            onChange={onToggleProxy}
            ariaLabel={proxyActive ? dict.proxy.proxyEnabled : dict.proxy.proxyDisabled}
          />
        </div>

        <button
          type="button"
          className="dock-pill"
          onClick={() => onNavigate("statistics")}
        >
          <BarChart3 size={13} style={{ color: "var(--accent)" }} />
          <span>
            {formatNumber(totalBlocked)} {dict.home.kpiAds} · {formatBytes(ov.bytesSaved)}
          </span>
        </button>

        {!certStatus.installed && (
          <button
            type="button"
            className="dock-pill warn"
            onClick={onInstallCa}
          >
            <AlertTriangle size={13} />
            <span>{dict.home.installCa}</span>
          </button>
        )}
      </div>
    </div>
  );
}
