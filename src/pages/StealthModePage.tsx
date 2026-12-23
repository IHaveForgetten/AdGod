import { useState } from "react";
import { Plus, ChevronLeft } from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type { StealthSettings } from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";

interface StealthModePageProps {
  dict: Dict;
  stealth: StealthSettings;
  onUpdate: (next: StealthSettings) => void;
  onBack?: () => void;
}

const UA_PRESETS = [
  {
    label: "Chrome Windows",
    value:
      "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
  },
  {
    label: "Firefox Windows",
    value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0",
  },
  {
    label: "Safari macOS",
    value:
      "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15",
  },
];

export function StealthModePage({ dict, stealth, onUpdate, onBack }: StealthModePageProps) {
  const [newParam, setNewParam] = useState("");
  const patch = (partial: Partial<StealthSettings>) => onUpdate({ ...stealth, ...partial });

  const addParam = () => {
    const clean = newParam.trim();
    if (!clean) return;
    const next = Array.from(new Set([...stealth.trackingParams, clean]));
    patch({ trackingParams: next });
    setNewParam("");
  };

  return (
    <div>
      {onBack && (
        <button type="button" className="subpage-back" onClick={onBack}>
          <ChevronLeft size={15} />
          <span>{dict.protection.title}</span>
        </button>
      )}
      <div className="page-header">
        <div>
          <h1 className="page-title">{dict.stealth.title}</h1>
          <p className="page-subtitle">{dict.stealth.subtitle}</p>
        </div>
        <FluentToggle
          checked={stealth.enabled}
          onChange={(v) => patch({ enabled: v })}
          large
          ariaLabel={dict.stealth.master}
        />
      </div>

      <div style={{ opacity: stealth.enabled ? 1 : 0.55, pointerEvents: stealth.enabled ? "auto" : "none" }}>
        <div className="section-heading" style={{ marginTop: 0 }}>
          {dict.stealth.generalGroup}
        </div>
        <div className="stack-sm">
          <div className="card-row">
            <div>
              <div className="row-title">{dict.stealth.blockTrackers}</div>
              <div className="row-desc">{dict.stealth.blockTrackersDesc}</div>
            </div>
            <FluentToggle
              checked={stealth.blockTrackers}
              onChange={(v) => patch({ blockTrackers: v })}
              ariaLabel={dict.stealth.blockTrackers}
            />
          </div>

          <div className="card">
            <div className="inline-row" style={{ marginBottom: 10 }}>
              <div>
                <div className="row-title">{dict.stealth.stripParams}</div>
                <div className="row-desc">{dict.stealth.stripParamsDesc}</div>
              </div>
              <div className="spacer" />
              <FluentToggle
                checked={stealth.stripTrackingParams}
                onChange={(v) => patch({ stripTrackingParams: v })}
                ariaLabel={dict.stealth.stripParams}
              />
            </div>

            <div className="tag-list" style={{ marginBottom: 10 }}>
              {stealth.trackingParams.map((param) => (
                <span key={param} className="tag">
                  {param}
                  <button
                    type="button"
                    aria-label={`Remove ${param}`}
                    onClick={() =>
                      patch({
                        trackingParams: stealth.trackingParams.filter((p) => p !== param),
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
                style={{ width: 220 }}
                placeholder={dict.stealth.addParamPlaceholder}
                value={newParam}
                onChange={(e) => setNewParam(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && addParam()}
              />
              <button type="button" className="btn btn-sm" onClick={addParam}>
                <Plus size={14} />
                {dict.adBlocker.add}
              </button>
            </div>
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.stealth.hideSearch}</div>
              <div className="row-desc">{dict.stealth.hideSearchDesc}</div>
            </div>
            <FluentToggle
              checked={stealth.hideSearchQueries}
              onChange={(v) => patch({ hideSearchQueries: v })}
              ariaLabel={dict.stealth.hideSearch}
            />
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.stealth.sendDnt}</div>
              <div className="row-desc">{dict.stealth.sendDntDesc}</div>
            </div>
            <FluentToggle
              checked={stealth.sendDnt}
              onChange={(v) => patch({ sendDnt: v })}
              ariaLabel={dict.stealth.sendDnt}
            />
          </div>
        </div>

        <div className="section-heading">{dict.stealth.headersGroup}</div>
        <div className="stack-sm">
          <div className="card-row">
            <div>
              <div className="row-title">{dict.stealth.hideReferer}</div>
              <div className="row-desc">{dict.stealth.hideRefererDesc}</div>
            </div>
            <FluentToggle
              checked={stealth.hideReferer}
              onChange={(v) => patch({ hideReferer: v })}
              ariaLabel={dict.stealth.hideReferer}
            />
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.stealth.stripXClient}</div>
              <div className="row-desc">{dict.stealth.stripXClientDesc}</div>
            </div>
            <FluentToggle
              checked={stealth.stripXClientData}
              onChange={(v) => patch({ stripXClientData: v })}
              ariaLabel={dict.stealth.stripXClient}
            />
          </div>

          <div className="card">
            <div className="inline-row" style={{ marginBottom: stealth.spoofUserAgent ? 10 : 0 }}>
              <div>
                <div className="row-title">{dict.stealth.spoofUa}</div>
                <div className="row-desc">{dict.stealth.spoofUaDesc}</div>
              </div>
              <div className="spacer" />
              <FluentToggle
                checked={stealth.spoofUserAgent}
                onChange={(v) => patch({ spoofUserAgent: v })}
                ariaLabel={dict.stealth.spoofUa}
              />
            </div>

            {stealth.spoofUserAgent && (
              <div>
                <div className="inline-row" style={{ marginBottom: 8, flexWrap: "wrap" }}>
                  {UA_PRESETS.map((p) => (
                    <button
                      key={p.label}
                      type="button"
                      className={`filter-pill${stealth.customUserAgent === p.value ? " active" : ""}`}
                      onClick={() => patch({ customUserAgent: p.value })}
                    >
                      {p.label}
                    </button>
                  ))}
                </div>
                <input
                  type="text"
                  className="input mono"
                  style={{ width: "100%", fontSize: 12 }}
                  value={stealth.customUserAgent}
                  onChange={(e) => patch({ customUserAgent: e.target.value })}
                />
              </div>
            )}
          </div>
        </div>

        <div className="section-heading">{dict.stealth.cookiesGroup}</div>
        <div className="stack-sm">
          <div className="card-row">
            <div style={{ flex: 1 }}>
              <div className="row-title">{dict.stealth.thirdPartyCookies}</div>
              <div className="row-desc">{dict.stealth.thirdPartyCookiesDesc}</div>
            </div>
            <div className="inline-row" style={{ gap: 10 }}>
              <input
                type="number"
                min={0}
                max={1440}
                className="input mono"
                style={{ width: 78 }}
                value={stealth.thirdPartyCookieTtlMinutes}
                onChange={(e) =>
                  patch({
                    thirdPartyCookieTtlMinutes: Math.max(0, Number(e.target.value) || 0),
                  })
                }
              />
              <FluentToggle
                checked={stealth.selfDestructThirdPartyCookies}
                onChange={(v) => patch({ selfDestructThirdPartyCookies: v })}
                ariaLabel={dict.stealth.thirdPartyCookies}
              />
            </div>
          </div>

          <div className="card-row">
            <div>
              <div className="row-title">{dict.stealth.blockWebrtc}</div>
              <div className="row-desc">{dict.stealth.blockWebrtcDesc}</div>
            </div>
            <FluentToggle
              checked={stealth.blockWebrtc}
              onChange={(v) => patch({ blockWebrtc: v })}
              ariaLabel={dict.stealth.blockWebrtc}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
