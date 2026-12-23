import { CheckCircle2, AlertTriangle, Shield } from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import { FluentToggle } from "./FluentToggle";

interface ShieldHeroProps {
  dict: Dict;
  enabled: boolean;
  onToggle: (next: boolean) => void;
  caInstalled: boolean;
  proxyAddr: string;
  dnsServerName: string;
  outboundBadge: string;
}

export function ShieldHero({
  dict,
  enabled,
  onToggle,
  caInstalled,
  proxyAddr,
  dnsServerName,
  outboundBadge,
}: ShieldHeroProps) {
  return (
    <section className={`hero-panel${enabled ? " protected" : ""}`}>
      <button
        type="button"
        className={`shield-hero-btn${enabled ? " active" : ""}`}
        aria-label={enabled ? dict.statusProtected : dict.statusPaused}
        onClick={() => onToggle(!enabled)}
      >
        <span className="shield-hero-ring" />
        <span className="shield-hero-ring delay" />
        <svg viewBox="0 0 96 96" width="88" height="88" fill="none">
          <defs>
            <linearGradient id="rgShieldGradOn" x1="16" y1="8" x2="80" y2="88" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#7AD88E" />
              <stop offset="100%" stopColor="#469658" />
            </linearGradient>
            <linearGradient id="rgShieldGradOff" x1="16" y1="8" x2="80" y2="88" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#94A0AD" />
              <stop offset="100%" stopColor="#656F7C" />
            </linearGradient>
          </defs>
          <path
            d="M48 8L15 21.5V46C15 66.8 29 82.4 48 87C67 82.4 81 66.8 81 46V21.5L48 8Z"
            fill={enabled ? "url(#rgShieldGradOn)" : "url(#rgShieldGradOff)"}
          />
          <path
            d="M48 13.5L20 25V46C20 63.4 31.8 76.9 48 81.2"
            stroke="rgba(255,255,255,0.28)"
            strokeWidth="2.5"
            strokeLinecap="round"
          />
          {enabled ? (
            <path
              d="M33 48L43.5 58.5L64 38"
              stroke="#FFFFFF"
              strokeWidth="7"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          ) : (
            <path
              d="M40 37V58M56 37V58"
              stroke="#FFFFFF"
              strokeWidth="7"
              strokeLinecap="round"
            />
          )}
        </svg>
      </button>

      <div className="hero-info">
        <h1 className="hero-title">
          {enabled ? dict.home.heroOnTitle : dict.home.heroOffTitle}
        </h1>
        <p className="hero-desc">
          {enabled ? dict.home.heroOnDesc : dict.home.heroOffDesc}
        </p>
        <div className="hero-meta-chips">
          <span className={`meta-chip${caInstalled ? " ok" : " warn"}`}>
            {caInstalled ? <CheckCircle2 size={13} /> : <AlertTriangle size={13} />}
            {caInstalled ? dict.home.caInstalled : dict.home.caNotInstalled}
          </span>
          <span className="meta-chip mono">
            <Shield size={13} />
            {proxyAddr}
          </span>
          <span className="meta-chip">{dnsServerName}</span>
          <span className="meta-chip mono">{outboundBadge}</span>
        </div>
      </div>

      <FluentToggle
        checked={enabled}
        onChange={onToggle}
        large
        ariaLabel={enabled ? dict.statusProtected : dict.statusPaused}
      />
    </section>
  );
}
