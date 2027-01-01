import {
  ShieldBan,
  EyeOff,
  GlobeLock,
  ShieldAlert,
  Waypoints,
  AlertTriangle,
  BarChart3,
  Loader2,
  Cpu,
} from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type { DashboardSnapshot, PageId } from "../types/ipc";
import { formatBytes, formatNumber } from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";

interface HomePageProps {
  dict: Dict;
  snapshot: DashboardSnapshot;
  protectionTransition: "enabling" | "disabling" | null;
  onToggleProtection: (next: boolean) => void;
  onInstallCa: () => void;
  onRelaunchAdmin: () => void;
  onNavigate: (page: PageId) => void;
}

export function HomePage({
  dict,
  snapshot,
  protectionTransition,
  onToggleProtection,
  onInstallCa,
  onRelaunchAdmin,
  onNavigate,
}: HomePageProps) {
  const { settings, certStatus, stats24h, chainedUpstream } = snapshot;
  const ov = stats24h.overview;
  const protectedOn = settings.protectionEnabled;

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
  ];

  const totalBlocked = ov.adsBlocked + ov.trackersBlocked + ov.threatsBlocked + ov.dnsBlocked;
  const expectedSystemProxy = `${settings.network.proxyHost}:${settings.network.proxyPort}`;
  const isMac = snapshot.platform === "macos";
  const windivertMissingRuntime =
    !isMac &&
    protectedOn &&
    settings.network.captureMode === "winDivert" &&
    !snapshot.windivertStatus?.running;
  const systemProxyHijacked =
    protectedOn &&
    (isMac || settings.network.captureMode === "systemProxy") &&
    settings.network.manageSystemProxy &&
    (snapshot.activeSystemProxy ?? "").trim().toLowerCase() !==
      expectedSystemProxy.toLowerCase();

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
        {!isMac && snapshot.windivertStatus?.running && (
          <button
            type="button"
            className="dock-pill ok"
            onClick={() => onNavigate("settings")}
          >
            <Cpu size={13} />
            <span>
              {dict.home.windivertActiveLabel}
              {snapshot.windivertStatus.proxyPortIntercepted != null
                ? ` · 127.0.0.1:${snapshot.windivertStatus.proxyPortIntercepted}`
                : ""}
            </span>
          </button>
        )}
        {windivertMissingRuntime && (
          <button
            type="button"
            className="dock-pill warn"
            onClick={() =>
              !snapshot.isElevated ? onRelaunchAdmin() : onNavigate("settings")
            }
          >
            <AlertTriangle size={13} />
            <span>{dict.home.windivertNotRunning}</span>
          </button>
        )}
        {systemProxyHijacked && (
          <button
            type="button"
            className="dock-pill warn"
            onClick={() => onToggleProtection(true)}
          >
            <AlertTriangle size={13} />
            <span>{dict.home.systemProxyHijacked}</span>
          </button>
        )}
        {chainedUpstream && (
          <button
            type="button"
            className="dock-pill ok"
            onClick={() => onNavigate("settings")}
          >
            <Waypoints size={13} />
            <span>
              {dict.home.chainedProxyLabel}: {chainedUpstream.replace(/^https?:\/\//, "")}
            </span>
          </button>
        )}

        <button
          type="button"
          className="dock-pill"
          onClick={() => onNavigate("statistics")}
        >
          <BarChart3 size={13} style={{ color: "var(--accent)" }} />
          <span>
            {formatNumber(totalBlocked)} {dict.home.kpiBlocked} · {formatBytes(ov.bytesSaved)}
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
