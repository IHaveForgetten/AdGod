import { useEffect, useMemo, useRef, useState } from "react";
import {
  Settings,
  Filter,
  EyeOff,
  ListFilter,
  CheckCircle2,
  Puzzle,
  BarChart3,
  Plus,
  Trash2,
  RefreshCw,
  Wand2,
  Upload,
  Download,
  X,
  AlertTriangle,
  MonitorCheck,
  Unplug,
  ExternalLink,
} from "lucide-react";
import { parseUserScriptMeta } from "../shared/adblockParser";
import { getExtDict } from "../shared/i18n";
import {
  formatBytes,
  formatNumber,
  type DesktopBridgeState,
  type DesktopIntegrationMode,
  type DesktopStatisticsBundle,
  type ExtensionSettings,
  type ExtensionStats,
  type Language,
  type ThemeMode,
  type UserRule,
} from "../shared/types";
import { useExtTheme } from "../shared/useExtTheme";

type OptionsTab =
  | "general"
  | "filters"
  | "stealth"
  | "userRules"
  | "allowlist"
  | "extensions"
  | "stats";

function Toggle({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      className="toggle"
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange(!checked)}
    />
  );
}

export function OptionsApp() {
  const [tab, setTab] = useState<OptionsTab>("general");
  const [settings, setSettings] = useState<ExtensionSettings | null>(null);
  const [stats, setStats] = useState<ExtensionStats | null>(null);
  const [desktopState, setDesktopState] = useState<DesktopBridgeState | null>(null);
  const [syncStatusMsg, setSyncStatusMsg] = useState<string | null>(null);
  const [syncBusy, setSyncBusy] = useState(false);
  const [usAvailable, setUsAvailable] = useState(false);
  const [hasHostPerm, setHasHostPerm] = useState(true);
  const [statsSource, setStatsSource] = useState<"desktop" | "local">("local");
  const [statsRange, setStatsRange] = useState<"24h" | "7d" | "30d" | "all">("24h");
  const [desktopStats, setDesktopStats] = useState<DesktopStatisticsBundle | null>(null);
  const [desktopStatsLoading, setDesktopStatsLoading] = useState(false);
  const [desktopStatsErr, setDesktopStatsErr] = useState<string | null>(null);
  const statsSourceInitRef = useRef(false);

  const [newRule, setNewRule] = useState("");
  const [bulkMode, setBulkMode] = useState(false);
  const [bulkText, setBulkText] = useState("");
  const [newAllow, setNewAllow] = useState("");
  const [newParam, setNewParam] = useState("");
  const [subName, setSubName] = useState("");
  const [subUrl, setSubUrl] = useState("");
  const [updatingSubs, setUpdatingSubs] = useState(false);

  // Rule wizard modal
  const wizardRef = useRef<HTMLDialogElement>(null);
  const [wizardOpen, setWizardOpen] = useState(false);
  const [wAction, setWAction] = useState<"block" | "allow">("block");
  const [wDomain, setWDomain] = useState("");
  const [wType, setWType] = useState("all");
  const [wThirdParty, setWThirdParty] = useState(false);

  // Clear stats confirm modal
  const clearRef = useRef<HTMLDialogElement>(null);
  const [clearOpen, setClearOpen] = useState(false);

  // Script editor modal
  const scriptRef = useRef<HTMLDialogElement>(null);
  const [scriptOpen, setScriptOpen] = useState(false);
  const [scriptId, setScriptId] = useState<string | null>(null);
  const [scriptCode, setScriptCode] = useState("");
  const fileImportRef = useRef<HTMLInputElement>(null);
  const settingsImportRef = useRef<HTMLInputElement>(null);

  useExtTheme(settings?.general.theme ?? "system");

  const reload = async () => {
    try {
      const granted = await chrome.permissions.contains({
        origins: ["http://*/*", "https://*/*"],
      });
      setHasHostPerm(granted);
    } catch {
      setHasHostPerm(true);
    }
    const res = await chrome.runtime.sendMessage({ type: "GET_STATE" });
    if (res?.ok) {
      setSettings(res.settings);
      setStats(res.stats);
      setDesktopState(res.desktopState ?? null);
      setUsAvailable(Boolean(res.userScriptsAvailable));
      if (!statsSourceInitRef.current) {
        statsSourceInitRef.current = true;
        if (res.settings?.desktop?.mode === "auto" && res.desktopState?.connected) {
          setStatsSource("desktop");
        }
      }
    }
  };

  const loadDesktopStats = async (range: "24h" | "7d" | "30d" | "all") => {
    setDesktopStatsLoading(true);
    setDesktopStatsErr(null);
    try {
      const res = await chrome.runtime.sendMessage({ type: "GET_DESKTOP_STATS", range });
      if (res?.ok && res.bundle) {
        setDesktopStats(res.bundle as DesktopStatisticsBundle);
      } else {
        setDesktopStats(null);
        setDesktopStatsErr(res?.error ?? "offline");
      }
    } catch {
      setDesktopStats(null);
      setDesktopStatsErr("offline");
    } finally {
      setDesktopStatsLoading(false);
    }
  };

  useEffect(() => {
    void reload();
  }, []);

  useEffect(() => {
    if (tab === "stats" && statsSource === "desktop") {
      void loadDesktopStats(statsRange);
    }
  }, [tab, statsSource, statsRange]);

  useEffect(() => {
    const d = wizardRef.current;
    if (d) {
      if (wizardOpen && !d.open) d.showModal();
      if (!wizardOpen && d.open) d.close();
    }
  }, [wizardOpen]);

  useEffect(() => {
    const d = clearRef.current;
    if (d) {
      if (clearOpen && !d.open) d.showModal();
      if (!clearOpen && d.open) d.close();
    }
  }, [clearOpen]);

  useEffect(() => {
    const d = scriptRef.current;
    if (d) {
      if (scriptOpen && !d.open) d.showModal();
      if (!scriptOpen && d.open) d.close();
    }
  }, [scriptOpen]);

  const wizardPreview = useMemo(() => {
    const clean = wDomain.trim().replace(/^https?:\/\//, "").replace(/\/.*$/, "");
    if (!clean) return "";
    const prefix = wAction === "allow" ? "@@" : "";
    const opts: string[] = [];
    if (wType !== "all") opts.push(wType);
    if (wThirdParty) opts.push("third-party");
    return opts.length > 0 ? `${prefix}||${clean}^$${opts.join(",")}` : `${prefix}||${clean}^`;
  }, [wAction, wDomain, wType, wThirdParty]);

  if (!settings || !stats) {
    return <div style={{ padding: 32, color: "var(--text-muted)" }}>Loading...</div>;
  }

  const dict = getExtDict(settings.general.language);

  const commit = async (next: ExtensionSettings) => {
    setSettings(next);
    const res = await chrome.runtime.sendMessage({ type: "UPDATE_SETTINGS", settings: next });
    if (res?.ok) {
      setSettings(res.settings);
      if (res.desktopState) setDesktopState(res.desktopState);
    }
  };

  const syncScripts = async (next: ExtensionSettings) => {
    await commit(next);
    const res = await chrome.runtime.sendMessage({ type: "SYNC_USERSCRIPTS" });
    if (res?.ok) setUsAvailable(Boolean(res.available));
  };

  const exportSettings = () => {
    const blob = new Blob([JSON.stringify(settings, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "adgod-extension-settings.json";
    a.click();
    URL.revokeObjectURL(url);
  };

  const navItems: Array<{ id: OptionsTab; label: string; icon: typeof Settings }> = [
    { id: "general", label: dict.tabs.general, icon: Settings },
    { id: "filters", label: dict.tabs.filters, icon: Filter },
    { id: "stealth", label: dict.tabs.stealth, icon: EyeOff },
    { id: "userRules", label: dict.tabs.userRules, icon: ListFilter },
    { id: "allowlist", label: dict.tabs.allowlist, icon: CheckCircle2 },
    { id: "extensions", label: dict.tabs.extensions, icon: Puzzle },
    { id: "stats", label: dict.tabs.stats, icon: BarChart3 },
  ];

  const companies = Object.values(stats.companies).sort((a, b) => b.blocked - a.blocked);
  const domains = Object.values(stats.domains).sort((a, b) => b.blocked - a.blocked).slice(0, 30);

  const requestHostPerm = () => {
    // Synchronous first call preserves user gesture in Firefox & Chrome
    const reqPromise = chrome.permissions.request({
      origins: ["http://*/*", "https://*/*"],
    });
    void (async () => {
      try {
        const ok = await reqPromise;
        setHasHostPerm(Boolean(ok));
      } catch {
        // user dismissed
      }
    })();
  };

  const requestUserScriptsPerm = () => {
    try {
      // Optional-only permission in Firefox; Chrome throws synchronously if not optional
      const reqPromise = chrome.permissions.request({
        permissions: ["userScripts"] as chrome.runtime.ManifestPermission[],
      });
      void (async () => {
        try {
          const ok = await reqPromise;
          if (ok) {
            await chrome.runtime.sendMessage({ type: "SYNC_USERSCRIPTS" });
          }
          await reload();
        } catch {
          await reload();
        }
      })();
    } catch {
      void reload();
    }
  };

  const isIntegratedGlobal =
    settings.desktop.mode === "auto" && Boolean(desktopState?.connected);
  const effectiveGlobalOn = isIntegratedGlobal
    ? Boolean(desktopState?.protectionEnabled)
    : settings.protectionEnabled;

  return (
    <div className="options-shell">
      <aside className="options-sidebar">
        <div className="row" style={{ padding: "4px 10px 16px", gap: 8, fontWeight: 700, fontSize: 15 }}>
          <svg width="22" height="22" viewBox="0 0 32 32" fill="none">
            <path
              d="M16 3L5 7.5V15.5C5 22.6 9.7 27.7 16 29C22.3 27.7 27 22.6 27 15.5V7.5L16 3Z"
              fill={effectiveGlobalOn ? "#67B279" : "#8A8F98"}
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

        {navItems.map((item) => {
          const Icon = item.icon;
          return (
            <button
              key={item.id}
              type="button"
              className={`nav-item${tab === item.id ? " active" : ""}`}
              onClick={() => setTab(item.id)}
            >
              <Icon size={16} />
              <span>{item.label}</span>
            </button>
          );
        })}

        <div className="spacer" />
        <div className="card-row" style={{ padding: "10px 12px" }}>
          <span style={{ fontSize: 12, fontWeight: 600 }}>
            {effectiveGlobalOn ? dict.protected : dict.paused}
          </span>
          <Toggle
            checked={effectiveGlobalOn}
            onChange={async (v) => {
              const res = await chrome.runtime.sendMessage({
                type: "TOGGLE_GLOBAL",
                enabled: v,
              });
              if (res?.ok) {
                setSettings(res.settings);
                if (res.desktopState) setDesktopState(res.desktopState);
              }
            }}
            label={dict.protected}
          />
        </div>
      </aside>

      <main className="options-main scroller">
        {!hasHostPerm && (
          <div
            className="card"
            style={{
              marginBottom: 16,
              background: "var(--warning-soft)",
              borderColor: "rgba(245, 166, 35, 0.4)",
            }}
          >
            <div className="row">
              <AlertTriangle size={18} style={{ color: "var(--warning)", flexShrink: 0 }} />
              <div style={{ flex: 1 }}>
                <div style={{ fontWeight: 600 }}>{dict.hostPermTitle}</div>
                <div style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                  {dict.hostPermDesc}
                </div>
              </div>
              <button type="button" className="btn btn-primary btn-sm" onClick={requestHostPerm}>
                {dict.grantHostPerm}
              </button>
            </div>
          </div>
        )}

        {tab === "general" && (
          <div>
            <h1 style={{ margin: "0 0 18px", fontSize: 22 }}>{dict.general.title}</h1>
            <div className="stack">
              <div className="card-row">
                <span style={{ fontWeight: 600 }}>{dict.general.theme}</span>
                <div className="segmented">
                  {(
                    [
                      ["system", dict.general.themeSystem],
                      ["light", dict.general.themeLight],
                      ["dark", dict.general.themeDark],
                    ] as Array<[ThemeMode, string]>
                  ).map(([mode, label]) => (
                    <button
                      key={mode}
                      type="button"
                      className={settings.general.theme === mode ? "active" : ""}
                      onClick={() => commit({ ...settings, general: { ...settings.general, theme: mode } })}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="card-row">
                <span style={{ fontWeight: 600 }}>{dict.general.language}</span>
                <div className="segmented">
                  {(
                    [
                      ["zh-CN", "简体中文"],
                      ["en-US", "English"],
                    ] as Array<[Language, string]>
                  ).map(([lang, label]) => (
                    <button
                      key={lang}
                      type="button"
                      className={settings.general.language === lang ? "active" : ""}
                      onClick={() =>
                        commit({ ...settings, general: { ...settings.general, language: lang } })
                      }
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="card-row">
                <span style={{ fontWeight: 600 }}>{dict.general.showBadge}</span>
                <Toggle
                  checked={settings.general.showBadge}
                  onChange={(v) =>
                    commit({ ...settings, general: { ...settings.general, showBadge: v } })
                  }
                  label={dict.general.showBadge}
                />
              </div>

              <div className="card">
                <div className="row" style={{ marginBottom: 10 }}>
                  <span style={{ fontWeight: 600, fontSize: 14 }}>
                    {dict.desktop.sectionTitle}
                  </span>
                  <div className="spacer" />
                  <span
                    className={`badge ${desktopState?.connected ? "badge-ok" : "badge-info"}`}
                  >
                    {desktopState?.connected ? (
                      <>
                        <MonitorCheck size={12} />
                        {dict.desktop.connectedStatus}
                        {desktopState.version ? ` v${desktopState.version}` : ""}
                      </>
                    ) : (
                      <>
                        <Unplug size={12} />
                        {dict.desktop.disconnectedStatus}
                      </>
                    )}
                  </span>
                </div>
                <div
                  style={{
                    fontSize: 12,
                    color: "var(--text-secondary)",
                    marginBottom: 12,
                  }}
                >
                  {dict.desktop.modeHint}
                </div>

                <div className="stack">
                  <div className="row">
                    <span style={{ fontWeight: 600, minWidth: 120 }}>
                      {dict.desktop.modeLabel}
                    </span>
                    <div className="spacer" />
                    <div className="segmented">
                      {(
                        [
                          ["auto", dict.desktop.modeAuto],
                          ["standalone", dict.desktop.modeStandalone],
                        ] as Array<[DesktopIntegrationMode, string]>
                      ).map(([mode, label]) => (
                        <button
                          key={mode}
                          type="button"
                          className={settings.desktop.mode === mode ? "active" : ""}
                          onClick={() =>
                            commit({
                              ...settings,
                              desktop: { ...settings.desktop, mode },
                            })
                          }
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="row">
                    <span style={{ fontWeight: 600, minWidth: 120 }}>
                      {dict.desktop.portLabel}
                    </span>
                    <div className="spacer" />
                    <input
                      type="number"
                      min={1}
                      max={65535}
                      className="input mono"
                      style={{ width: 110 }}
                      value={settings.desktop.bridgePort}
                      onChange={(e) => {
                        const port = parseInt(e.target.value, 10);
                        if (Number.isInteger(port) && port > 0 && port <= 65535) {
                          void commit({
                            ...settings,
                            desktop: { ...settings.desktop, bridgePort: port },
                          });
                        }
                      }}
                    />
                  </div>

                  <div className="row">
                    <span style={{ fontWeight: 500 }}>{dict.desktop.autoSyncLabel}</span>
                    <div className="spacer" />
                    <Toggle
                      checked={settings.desktop.autoSyncRules}
                      onChange={(v) =>
                        commit({
                          ...settings,
                          desktop: { ...settings.desktop, autoSyncRules: v },
                        })
                      }
                      label={dict.desktop.autoSyncLabel}
                    />
                  </div>

                  <div className="row" style={{ marginTop: 4 }}>
                    <button
                      type="button"
                      className="btn btn-sm"
                      disabled={syncBusy}
                      onClick={async () => {
                        setSyncBusy(true);
                        setSyncStatusMsg(null);
                        try {
                          const res = await chrome.runtime.sendMessage({
                            type: "REFRESH_DESKTOP_STATUS",
                          });
                          if (res?.ok && res.desktopState) {
                            setDesktopState(res.desktopState);
                            setSyncStatusMsg(
                              res.desktopState.connected
                                ? dict.desktop.connectedStatus
                                : dict.desktop.syncFail
                            );
                          }
                        } finally {
                          setSyncBusy(false);
                        }
                      }}
                    >
                      <RefreshCw size={13} />
                      {dict.desktop.checkBtn}
                    </button>
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      disabled={syncBusy}
                      onClick={async () => {
                        setSyncBusy(true);
                        setSyncStatusMsg(null);
                        try {
                          const res = await chrome.runtime.sendMessage({
                            type: "SYNC_WITH_DESKTOP",
                          });
                          if (res?.ok) {
                            setSettings(res.settings);
                            if (res.desktopState) setDesktopState(res.desktopState);
                            const s = res.summary;
                            setSyncStatusMsg(
                              `${dict.desktop.syncDone} (+${s.addedToDesktopRules} / +${s.addedToExtRules} rules, +${s.addedToDesktopAllowlist} / +${s.addedToExtAllowlist} sites)`
                            );
                          } else {
                            setSyncStatusMsg(dict.desktop.syncFail);
                          }
                        } finally {
                          setSyncBusy(false);
                        }
                      }}
                    >
                      <RefreshCw size={13} />
                      {dict.desktop.syncBtn}
                    </button>
                    {desktopState?.connected && (
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={() =>
                          void chrome.runtime.sendMessage({ type: "OPEN_DESKTOP_PAGE" })
                        }
                      >
                        <ExternalLink size={13} />
                        {dict.desktop.openAppBtn}
                      </button>
                    )}
                    {syncStatusMsg && (
                      <span style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                        {syncStatusMsg}
                      </span>
                    )}
                  </div>
                </div>
              </div>

              <div className="card">
                <div style={{ fontWeight: 600, marginBottom: 10 }}>{dict.general.backup}</div>
                <div className="row">
                  <button type="button" className="btn btn-sm" onClick={exportSettings}>
                    <Download size={14} />
                    {dict.general.exportBtn}
                  </button>
                  <input
                    ref={settingsImportRef}
                    type="file"
                    accept=".json"
                    style={{ display: "none" }}
                    onChange={async (e) => {
                      const f = e.target.files?.[0];
                      if (f) {
                        try {
                          const parsed = JSON.parse(await f.text()) as ExtensionSettings;
                          await commit(parsed);
                        } catch {
                          // ignore invalid JSON
                        }
                      }
                      e.target.value = "";
                    }}
                  />
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => settingsImportRef.current?.click()}
                  >
                    <Upload size={14} />
                    {dict.general.importBtn}
                  </button>
                </div>
              </div>
            </div>
          </div>
        )}

        {tab === "filters" && (
          <div>
            <h1 style={{ margin: "0 0 6px", fontSize: 22 }}>{dict.filters.title}</h1>
            <p style={{ margin: "0 0 16px", color: "var(--text-secondary)" }}>
              {dict.filters.subtitle}
            </p>
            <div className="stack" style={{ marginBottom: 22 }}>
              {(
                [
                  ["ads", dict.filters.ads],
                  ["privacy", dict.filters.privacy],
                  ["annoyances", dict.filters.annoyances],
                  ["stealth", dict.filters.stealth],
                  ["security", dict.filters.security],
                ] as const
              ).map(([key, label]) => (
                <div key={key} className="card-row">
                  <div className="row">
                    <span style={{ fontWeight: 600 }}>{label}</span>
                    <span className="badge badge-ok">Static MV3</span>
                  </div>
                  <Toggle
                    checked={settings.rulesets[key]}
                    onChange={(v) =>
                      commit({ ...settings, rulesets: { ...settings.rulesets, [key]: v } })
                    }
                    label={label}
                  />
                </div>
              ))}
            </div>

            <div className="row" style={{ marginBottom: 10 }}>
              <h2 style={{ margin: 0, fontSize: 16 }}>{dict.filters.customTitle}</h2>
              <div className="spacer" />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                disabled={updatingSubs}
                onClick={async () => {
                  setUpdatingSubs(true);
                  try {
                    const res = await chrome.runtime.sendMessage({ type: "UPDATE_SUBSCRIPTIONS" });
                    if (res?.ok) setSettings(res.settings);
                  } finally {
                    setUpdatingSubs(false);
                  }
                }}
              >
                <RefreshCw size={14} />
                {dict.filters.updateAll}
              </button>
            </div>

            <div className="row" style={{ marginBottom: 12 }}>
              <input
                type="text"
                className="input"
                placeholder="Name"
                value={subName}
                onChange={(e) => setSubName(e.target.value)}
              />
              <input
                type="url"
                className="input mono"
                style={{ flex: 1 }}
                placeholder="https://filters.adtidy.org/extension/chromium/filters/2.txt"
                value={subUrl}
                onChange={(e) => setSubUrl(e.target.value)}
              />
              <button
                type="button"
                className="btn btn-sm"
                disabled={!subName.trim() || !subUrl.trim()}
                onClick={async () => {
                  const next = {
                    ...settings,
                    subscriptions: [
                      ...settings.subscriptions,
                      {
                        id: `sub-${Date.now()}`,
                        name: subName.trim(),
                        url: subUrl.trim(),
                        enabled: true,
                        ruleCount: 0,
                        lastUpdated: null,
                        lastError: null,
                      },
                    ],
                  };
                  setSubName("");
                  setSubUrl("");
                  await commit(next);
                  const res = await chrome.runtime.sendMessage({ type: "UPDATE_SUBSCRIPTIONS" });
                  if (res?.ok) setSettings(res.settings);
                }}
              >
                <Plus size={14} />
                {dict.filters.addSub}
              </button>
            </div>

            <div className="stack">
              {settings.subscriptions.map((sub) => (
                <div key={sub.id} className="card-row">
                  <div>
                    <div style={{ fontWeight: 600 }}>{sub.name}</div>
                    <div className="mono" style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                      {sub.url} · {sub.ruleCount} rules
                    </div>
                    {sub.lastError && (
                      <div style={{ fontSize: 11.5, color: "var(--danger)" }}>{sub.lastError}</div>
                    )}
                  </div>
                  <div className="row">
                    <button
                      type="button"
                      className="icon-btn"
                      onClick={() =>
                        commit({
                          ...settings,
                          subscriptions: settings.subscriptions.filter((s) => s.id !== sub.id),
                        })
                      }
                    >
                      <Trash2 size={14} />
                    </button>
                    <Toggle
                      checked={sub.enabled}
                      onChange={(v) =>
                        commit({
                          ...settings,
                          subscriptions: settings.subscriptions.map((s) =>
                            s.id === sub.id ? { ...s, enabled: v } : s
                          ),
                        })
                      }
                      label={sub.name}
                    />
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === "stealth" && (
          <div>
            <h1 style={{ margin: "0 0 18px", fontSize: 22 }}>{dict.stealth.title}</h1>
            <div className="stack">
              <div className="card">
                <div className="row" style={{ marginBottom: 10 }}>
                  <span style={{ fontWeight: 600 }}>{dict.stealth.stripParams}</span>
                  <div className="spacer" />
                  <Toggle
                    checked={settings.stealth.stripTrackingParams}
                    onChange={(v) =>
                      commit({
                        ...settings,
                        stealth: { ...settings.stealth, stripTrackingParams: v },
                      })
                    }
                    label={dict.stealth.stripParams}
                  />
                </div>
                <div className="tag-list" style={{ marginBottom: 10 }}>
                  {settings.stealth.trackingParams.map((p) => (
                    <span key={p} className="tag">
                      {p}
                      <button
                        type="button"
                        onClick={() =>
                          commit({
                            ...settings,
                            stealth: {
                              ...settings.stealth,
                              trackingParams: settings.stealth.trackingParams.filter((x) => x !== p),
                            },
                          })
                        }
                      >
                        ×
                      </button>
                    </span>
                  ))}
                </div>
                <div className="row">
                  <input
                    type="text"
                    className="input mono"
                    placeholder="param_name"
                    value={newParam}
                    onChange={(e) => setNewParam(e.target.value)}
                  />
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => {
                      if (!newParam.trim()) return;
                      commit({
                        ...settings,
                        stealth: {
                          ...settings.stealth,
                          trackingParams: Array.from(
                            new Set([...settings.stealth.trackingParams, newParam.trim()])
                          ),
                        },
                      });
                      setNewParam("");
                    }}
                  >
                    {dict.userRules.add}
                  </button>
                </div>
              </div>

              <div className="card-row">
                <span style={{ fontWeight: 600 }}>{dict.stealth.sendDnt}</span>
                <Toggle
                  checked={settings.stealth.sendDntGpc}
                  onChange={(v) =>
                    commit({ ...settings, stealth: { ...settings.stealth, sendDntGpc: v } })
                  }
                  label={dict.stealth.sendDnt}
                />
              </div>

              <div className="card-row">
                <span style={{ fontWeight: 600 }}>{dict.stealth.stripXClient}</span>
                <Toggle
                  checked={settings.stealth.stripXClientData}
                  onChange={(v) =>
                    commit({ ...settings, stealth: { ...settings.stealth, stripXClientData: v } })
                  }
                  label={dict.stealth.stripXClient}
                />
              </div>

              <div className="card-row">
                <span style={{ fontWeight: 600 }}>{dict.stealth.hideReferer}</span>
                <Toggle
                  checked={settings.stealth.hideThirdPartyReferer}
                  onChange={(v) =>
                    commit({
                      ...settings,
                      stealth: { ...settings.stealth, hideThirdPartyReferer: v },
                    })
                  }
                  label={dict.stealth.hideReferer}
                />
              </div>

              <div className="card">
                <div className="row" style={{ marginBottom: settings.stealth.spoofUserAgent ? 10 : 0 }}>
                  <span style={{ fontWeight: 600 }}>{dict.stealth.spoofUa}</span>
                  <div className="spacer" />
                  <Toggle
                    checked={settings.stealth.spoofUserAgent}
                    onChange={(v) =>
                      commit({ ...settings, stealth: { ...settings.stealth, spoofUserAgent: v } })
                    }
                    label={dict.stealth.spoofUa}
                  />
                </div>
                {settings.stealth.spoofUserAgent && (
                  <input
                    type="text"
                    className="input mono"
                    style={{ width: "100%" }}
                    value={settings.stealth.customUserAgent}
                    onChange={(e) =>
                      commit({
                        ...settings,
                        stealth: { ...settings.stealth, customUserAgent: e.target.value },
                      })
                    }
                  />
                )}
              </div>

              <div className="card-row">
                <span style={{ fontWeight: 600 }}>{dict.stealth.blockWebrtc}</span>
                <Toggle
                  checked={settings.stealth.blockWebrtc}
                  onChange={(v) =>
                    commit({ ...settings, stealth: { ...settings.stealth, blockWebrtc: v } })
                  }
                  label={dict.stealth.blockWebrtc}
                />
              </div>
            </div>
          </div>
        )}

        {tab === "userRules" && (
          <div>
            <h1 style={{ margin: "0 0 14px", fontSize: 22 }}>{dict.userRules.title}</h1>
            <div className="row" style={{ marginBottom: 12 }}>
              <input
                type="text"
                className="input mono"
                style={{ flex: 1 }}
                placeholder={dict.userRules.addPlaceholder}
                value={newRule}
                onChange={(e) => setNewRule(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && newRule.trim()) {
                    const entry: UserRule = {
                      id: `ur-${Date.now()}`,
                      rule: newRule.trim(),
                      enabled: true,
                    };
                    void commit({ ...settings, userRules: [entry, ...settings.userRules] });
                    setNewRule("");
                  }
                }}
              />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={() => {
                  if (!newRule.trim()) return;
                  void commit({
                    ...settings,
                    userRules: [
                      { id: `ur-${Date.now()}`, rule: newRule.trim(), enabled: true },
                      ...settings.userRules,
                    ],
                  });
                  setNewRule("");
                }}
              >
                <Plus size={14} />
                {dict.userRules.add}
              </button>
              <button type="button" className="btn btn-sm" onClick={() => setWizardOpen(true)}>
                <Wand2 size={14} />
                {dict.userRules.wizard}
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => {
                  if (!bulkMode) setBulkText(settings.userRules.map((r) => r.rule).join("\n"));
                  setBulkMode(!bulkMode);
                }}
              >
                {dict.userRules.bulk}
              </button>
            </div>

            {bulkMode ? (
              <div className="card">
                <textarea
                  rows={12}
                  className="textarea"
                  value={bulkText}
                  onChange={(e) => setBulkText(e.target.value)}
                />
                <div className="row" style={{ justifyContent: "flex-end", marginTop: 10 }}>
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={async () => {
                      const nextRules: UserRule[] = bulkText
                        .split("\n")
                        .map((s) => s.trim())
                        .filter(Boolean)
                        .map((rule, i) => ({ id: `bulk-${Date.now()}-${i}`, rule, enabled: true }));
                      await commit({ ...settings, userRules: nextRules });
                      setBulkMode(false);
                    }}
                  >
                    {dict.userRules.save}
                  </button>
                </div>
              </div>
            ) : (
              <div className="stack">
                {settings.userRules.map((r) => (
                  <div key={r.id} className="card-row">
                    <div>
                      <div
                        className="mono"
                        style={{
                          color: r.rule.startsWith("@@") ? "var(--accent)" : "var(--text)",
                        }}
                      >
                        {r.rule}
                      </div>
                      {r.comment && (
                        <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{r.comment}</div>
                      )}
                    </div>
                    <div className="row">
                      <Toggle
                        checked={r.enabled}
                        onChange={(v) =>
                          commit({
                            ...settings,
                            userRules: settings.userRules.map((x) =>
                              x.id === r.id ? { ...x, enabled: v } : x
                            ),
                          })
                        }
                        label={r.rule}
                      />
                      <button
                        type="button"
                        className="icon-btn"
                        onClick={() =>
                          commit({
                            ...settings,
                            userRules: settings.userRules.filter((x) => x.id !== r.id),
                          })
                        }
                      >
                        <Trash2 size={14} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {tab === "allowlist" && (
          <div>
            <h1 style={{ margin: "0 0 14px", fontSize: 22 }}>{dict.allowlist.title}</h1>
            <div className="card-row" style={{ marginBottom: 12 }}>
              <span style={{ fontWeight: 600 }}>{dict.allowlist.inverted}</span>
              <Toggle
                checked={settings.allowlistInverted}
                onChange={(v) => commit({ ...settings, allowlistInverted: v })}
                label={dict.allowlist.inverted}
              />
            </div>
            <div className="row" style={{ marginBottom: 12 }}>
              <input
                type="text"
                className="input mono"
                style={{ flex: 1 }}
                placeholder={dict.allowlist.placeholder}
                value={newAllow}
                onChange={(e) => setNewAllow(e.target.value)}
              />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={() => {
                  if (!newAllow.trim()) return;
                  void commit({
                    ...settings,
                    allowlist: Array.from(new Set([...settings.allowlist, newAllow.trim().toLowerCase()])),
                  });
                  setNewAllow("");
                }}
              >
                <Plus size={14} />
                {dict.userRules.add}
              </button>
            </div>
            <div className="card">
              <div className="tag-list">
                {settings.allowlist.map((dom) => (
                  <span key={dom} className="tag">
                    {dom}
                    <button
                      type="button"
                      onClick={() =>
                        commit({
                          ...settings,
                          allowlist: settings.allowlist.filter((d) => d !== dom),
                        })
                      }
                    >
                      ×
                    </button>
                  </span>
                ))}
              </div>
            </div>
          </div>
        )}

        {tab === "extensions" && (
          <div>
            <div className="row" style={{ marginBottom: 14 }}>
              <h1 style={{ margin: 0, fontSize: 22 }}>{dict.extensions.title}</h1>
              <div className="spacer" />
              <input
                ref={fileImportRef}
                type="file"
                accept=".js,.user.js"
                style={{ display: "none" }}
                onChange={async (e) => {
                  const file = e.target.files?.[0];
                  if (file) {
                    const code = await file.text();
                    const item = parseUserScriptMeta(code, `us-${Date.now()}`);
                    await syncScripts({ ...settings, userScripts: [...settings.userScripts, item] });
                  }
                  e.target.value = "";
                }}
              />
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => fileImportRef.current?.click()}
              >
                <Upload size={14} />
                {dict.extensions.importFile}
              </button>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={() => {
                  setScriptId(null);
                  setScriptCode(`// ==UserScript==\n// @name         My Script\n// @version      1.0.0\n// @match        *://*/*\n// @run-at       document-end\n// ==/UserScript==\n\nconsole.log('AdGod userScript active');\n`);
                  setScriptOpen(true);
                }}
              >
                <Plus size={14} />
                {dict.extensions.newScript}
              </button>
            </div>

            {!usAvailable && (
              <div
                className="card"
                style={{
                  marginBottom: 14,
                  background: "var(--warning-soft)",
                  borderColor: "rgba(245, 166, 35, 0.4)",
                }}
              >
                <div className="row">
                  <AlertTriangle size={18} style={{ color: "var(--warning)" }} />
                  <div style={{ flex: 1 }}>
                    <div style={{ fontWeight: 600 }}>{dict.extensions.unavailableTitle}</div>
                    <div style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                      {dict.extensions.unavailableDesc}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={requestUserScriptsPerm}
                  >
                    {dict.extensions.requestUsPerm}
                  </button>
                  <button type="button" className="btn btn-sm" onClick={reload}>
                    {dict.extensions.recheck}
                  </button>
                </div>
              </div>
            )}

            <div className="stack">
              {settings.userScripts.map((s) => (
                <div key={s.id} className="card-row">
                  <div>
                    <div className="row">
                      <span style={{ fontWeight: 600 }}>{s.name}</span>
                      <span className="badge badge-info mono">v{s.version}</span>
                      <span className="badge badge-ok">{s.runAt}</span>
                    </div>
                    <div style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                      {s.description || s.matches.join(", ")}
                    </div>
                  </div>
                  <div className="row">
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => {
                        setScriptId(s.id);
                        setScriptCode(s.code);
                        setScriptOpen(true);
                      }}
                    >
                      Edit
                    </button>
                    <button
                      type="button"
                      className="icon-btn"
                      onClick={() =>
                        syncScripts({
                          ...settings,
                          userScripts: settings.userScripts.filter((x) => x.id !== s.id),
                        })
                      }
                    >
                      <Trash2 size={14} />
                    </button>
                    <Toggle
                      checked={s.enabled}
                      onChange={(v) =>
                        syncScripts({
                          ...settings,
                          userScripts: settings.userScripts.map((x) =>
                            x.id === s.id ? { ...x, enabled: v } : x
                          ),
                        })
                      }
                      label={s.name}
                    />
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === "stats" && (() => {
          const isIntegrated =
            settings.desktop.mode === "auto" && Boolean(desktopState?.connected);
          const dOv = desktopStats?.overview;
          const dAds = dOv?.adsBlocked ?? 0;
          const dTrackers = dOv?.trackersBlocked ?? 0;
          const dDnsThreats = (dOv?.dnsBlocked ?? 0) + (dOv?.threatsBlocked ?? 0);
          const dTotalBlocked = dAds + dTrackers + dDnsThreats;
          const dTotalReq = dOv?.totalRequests ?? 0;
          const dRate =
            dTotalReq > 0 ? Math.min(100, Math.round((dTotalBlocked / dTotalReq) * 100)) : 0;

          return (
            <div>
              <div className="row" style={{ marginBottom: 14, flexWrap: "wrap", gap: 8 }}>
                <h1 style={{ margin: 0, fontSize: 22 }}>{dict.stats.title}</h1>
                <div className="segmented">
                  <button
                    type="button"
                    className={statsSource === "desktop" ? "active" : ""}
                    onClick={() => setStatsSource("desktop")}
                  >
                    {dict.stats.sourceDesktop}
                  </button>
                  <button
                    type="button"
                    className={statsSource === "local" ? "active" : ""}
                    onClick={() => setStatsSource("local")}
                  >
                    {dict.stats.sourceLocal}
                  </button>
                </div>
                {statsSource === "desktop" && (
                  <div className="segmented">
                    {(["24h", "7d", "30d", "all"] as const).map((r) => (
                      <button
                        key={r}
                        type="button"
                        className={statsRange === r ? "active" : ""}
                        onClick={() => setStatsRange(r)}
                      >
                        {dict.stats.ranges[r]}
                      </button>
                    ))}
                  </div>
                )}
                <div className="spacer" />
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={desktopStatsLoading}
                  onClick={() => {
                    if (statsSource === "desktop") {
                      void loadDesktopStats(statsRange);
                    } else {
                      void reload();
                    }
                  }}
                >
                  <RefreshCw size={14} />
                  {dict.stats.refresh}
                </button>
                <button
                  type="button"
                  className="btn btn-danger btn-sm"
                  onClick={() => setClearOpen(true)}
                >
                  <Trash2 size={14} />
                  {dict.stats.clear}
                </button>
              </div>

              {statsSource === "desktop" ? (
                desktopStatsErr ? (
                  <div className="card" style={{ color: "var(--text-muted)" }}>
                    {dict.stats.desktopOfflineHint}
                  </div>
                ) : (
                  <>
                    <div
                      style={{
                        display: "grid",
                        gridTemplateColumns: "repeat(4, 1fr)",
                        gap: 10,
                        marginBottom: 10,
                      }}
                    >
                      <div className="card">
                        <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                          {dict.stats.ads}
                        </div>
                        <div
                          className="mono"
                          style={{ fontSize: 22, fontWeight: 700, color: "var(--danger)" }}
                        >
                          {formatNumber(dAds)}
                        </div>
                      </div>
                      <div className="card">
                        <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                          {dict.stats.trackers}
                        </div>
                        <div
                          className="mono"
                          style={{ fontSize: 22, fontWeight: 700, color: "var(--warning)" }}
                        >
                          {formatNumber(dTrackers)}
                        </div>
                      </div>
                      <div className="card">
                        <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                          {dict.stats.dnsThreats}
                        </div>
                        <div
                          className="mono"
                          style={{ fontSize: 22, fontWeight: 700, color: "var(--accent)" }}
                        >
                          {formatNumber(dDnsThreats)}
                        </div>
                      </div>
                      <div className="card">
                        <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                          {dict.stats.totalRequests}
                        </div>
                        <div className="mono" style={{ fontSize: 22, fontWeight: 700 }}>
                          {formatNumber(dTotalReq)}
                        </div>
                      </div>
                    </div>

                    <div
                      style={{
                        fontSize: 12,
                        color: "var(--text-muted)",
                        marginBottom: 14,
                      }}
                    >
                      {dict.stats.totalBlockedShort}: {formatNumber(dTotalBlocked)} ({dRate}%) ·{" "}
                      {dict.dataSaved}: {formatBytes(dOv?.bytesSaved ?? 0)}
                    </div>

                    {!desktopStats || dTotalReq === 0 ? (
                      <div className="card" style={{ color: "var(--text-muted)" }}>
                        {desktopStatsLoading ? "Loading..." : dict.stats.noData}
                      </div>
                    ) : (
                      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 12 }}>
                        <div className="table-wrap">
                          <table className="tbl">
                            <thead>
                              <tr>
                                <th>{dict.stats.companies}</th>
                                <th>{dict.stats.requestsCol}</th>
                                <th>{dict.stats.blockedCol}</th>
                                <th>{dict.stats.savedCol}</th>
                              </tr>
                            </thead>
                            <tbody>
                              {desktopStats.companies.map((c) => (
                                <tr key={c.company}>
                                  <td style={{ fontWeight: 600 }}>{c.company}</td>
                                  <td className="mono">{formatNumber(c.totalRequests)}</td>
                                  <td className="mono" style={{ color: "var(--danger)" }}>
                                    {formatNumber(c.blockedRequests)}
                                  </td>
                                  <td className="mono">{formatBytes(c.bytesSaved)}</td>
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </div>

                        <div className="table-wrap">
                          <table className="tbl">
                            <thead>
                              <tr>
                                <th>{dict.stats.domains}</th>
                                <th>{dict.stats.requestsCol}</th>
                                <th>{dict.stats.blockedCol}</th>
                              </tr>
                            </thead>
                            <tbody>
                              {desktopStats.domains.slice(0, 30).map((d) => (
                                <tr key={d.domain}>
                                  <td className="mono truncate" title={d.domain}>
                                    {d.domain}
                                  </td>
                                  <td className="mono">{formatNumber(d.totalRequests)}</td>
                                  <td className="mono" style={{ color: "var(--danger)" }}>
                                    {formatNumber(d.blockedRequests)}
                                  </td>
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </div>
                      </div>
                    )}
                  </>
                )
              ) : (
                <>
                  <div
                    style={{
                      display: "grid",
                      gridTemplateColumns: "repeat(4, 1fr)",
                      gap: 10,
                      marginBottom: 16,
                    }}
                  >
                    <div className="card">
                      <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                        {dict.stats.ads}
                      </div>
                      <div
                        className="mono"
                        style={{ fontSize: 22, fontWeight: 700, color: "var(--accent)" }}
                      >
                        {formatNumber(stats.adsBlocked)}
                      </div>
                    </div>
                    <div className="card">
                      <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                        {dict.stats.trackers}
                      </div>
                      <div
                        className="mono"
                        style={{ fontSize: 22, fontWeight: 700, color: "var(--info)" }}
                      >
                        {formatNumber(stats.trackersBlocked)}
                      </div>
                    </div>
                    <div className="card">
                      <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                        {dict.stats.threats}
                      </div>
                      <div
                        className="mono"
                        style={{ fontSize: 22, fontWeight: 700, color: "var(--danger)" }}
                      >
                        {formatNumber(stats.threatsBlocked)}
                      </div>
                    </div>
                    <div className="card">
                      <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                        {dict.dataSaved}
                      </div>
                      <div className="mono" style={{ fontSize: 22, fontWeight: 700 }}>
                        {formatBytes(stats.bytesSaved)}
                      </div>
                    </div>
                  </div>

                  {stats.totalBlocked === 0 ? (
                    <div className="card" style={{ color: "var(--text-muted)" }}>
                      {isIntegrated ? dict.stats.noDataIntegrated : dict.stats.noData}
                    </div>
                  ) : (
                    <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 12 }}>
                      <div className="table-wrap">
                        <table className="tbl">
                          <thead>
                            <tr>
                              <th>{dict.stats.companies}</th>
                              <th>{dict.stats.blockedCol}</th>
                              <th>{dict.stats.savedCol}</th>
                            </tr>
                          </thead>
                          <tbody>
                            {companies.map((c) => (
                              <tr key={c.company}>
                                <td style={{ fontWeight: 600 }}>{c.company}</td>
                                <td className="mono">{c.blocked}</td>
                                <td className="mono">{formatBytes(c.bytesSaved)}</td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>

                      <div className="table-wrap">
                        <table className="tbl">
                          <thead>
                            <tr>
                              <th>{dict.stats.domains}</th>
                              <th>{dict.stats.blockedCol}</th>
                            </tr>
                          </thead>
                          <tbody>
                            {domains.map((d) => (
                              <tr key={d.domain}>
                                <td className="mono truncate">{d.domain}</td>
                                <td className="mono">{d.blocked}</td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    </div>
                  )}
                </>
              )}
            </div>
          );
        })()}
      </main>

      <dialog ref={wizardRef} onClose={() => setWizardOpen(false)}>
        <div className="dialog-head">
          <h2 style={{ margin: 0, fontSize: 15 }}>{dict.userRules.wizard}</h2>
          <button type="button" className="icon-btn" onClick={() => setWizardOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body stack">
          <div className="row">
            <select
              className="select"
              value={wAction}
              onChange={(e) => setWAction(e.target.value as "block" | "allow")}
            >
              <option value="block">Block</option>
              <option value="allow">Allow (@@)</option>
            </select>
            <select className="select" value={wType} onChange={(e) => setWType(e.target.value)}>
              <option value="all">All Types</option>
              <option value="script">Script</option>
              <option value="image">Image</option>
              <option value="xmlhttprequest">XHR</option>
              <option value="subdocument">Iframe</option>
            </select>
          </div>
          <input
            type="text"
            className="input mono"
            placeholder="ads.example.com"
            value={wDomain}
            onChange={(e) => setWDomain(e.target.value)}
          />
          <label className="row" style={{ fontSize: 12.5 }}>
            <input
              type="checkbox"
              checked={wThirdParty}
              onChange={(e) => setWThirdParty(e.target.checked)}
            />
            Third-party only ($third-party)
          </label>
          <div className="card mono" style={{ padding: "8px 10px" }}>
            {wizardPreview || "||example.com^"}
          </div>
        </div>
        <div className="dialog-foot">
          <button type="button" className="btn" onClick={() => setWizardOpen(false)}>
            Cancel
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!wizardPreview}
            onClick={async () => {
              await commit({
                ...settings,
                userRules: [
                  { id: `wiz-${Date.now()}`, rule: wizardPreview, enabled: true },
                  ...settings.userRules,
                ],
              });
              setWDomain("");
              setWizardOpen(false);
            }}
          >
            {dict.userRules.add}
          </button>
        </div>
      </dialog>

      <dialog ref={scriptRef} onClose={() => setScriptOpen(false)}>
        <div className="dialog-head">
          <h2 style={{ margin: 0, fontSize: 15 }}>UserScript Editor</h2>
          <button type="button" className="icon-btn" onClick={() => setScriptOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <textarea
            rows={14}
            className="textarea"
            spellCheck={false}
            value={scriptCode}
            onChange={(e) => setScriptCode(e.target.value)}
          />
        </div>
        <div className="dialog-foot">
          <button type="button" className="btn" onClick={() => setScriptOpen(false)}>
            Cancel
          </button>
          <button
            type="button"
            className="btn btn-primary"
            onClick={async () => {
              const id = scriptId ?? `us-${Date.now()}`;
              const parsed = parseUserScriptMeta(scriptCode, id);
              const nextScripts = scriptId
                ? settings.userScripts.map((x) => (x.id === scriptId ? { ...parsed, enabled: x.enabled } : x))
                : [...settings.userScripts, parsed];
              await syncScripts({ ...settings, userScripts: nextScripts });
              setScriptOpen(false);
            }}
          >
            {dict.userRules.save}
          </button>
        </div>
      </dialog>

      <dialog ref={clearRef} onClose={() => setClearOpen(false)}>
        <div className="dialog-head">
          <h2 style={{ margin: 0, fontSize: 15 }}>{dict.stats.clear}?</h2>
          <button type="button" className="icon-btn" onClick={() => setClearOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <p style={{ margin: 0, color: "var(--text-secondary)" }}>
            {statsSource === "desktop"
              ? dict.stats.clearDesktopConfirm
              : dict.stats.clearLocalConfirm}
          </p>
        </div>
        <div className="dialog-foot">
          <button type="button" className="btn" onClick={() => setClearOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-danger"
            onClick={async () => {
              if (statsSource === "desktop") {
                await chrome.runtime.sendMessage({ type: "CLEAR_DESKTOP_STATS" });
                await loadDesktopStats(statsRange);
              } else {
                await chrome.runtime.sendMessage({ type: "CLEAR_STATS" });
                await reload();
              }
              setClearOpen(false);
            }}
          >
            {dict.stats.clear}
          </button>
        </div>
      </dialog>
    </div>
  );
}
