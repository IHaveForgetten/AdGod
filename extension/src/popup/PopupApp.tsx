import { useEffect, useState } from "react";
import { Crosshair, ScrollText, Settings, EyeOff, ShieldAlert, AlertTriangle } from "lucide-react";
import { getExtDict } from "../shared/i18n";
import { isDomainAllowlisted } from "../shared/storage";
import {
  formatBytes,
  formatNumber,
  type ExtensionSettings,
  type ExtensionStats,
  type TabStat,
} from "../shared/types";
import { useExtTheme } from "../shared/useExtTheme";

export function PopupApp() {
  const [settings, setSettings] = useState<ExtensionSettings | null>(null);
  const [stats, setStats] = useState<ExtensionStats | null>(null);
  const [tabStat, setTabStat] = useState<TabStat>({ blocked: 0, bytesSaved: 0 });
  const [activeTabId, setActiveTabId] = useState<number | undefined>(undefined);
  const [hostname, setHostname] = useState("");
  const [restricted, setRestricted] = useState(false);
  const [hasHostPerm, setHasHostPerm] = useState(true);

  useExtTheme(settings?.general.theme ?? "system");

  useEffect(() => {
    const load = async () => {
      try {
        const granted = await chrome.permissions.contains({
          origins: ["http://*/*", "https://*/*"],
        });
        setHasHostPerm(granted);
      } catch {
        setHasHostPerm(true);
      }
      const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
      const tid = tab?.id;
      setActiveTabId(tid);
      if (tab?.url && /^https?:\/\//i.test(tab.url)) {
        setHostname(new URL(tab.url).hostname.toLowerCase());
        setRestricted(false);
      } else {
        setRestricted(true);
      }
      const res = await chrome.runtime.sendMessage({ type: "GET_STATE", tabId: tid });
      if (res?.ok) {
        setSettings(res.settings);
        setStats(res.stats);
        setTabStat(res.tabStat ?? { blocked: 0, bytesSaved: 0 });
      }
    };
    void load();
  }, []);

  if (!settings || !stats) {
    return (
      <div className="popup-root" style={{ display: "grid", placeItems: "center" }}>
        <span style={{ color: "var(--text-muted)" }}>Loading...</span>
      </div>
    );
  }

  const dict = getExtDict(settings.general.language);
  const siteAllowlisted = hostname ? isDomainAllowlisted(hostname, settings) : false;
  const activeHere = settings.protectionEnabled && !restricted && !siteAllowlisted;

  const toggleGlobal = async () => {
    const res = await chrome.runtime.sendMessage({
      type: "TOGGLE_GLOBAL",
      enabled: !settings.protectionEnabled,
    });
    if (res?.ok) setSettings(res.settings);
  };

  const toggleSite = async () => {
    if (!hostname) {
      await toggleGlobal();
      return;
    }
    const res = await chrome.runtime.sendMessage({
      type: "TOGGLE_SITE",
      domain: hostname,
      enabled: siteAllowlisted,
    });
    if (res?.ok) setSettings(res.settings);
  };

  const launchPicker = async () => {
    await chrome.runtime.sendMessage({ type: "LAUNCH_PICKER", tabId: activeTabId });
    window.close();
  };

  const openLog = async () => {
    await chrome.tabs.create({ url: chrome.runtime.getURL("log/log.html") });
    window.close();
  };

  const toggleRuleset = async (key: "stealth" | "security") => {
    const next: ExtensionSettings = {
      ...settings,
      rulesets: { ...settings.rulesets, [key]: !settings.rulesets[key] },
    };
    const res = await chrome.runtime.sendMessage({ type: "UPDATE_SETTINGS", settings: next });
    if (res?.ok) setSettings(res.settings);
  };

  const grantHostPermission = () => {
    // Call chrome.permissions.request synchronously as the first call inside the click handler
    const reqPromise = chrome.permissions.request({
      origins: ["http://*/*", "https://*/*"],
    });
    void (async () => {
      try {
        const ok = await reqPromise;
        setHasHostPerm(Boolean(ok));
      } catch {
        // user dismissed or unsupported
      }
    })();
  };

  return (
    <div className="popup-root">
      <div className="row">
        <div className="row" style={{ gap: 7, fontWeight: 700, fontSize: 14 }}>
          <svg width="20" height="20" viewBox="0 0 32 32" fill="none">
            <path
              d="M16 3L5 7.5V15.5C5 22.6 9.7 27.7 16 29C22.3 27.7 27 22.6 27 15.5V7.5L16 3Z"
              fill={settings.protectionEnabled ? "#67B279" : "#8A8F98"}
            />
            <path
              d="M11 16L14.5 19.5L21.5 12.5"
              stroke="#fff"
              strokeWidth="2.8"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
          <span>{dict.appName}</span>
        </div>
        <div className="spacer" />
        <button
          type="button"
          className="toggle"
          role="switch"
          aria-checked={settings.protectionEnabled}
          aria-label={dict.protected}
          onClick={toggleGlobal}
        />
        <button
          type="button"
          className="icon-btn"
          title={dict.openLog}
          onClick={openLog}
        >
          <ScrollText size={16} />
        </button>
        <button
          type="button"
          className="icon-btn"
          title={dict.openOptions}
          onClick={() => chrome.runtime.openOptionsPage()}
        >
          <Settings size={16} />
        </button>
      </div>

      {!hasHostPerm && (
        <div
          className="card"
          style={{
            marginTop: 10,
            padding: "10px 12px",
            background: "var(--warning-soft)",
            borderColor: "rgba(245, 166, 35, 0.4)",
          }}
        >
          <div className="row" style={{ gap: 8, alignItems: "flex-start" }}>
            <AlertTriangle size={16} style={{ color: "var(--warning)", flexShrink: 0, marginTop: 2 }} />
            <div style={{ flex: 1 }}>
              <div style={{ fontWeight: 600, fontSize: 12 }}>{dict.hostPermTitle}</div>
              <div style={{ fontSize: 11, color: "var(--text-secondary)", marginBottom: 6 }}>
                {dict.hostPermDesc}
              </div>
              <button type="button" className="btn btn-primary btn-sm" onClick={grantHostPermission}>
                {dict.grantHostPerm}
              </button>
            </div>
          </div>
        </div>
      )}

      <section className={`popup-hero${activeHere ? " on" : ""}`}>
        <div
          className="mono"
          style={{ fontSize: 12, color: "var(--text-muted)", marginBottom: 8 }}
        >
          {restricted ? dict.restrictedPage : hostname}
        </div>
        <button
          type="button"
          className="popup-shield-btn"
          aria-label={activeHere ? dict.siteProtected : dict.sitePaused}
          onClick={toggleSite}
        >
          <svg width="74" height="74" viewBox="0 0 96 96" fill="none">
            <path
              d="M48 8L15 21.5V46C15 66.8 29 82.4 48 87C67 82.4 81 66.8 81 46V21.5L48 8Z"
              fill={activeHere ? "#67B279" : "#7B8492"}
            />
            {activeHere ? (
              <path
                d="M33 48L43.5 58.5L64 38"
                stroke="#fff"
                strokeWidth="7"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            ) : (
              <path
                d="M40 37V58M56 37V58"
                stroke="#fff"
                strokeWidth="7"
                strokeLinecap="round"
              />
            )}
          </svg>
        </button>
        <div style={{ fontWeight: 600, fontSize: 15, marginTop: 4 }}>
          {!settings.protectionEnabled
            ? dict.paused
            : restricted
              ? dict.protected
              : siteAllowlisted
                ? dict.sitePaused
                : dict.siteProtected}
        </div>

        <div
          style={{
            display: "grid",
            gridTemplateColumns: "1fr 1fr",
            gap: 10,
            width: "100%",
            marginTop: 14,
            paddingTop: 12,
            borderTop: "1px solid var(--border)",
          }}
        >
          <div>
            <div style={{ fontSize: 11, color: "var(--text-muted)" }}>{dict.pageBlocked}</div>
            <div className="mono" style={{ fontSize: 18, fontWeight: 700, color: "var(--accent)" }}>
              {formatNumber(tabStat.blocked)}
            </div>
          </div>
          <div>
            <div style={{ fontSize: 11, color: "var(--text-muted)" }}>{dict.totalBlocked}</div>
            <div className="mono" style={{ fontSize: 18, fontWeight: 700 }}>
              {formatNumber(stats.totalBlocked)}
            </div>
            <div style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
              {dict.dataSaved}: {formatBytes(stats.bytesSaved)}
            </div>
          </div>
        </div>
      </section>

      <div className="row" style={{ marginBottom: 8 }}>
        <button
          type="button"
          className={`btn btn-sm${settings.rulesets.stealth ? " btn-primary" : ""}`}
          style={{ flex: 1 }}
          onClick={() => toggleRuleset("stealth")}
        >
          <EyeOff size={14} />
          {dict.stealthLabel}
        </button>
        <button
          type="button"
          className={`btn btn-sm${settings.rulesets.security ? " btn-primary" : ""}`}
          style={{ flex: 1 }}
          onClick={() => toggleRuleset("security")}
        >
          <ShieldAlert size={14} />
          {dict.securityLabel}
        </button>
      </div>

      <div className="stack">
        <button
          type="button"
          className="btn"
          style={{ width: "100%", justifyContent: "flex-start" }}
          disabled={restricted || !settings.protectionEnabled}
          onClick={launchPicker}
        >
          <Crosshair size={15} style={{ color: "var(--accent)" }} />
          {dict.pickElement}
        </button>
        <button
          type="button"
          className="btn"
          style={{ width: "100%", justifyContent: "flex-start" }}
          onClick={openLog}
        >
          <ScrollText size={15} style={{ color: "var(--info)" }} />
          {dict.openLog}
        </button>
        <button
          type="button"
          className="btn"
          style={{ width: "100%", justifyContent: "flex-start" }}
          onClick={() => chrome.runtime.openOptionsPage()}
        >
          <Settings size={15} style={{ color: "var(--text-secondary)" }} />
          {dict.openOptions}
        </button>
      </div>
    </div>
  );
}
