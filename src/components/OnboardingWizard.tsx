import { useEffect, useRef, useState } from "react";
import {
  ShieldCheck,
  ShieldBan,
  EyeOff,
  GlobeLock,
  ShieldAlert,
  Lock,
  Waypoints,
  Cpu,
  Puzzle,
  CheckCircle2,
  AlertTriangle,
  RefreshCw,
  Download,
  FolderOpen,
  FileSearch,
  ChevronLeft,
  ChevronRight,
  Check,
  Loader2,
  Sparkles,
} from "lucide-react";
import { enable as enableAutostart, disable as disableAutostart } from "@tauri-apps/plugin-autostart";
import { getDict } from "../i18n";
import type {
  AppSettings,
  DashboardSnapshot,
  NetworkSettings,
  OutboundProxySettings,
  ThemeMode,
} from "../types/ipc";
import { FluentToggle } from "./FluentToggle";

type PresetId = "standard" | "strict" | "lite";

interface OnboardingWizardProps {
  snapshot: DashboardSnapshot;
  osDark: boolean;
  protectionTransition: "enabling" | "disabling" | null;
  onThemeChange: (mode: ThemeMode) => void;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onUpdateNetwork: (next: NetworkSettings) => Promise<void>;
  onUpdateOutbound: (next: OutboundProxySettings) => Promise<void>;
  onToggleProtection: (enabled: boolean) => Promise<void>;
  onInstallCa: () => Promise<void>;
  onSetFirefoxRoots: (enabled: boolean) => Promise<void>;
  onDetectProxy: (silent?: boolean) => Promise<string | null>;
  onDownloadWinDivert: () => Promise<void>;
  onRelaunchAdmin: () => Promise<void>;
  onConfigureAutostart?: (enabled: boolean, elevated: boolean) => Promise<void>;
  onUpdateAllFilters: () => Promise<void>;
  onOpenLocalPath: (path: string, selectFile?: boolean) => Promise<void>;
  onClose: () => void;
}

const TOTAL_STEPS = 5;

function detectPreset(s: AppSettings): PresetId | null {
  const annoy = s.adBlocker.subscriptions.find((sub) => sub.id === "adguard-annoyances")?.enabled ?? false;
  const social = s.adBlocker.subscriptions.find((sub) => sub.id === "adguard-social")?.enabled ?? false;
  if (s.adBlocker.enabled && s.stealth.enabled && s.dns.enabled && s.browsingSecurity.enabled) {
    return annoy || social ? "strict" : "standard";
  }
  if (s.adBlocker.enabled && !s.stealth.enabled && !s.dns.enabled && s.browsingSecurity.enabled) {
    return "lite";
  }
  return null;
}

function applyPreset(prev: AppSettings, preset: PresetId): AppSettings {
  const subs = prev.adBlocker.subscriptions.map((sub) => {
    if (sub.id === "builtin-starter" || sub.id === "adguard-base" || sub.id === "adguard-chinese") {
      return { ...sub, enabled: true };
    }
    if (sub.id === "adguard-tracking") {
      return { ...sub, enabled: preset !== "lite" };
    }
    if (sub.id === "adguard-annoyances" || sub.id === "adguard-social") {
      return { ...sub, enabled: preset === "strict" };
    }
    return sub;
  });

  return {
    ...prev,
    adBlocker: {
      ...prev.adBlocker,
      enabled: true,
      subscriptions: subs,
    },
    stealth: {
      ...prev.stealth,
      enabled: preset !== "lite",
    },
    dns: {
      ...prev.dns,
      enabled: preset !== "lite",
    },
    browsingSecurity: {
      ...prev.browsingSecurity,
      enabled: true,
    },
  };
}

export function OnboardingWizard({
  snapshot,
  osDark,
  protectionTransition,
  onThemeChange,
  onSaveSettings,
  onUpdateNetwork,
  onUpdateOutbound,
  onToggleProtection,
  onInstallCa,
  onSetFirefoxRoots,
  onDetectProxy,
  onDownloadWinDivert,
  onRelaunchAdmin,
  onConfigureAutostart,
  onUpdateAllFilters,
  onOpenLocalPath,
  onClose,
}: OnboardingWizardProps) {
  const [step, setStep] = useState(0);
  const [draft, setDraft] = useState<AppSettings>(() => structuredClone(snapshot.settings));
  const [installingCa, setInstallingCa] = useState(false);
  const [detecting, setDetecting] = useState(false);
  const [downloadingWd, setDownloadingWd] = useState(false);
  const [showManualProxy, setShowManualProxy] = useState(
    Boolean(snapshot.settings.outboundProxy.manualProxy?.trim())
  );
  const [updateFiltersOnFinish, setUpdateFiltersOnFinish] = useState(true);
  const [finishing, setFinishing] = useState(false);
  const autoDetectedOnceRef = useRef(false);

  const dict = getDict(draft.general.language);
  const ob = dict.onboarding;
  const isMac = snapshot.platform === "macos";
  const { certStatus, windivertStatus, extensionIntegration, chainedUpstream } = snapshot;

  // Auto-detect local upstream proxy once when entering Step 4 (index 3)
  useEffect(() => {
    if (step !== 3 || autoDetectedOnceRef.current) return;
    autoDetectedOnceRef.current = true;
    let active = true;
    setDetecting(true);
    onDetectProxy(true)
      .then((found) => {
        if (!active) return;
        setDraft((prev) => ({
          ...prev,
          outboundProxy: {
            ...prev.outboundProxy,
            autoDetectedProxy: found,
          },
        }));
      })
      .catch(() => {})
      .finally(() => {
        if (active) setDetecting(false);
      });
    return () => {
      active = false;
    };
  }, [step, onDetectProxy]);

  const stepLabels = [
    ob.steps.welcome,
    ob.steps.https,
    ob.steps.protection,
    ob.steps.network,
    ob.steps.extension,
  ];

  const activePreset = detectPreset(draft);
  const activeModuleCount = [
    draft.adBlocker.enabled,
    draft.stealth.enabled,
    draft.dns.enabled,
    draft.browsingSecurity.enabled,
  ].filter(Boolean).length;

  const effectiveUpstream =
    draft.outboundProxy.manualProxy.trim() ||
    draft.outboundProxy.autoDetectedProxy ||
    chainedUpstream ||
    null;

  const handleAutostartToggle = async (next: boolean) => {
    setDraft((prev) => ({
      ...prev,
      general: { ...prev.general, autostart: next },
    }));
  };

  const handleInstallCa = async () => {
    setInstallingCa(true);
    try {
      await onInstallCa();
    } finally {
      setInstallingCa(false);
    }
  };

  const handleRedetect = async () => {
    setDetecting(true);
    try {
      const found = await onDetectProxy();
      setDraft((prev) => ({
        ...prev,
        outboundProxy: {
          ...prev.outboundProxy,
          autoDetectedProxy: found,
        },
      }));
    } finally {
      setDetecting(false);
    }
  };

  const handleDownloadWd = async () => {
    setDownloadingWd(true);
    try {
      await onDownloadWinDivert();
    } finally {
      setDownloadingWd(false);
    }
  };

  const handleRelaunchAdminClick = async () => {
    // Save draft with onboardingCompleted=false so the wizard resumes on WinDivert step after UAC restart
    await onSaveSettings({
      ...draft,
      general: { ...draft.general, onboardingCompleted: false },
    });
    await onRelaunchAdmin();
  };

  const handleSkip = async () => {
    if (finishing) return;
    setFinishing(true);
    try {
      await onSaveSettings({
        ...snapshot.settings,
        general: { ...snapshot.settings.general, onboardingCompleted: true },
      });
      onClose();
    } finally {
      setFinishing(false);
    }
  };

  const handleFinish = async (enableProtection: boolean) => {
    if (finishing) return;
    setFinishing(true);
    try {
      if (draft.general.autostart !== snapshot.settings.general.autostart) {
        try {
          if (onConfigureAutostart) {
            await onConfigureAutostart(
              draft.general.autostart,
              !isMac && draft.network.captureMode === "winDivert"
            );
          } else if (draft.general.autostart) {
            await enableAutostart();
          } else {
            await disableAutostart();
          }
        } catch {
          // ignore autostart error in dev mode or if user cancels UAC
        }
      }

      const manualTrimmed = draft.outboundProxy.manualProxy.trim();
      const nextSettings: AppSettings = {
        ...draft,
        outboundProxy: {
          ...draft.outboundProxy,
          manualProxy: manualTrimmed,
        },
        general: {
          ...draft.general,
          onboardingCompleted: true,
        },
      };

      await onSaveSettings(nextSettings);

      if (manualTrimmed !== (snapshot.settings.outboundProxy.manualProxy ?? "").trim()) {
        await onUpdateOutbound(nextSettings.outboundProxy);
      }

      if (
        snapshot.settings.protectionEnabled &&
        !enableProtection &&
        draft.network.captureMode !== snapshot.settings.network.captureMode
      ) {
        await onUpdateNetwork(nextSettings.network);
      }

      if (enableProtection) {
        await onToggleProtection(true);
      }

      if (updateFiltersOnFinish) {
        void onUpdateAllFilters();
      }

      onClose();
    } finally {
      setFinishing(false);
    }
  };

  const winDivertNeedsAdmin =
    draft.network.captureMode === "winDivert" && !windivertStatus.isElevated;

  return (
    <div className="ob-shell">
      <div className="ob-topbar">
        <div className="ob-brand">
          <svg width="24" height="24" viewBox="0 0 32 32" fill="none">
            <path
              d="M16 2.5L4.5 7.2V15.4C4.5 22.8 9.4 28.1 16 29.5C22.6 28.1 27.5 22.8 27.5 15.4V7.2L16 2.5Z"
              fill="#67B279"
            />
            <path
              d="M11 16.2L14.5 19.6L21.5 12.6"
              stroke="#FFFFFF"
              strokeWidth="2.8"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
          <span>AdGod</span>
        </div>

        <nav className="ob-steps" aria-label={ob.stepOf.replace("{cur}", String(step + 1)).replace("{total}", String(TOTAL_STEPS))}>
          {stepLabels.map((label, idx) => {
            const isActive = idx === step;
            const isDone = idx < step;
            return (
              <button
                key={label}
                type="button"
                className={`ob-step-item${isActive ? " active" : ""}${isDone ? " done clickable" : ""}`}
                disabled={!isDone}
                onClick={() => {
                  if (isDone) setStep(idx);
                }}
              >
                <span className="ob-step-dot">
                  {isDone ? <Check size={11} strokeWidth={3} /> : idx + 1}
                </span>
                <span>{label}</span>
              </button>
            );
          })}
        </nav>

        <button
          type="button"
          className="btn btn-sm"
          disabled={finishing}
          onClick={handleSkip}
        >
          {ob.skip}
        </button>
      </div>

      <div className="ob-body">
        {step === 0 && (
          <div className="ob-panel">
            <div className="ob-head">
              <div className="ob-hero-icon" style={{ background: "transparent" }}>
                <svg width="56" height="56" viewBox="0 0 32 32" fill="none">
                  <path
                    d="M16 2.5L4.5 7.2V15.4C4.5 22.8 9.4 28.1 16 29.5C22.6 28.1 27.5 22.8 27.5 15.4V7.2L16 2.5Z"
                    fill="#67B279"
                  />
                  <path
                    d="M11 16.2L14.5 19.6L21.5 12.6"
                    stroke="#FFFFFF"
                    strokeWidth="2.8"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  />
                </svg>
              </div>
              <h1 className="ob-title">{ob.welcomeTitle}</h1>
              <p className="ob-desc">{ob.welcomeDesc}</p>
            </div>

            <div className="stack-sm">
              <div className="card-row">
                <div className="row-title">{ob.languageLabel}</div>
                <div className="segmented">
                  <button
                    type="button"
                    className={draft.general.language === "zh-CN" ? "active" : ""}
                    onClick={() =>
                      setDraft((prev) => ({
                        ...prev,
                        general: { ...prev.general, language: "zh-CN" },
                      }))
                    }
                  >
                    简体中文
                  </button>
                  <button
                    type="button"
                    className={draft.general.language === "en-US" ? "active" : ""}
                    onClick={() =>
                      setDraft((prev) => ({
                        ...prev,
                        general: { ...prev.general, language: "en-US" },
                      }))
                    }
                  >
                    English
                  </button>
                </div>
              </div>

              <div className="card-row">
                <div>
                  <div className="row-title">{ob.themeLabel}</div>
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
                      className={draft.general.theme === mode ? "active" : ""}
                      onClick={() => {
                        onThemeChange(mode);
                        setDraft((prev) => ({
                          ...prev,
                          general: { ...prev.general, theme: mode },
                        }));
                      }}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="card-row">
                <div>
                  <div className="row-title">{ob.autostartLabel}</div>
                  <div className="row-desc">{ob.autostartDesc}</div>
                </div>
                <FluentToggle
                  checked={draft.general.autostart}
                  onChange={handleAutostartToggle}
                  ariaLabel={ob.autostartLabel}
                />
              </div>
            </div>
          </div>
        )}

        {step === 1 && (
          <div className="ob-panel">
            <div className="ob-head">
              <div className="ob-hero-icon">
                <Lock size={28} />
              </div>
              <h1 className="ob-title">{ob.httpsTitle}</h1>
              <p className="ob-desc">{ob.httpsDesc}</p>
            </div>

            <div className="card">
              <div className="inline-row" style={{ gap: 12 }}>
                <span
                  className="metric-icon-box"
                  style={{
                    width: 40,
                    height: 40,
                    borderRadius: 10,
                    background: certStatus.installed ? "var(--accent-soft)" : "var(--warning-soft)",
                    color: certStatus.installed ? "var(--accent)" : "var(--warning)",
                  }}
                >
                  {certStatus.installed ? <CheckCircle2 size={20} /> : <AlertTriangle size={20} />}
                </span>
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className="row-title">
                    {certStatus.installed ? ob.httpsInstalledBadge : ob.httpsMissingBadge}
                  </div>
                  <div className="row-desc mono" style={{ fontSize: 11.5, marginTop: 3 }}>
                    {certStatus.commonName} · {certStatus.fingerprint.slice(0, 23)}…
                  </div>
                </div>
                {!certStatus.installed ? (
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={installingCa}
                    onClick={handleInstallCa}
                  >
                    {installingCa ? <Loader2 size={15} className="spin" /> : <ShieldCheck size={15} />}
                    {ob.httpsInstallCta}
                  </button>
                ) : (
                  <span className="badge badge-allowed">{ob.summaryCaOk}</span>
                )}
              </div>

              <div
                style={{
                  marginTop: 12,
                  padding: "10px 12px",
                  borderRadius: "var(--radius-md)",
                  background: "var(--bg-card-subtle)",
                  border: "1px solid var(--border)",
                  fontSize: 12.5,
                  lineHeight: 1.5,
                  color: "var(--text-secondary)",
                }}
              >
                {ob.httpsSafeNote}
              </div>
            </div>

            {!isMac && (
              <div className="card-row">
                <div>
                  <div className="row-title">{ob.httpsFirefoxTitle}</div>
                  <div className="row-desc">{ob.httpsFirefoxDesc}</div>
                </div>
                <FluentToggle
                  checked={certStatus.firefoxRootsEnabled}
                  onChange={(v) => {
                    void onSetFirefoxRoots(v);
                  }}
                  ariaLabel={ob.httpsFirefoxTitle}
                />
              </div>
            )}

            <div style={{ textAlign: "center", fontSize: 12, color: "var(--text-muted)" }}>
              {ob.httpsSkipHint}
            </div>
          </div>
        )}

        {step === 2 && (
          <div className="ob-panel">
            <div className="ob-head">
              <div className="ob-hero-icon">
                <Sparkles size={28} />
              </div>
              <h1 className="ob-title">{ob.protectionTitle}</h1>
              <p className="ob-desc">{ob.protectionDesc}</p>
            </div>

            <div className="ob-preset-grid">
              {(
                [
                  ["standard", ob.presets.standardTitle, ob.presets.standardDesc],
                  ["strict", ob.presets.strictTitle, ob.presets.strictDesc],
                  ["lite", ob.presets.liteTitle, ob.presets.liteDesc],
                ] as Array<[PresetId, string, string]>
              ).map(([id, title, desc]) => (
                <button
                  key={id}
                  type="button"
                  className={`ob-preset-card${activePreset === id ? " selected" : ""}`}
                  onClick={() => setDraft((prev) => applyPreset(prev, id))}
                >
                  <div className="inline-row" style={{ width: "100%", justifyContent: "space-between" }}>
                    <span className="row-title" style={{ fontSize: 13.5 }}>{title}</span>
                    {activePreset === id && (
                      <CheckCircle2 size={15} style={{ color: "var(--accent)" }} />
                    )}
                  </div>
                  <div className="row-desc" style={{ lineHeight: 1.45 }}>{desc}</div>
                </button>
              ))}
            </div>

            <div className="stack-sm">
              <div className="card-row">
                <div className="inline-row" style={{ gap: 12 }}>
                  <ShieldBan size={18} style={{ color: "var(--accent)" }} />
                  <div>
                    <div className="row-title">{dict.home.modAdBlock}</div>
                    <div className="row-desc">{ob.modAdBlockDesc}</div>
                  </div>
                </div>
                <FluentToggle
                  checked={draft.adBlocker.enabled}
                  onChange={(v) =>
                    setDraft((prev) => ({ ...prev, adBlocker: { ...prev.adBlocker, enabled: v } }))
                  }
                  ariaLabel={dict.home.modAdBlock}
                />
              </div>

              <div className="card-row">
                <div className="inline-row" style={{ gap: 12 }}>
                  <EyeOff size={18} style={{ color: "var(--accent)" }} />
                  <div>
                    <div className="row-title">{dict.home.modStealth}</div>
                    <div className="row-desc">{ob.modStealthDesc}</div>
                  </div>
                </div>
                <FluentToggle
                  checked={draft.stealth.enabled}
                  onChange={(v) =>
                    setDraft((prev) => ({ ...prev, stealth: { ...prev.stealth, enabled: v } }))
                  }
                  ariaLabel={dict.home.modStealth}
                />
              </div>

              <div className="card-row" style={{ flexWrap: "wrap" }}>
                <div className="inline-row" style={{ gap: 12, flex: 1, minWidth: 220 }}>
                  <GlobeLock size={18} style={{ color: "var(--accent)" }} />
                  <div>
                    <div className="row-title">{dict.home.modDns}</div>
                    <div className="row-desc">{ob.modDnsDesc}</div>
                  </div>
                </div>
                <div className="inline-row" style={{ gap: 10 }}>
                  <select
                    className="select"
                    style={{ width: 178 }}
                    disabled={!draft.dns.enabled}
                    aria-label={ob.dnsServerLabel}
                    value={draft.dns.selectedServerId}
                    onChange={(e) =>
                      setDraft((prev) => ({
                        ...prev,
                        dns: { ...prev.dns, selectedServerId: e.target.value },
                      }))
                    }
                  >
                    {draft.dns.servers.map((srv) => (
                      <option key={srv.id} value={srv.id}>
                        {srv.name}
                      </option>
                    ))}
                  </select>
                  <FluentToggle
                    checked={draft.dns.enabled}
                    onChange={(v) =>
                      setDraft((prev) => ({ ...prev, dns: { ...prev.dns, enabled: v } }))
                    }
                    ariaLabel={dict.home.modDns}
                  />
                </div>
              </div>

              <div className="card-row">
                <div className="inline-row" style={{ gap: 12 }}>
                  <ShieldAlert size={18} style={{ color: "var(--accent)" }} />
                  <div>
                    <div className="row-title">{dict.home.modSecurity}</div>
                    <div className="row-desc">{ob.modSecurityDesc}</div>
                  </div>
                </div>
                <FluentToggle
                  checked={draft.browsingSecurity.enabled}
                  onChange={(v) =>
                    setDraft((prev) => ({
                      ...prev,
                      browsingSecurity: { ...prev.browsingSecurity, enabled: v },
                    }))
                  }
                  ariaLabel={dict.home.modSecurity}
                />
              </div>
            </div>

            <label className="ob-check-row" style={{ justifyContent: "center" }}>
              <input
                type="checkbox"
                checked={updateFiltersOnFinish}
                onChange={(e) => setUpdateFiltersOnFinish(e.target.checked)}
              />
              <span>{ob.updateFiltersOnFinish}</span>
            </label>
          </div>
        )}

        {step === 3 && (
          <div className="ob-panel">
            <div className="ob-head">
              <div className="ob-hero-icon">
                <Waypoints size={28} />
              </div>
              <h1 className="ob-title">{ob.networkTitle}</h1>
              <p className="ob-desc">{ob.networkDesc}</p>
            </div>

            <div className="card">
              <div className="inline-row" style={{ gap: 12 }}>
                <span
                  className="metric-icon-box"
                  style={{
                    width: 38,
                    height: 38,
                    borderRadius: 10,
                    background: effectiveUpstream ? "var(--accent-soft)" : "var(--bg-card-hover)",
                    color: effectiveUpstream ? "var(--accent)" : "var(--text-muted)",
                  }}
                >
                  {detecting ? <Loader2 size={18} className="spin" /> : <Waypoints size={18} />}
                </span>
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className="row-title">
                    {detecting
                      ? ob.detectingProxy
                      : effectiveUpstream
                        ? ob.proxyDetected.replace("{addr}", effectiveUpstream)
                        : ob.proxyDirect}
                  </div>
                </div>
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={detecting}
                  onClick={handleRedetect}
                >
                  <RefreshCw size={13} className={detecting ? "spin" : undefined} />
                  {ob.redetect}
                </button>
              </div>

              <div style={{ marginTop: 10 }}>
                <button
                  type="button"
                  className="subpage-back"
                  style={{ marginBottom: showManualProxy ? 8 : 0, padding: 0, fontSize: 12 }}
                  onClick={() => setShowManualProxy((v) => !v)}
                >
                  <span>{ob.manualProxyToggle}</span>
                </button>
                {showManualProxy && (
                  <input
                    type="text"
                    className="input mono"
                    style={{ width: "100%" }}
                    placeholder={ob.manualProxyPlaceholder}
                    value={draft.outboundProxy.manualProxy}
                    onChange={(e) =>
                      setDraft((prev) => ({
                        ...prev,
                        outboundProxy: { ...prev.outboundProxy, manualProxy: e.target.value },
                      }))
                    }
                  />
                )}
              </div>
            </div>

            <div className="ob-mode-grid">
              <button
                type="button"
                className={`ob-mode-card${isMac || draft.network.captureMode !== "winDivert" ? " selected" : ""}`}
                onClick={() =>
                  setDraft((prev) => ({
                    ...prev,
                    network: { ...prev.network, captureMode: "systemProxy" },
                  }))
                }
              >
                <div className="inline-row" style={{ width: "100%", justifyContent: "space-between" }}>
                  <Waypoints size={20} style={{ color: "var(--accent)" }} />
                  {(isMac || draft.network.captureMode !== "winDivert") && (
                    <CheckCircle2 size={16} style={{ color: "var(--accent)" }} />
                  )}
                </div>
                <div className="row-title">{ob.captureSystemTitle}</div>
                <div className="row-desc" style={{ lineHeight: 1.45 }}>{ob.captureSystemDesc}</div>
              </button>

              {!isMac && (
                <button
                  type="button"
                  className={`ob-mode-card${draft.network.captureMode === "winDivert" ? " selected" : ""}`}
                  onClick={() =>
                    setDraft((prev) => ({
                      ...prev,
                      network: { ...prev.network, captureMode: "winDivert" },
                    }))
                  }
                >
                  <div className="inline-row" style={{ width: "100%", justifyContent: "space-between" }}>
                    <Cpu size={20} style={{ color: "var(--accent)" }} />
                    {draft.network.captureMode === "winDivert" && (
                      <CheckCircle2 size={16} style={{ color: "var(--accent)" }} />
                    )}
                  </div>
                  <div className="row-title">{ob.captureWinDivertTitle}</div>
                  <div className="row-desc" style={{ lineHeight: 1.45 }}>{ob.captureWinDivertDesc}</div>
                </button>
              )}
            </div>

            {!isMac && draft.network.captureMode === "winDivert" && (
              <div className="card">
                <div className="inline-row" style={{ gap: 8, flexWrap: "wrap" }}>
                  <span className={`badge ${windivertStatus.isElevated ? "badge-allowed" : "badge-threat"}`}>
                    {windivertStatus.isElevated ? ob.wdAdminOk : ob.wdAdminNeeded}
                  </span>
                  <span className={`badge ${windivertStatus.driverPresent ? "badge-allowed" : "badge-threat"}`}>
                    {windivertStatus.driverPresent ? ob.wdDriverOk : ob.wdDriverMissing}
                  </span>
                  <div className="spacer" />
                  {!windivertStatus.driverPresent && (
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      disabled={downloadingWd}
                      onClick={handleDownloadWd}
                    >
                      <Download size={13} className={downloadingWd ? "spin" : undefined} />
                      {ob.wdDownload}
                    </button>
                  )}
                  {!windivertStatus.isElevated && (
                    <button type="button" className="btn btn-sm" onClick={handleRelaunchAdminClick}>
                      <ShieldCheck size={13} />
                      {ob.wdRelaunch}
                    </button>
                  )}
                </div>
              </div>
            )}
          </div>
        )}

        {step === 4 && (
          <div className="ob-panel">
            <div className="ob-head">
              <div className="ob-hero-icon">
                <Puzzle size={28} />
              </div>
              <h1 className="ob-title">{ob.extTitle}</h1>
              <p className="ob-desc">{ob.extDesc}</p>
            </div>

            <div className="card">
              <div className="inline-row" style={{ marginBottom: 12 }}>
                <span
                  className={`badge ${
                    extensionIntegration.connectedClients.length > 0 ? "badge-allowed" : "badge-bypassed"
                  }`}
                >
                  {extensionIntegration.connectedClients.length > 0
                    ? ob.extConnected.replace("{n}", String(extensionIntegration.connectedClients.length))
                    : ob.extNone}
                </span>
              </div>

              <div className="stack-sm">
                <div className="inline-row" style={{ justifyContent: "space-between", gap: 10 }}>
                  <div style={{ minWidth: 0 }}>
                    <div className="row-title" style={{ fontSize: 13 }}>Chrome / Edge (MV3)</div>
                    <div className="row-desc">{ob.extChromeTip}</div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={!extensionIntegration.chromeExtExists}
                    onClick={() => onOpenLocalPath(extensionIntegration.chromeExtPath, false)}
                  >
                    <FolderOpen size={13} />
                    {ob.extOpenChrome}
                  </button>
                </div>

                <div
                  className="inline-row"
                  style={{
                    justifyContent: "space-between",
                    gap: 10,
                    paddingTop: 10,
                    borderTop: "1px solid var(--border)",
                  }}
                >
                  <div style={{ minWidth: 0 }}>
                    <div className="row-title" style={{ fontSize: 13 }}>Firefox (.xpi)</div>
                    <div className="row-desc">{ob.extFirefoxTip}</div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={!extensionIntegration.firefoxXpiExists}
                    onClick={() => onOpenLocalPath(extensionIntegration.firefoxXpiPath, true)}
                  >
                    <FileSearch size={13} />
                    {ob.extRevealFirefox}
                  </button>
                </div>
              </div>
            </div>

            <div className="ob-summary-bar">
              <div className="ob-summary-item">
                <span className="ob-summary-label">{ob.summaryCa}</span>
                <span
                  className="ob-summary-value"
                  style={{ color: certStatus.installed ? "var(--accent)" : "var(--warning)" }}
                >
                  {certStatus.installed ? ob.summaryCaOk : ob.summaryCaNo}
                </span>
              </div>
              <div className="ob-summary-item">
                <span className="ob-summary-label">{ob.summaryMode}</span>
                <span className="ob-summary-value">
                  {!isMac && draft.network.captureMode === "winDivert"
                    ? "WinDivert"
                    : dict.settings.captureSystemProxy}
                </span>
              </div>
              <div className="ob-summary-item">
                <span className="ob-summary-label">{ob.summaryProxy}</span>
                <span className="ob-summary-value mono">
                  {effectiveUpstream ? effectiveUpstream.replace(/^https?:\/\//, "") : ob.summaryDirect}
                </span>
              </div>
              <div className="ob-summary-item">
                <span className="ob-summary-label">{ob.summaryModules}</span>
                <span className="ob-summary-value">{activeModuleCount} / 4</span>
              </div>
            </div>

            {!isMac && winDivertNeedsAdmin && (
              <div
                style={{
                  padding: "10px 12px",
                  borderRadius: "var(--radius-md)",
                  background: "var(--warning-soft)",
                  color: "var(--warning)",
                  fontSize: 12.5,
                }}
              >
                {ob.wdWarnNotAdmin}
              </div>
            )}
          </div>
        )}
      </div>

      <footer className="ob-footer">
        <button
          type="button"
          className="btn"
          disabled={step === 0 || finishing}
          onClick={() => setStep((s) => Math.max(0, s - 1))}
        >
          <ChevronLeft size={15} />
          {ob.back}
        </button>

        <span className="mono" style={{ fontSize: 12, color: "var(--text-muted)" }}>
          {ob.stepOf.replace("{cur}", String(step + 1)).replace("{total}", String(TOTAL_STEPS))}
        </span>

        {step < TOTAL_STEPS - 1 ? (
          <button
            type="button"
            className="btn btn-primary"
            disabled={finishing}
            onClick={() => setStep((s) => Math.min(TOTAL_STEPS - 1, s + 1))}
          >
            {ob.next}
            <ChevronRight size={15} />
          </button>
        ) : (
          <div className="inline-row" style={{ gap: 8 }}>
            <button
              type="button"
              className="btn"
              disabled={finishing || protectionTransition !== null}
              onClick={() => handleFinish(false)}
            >
              {ob.finishOnly}
            </button>
            <button
              type="button"
              className="btn btn-primary"
              disabled={finishing || protectionTransition !== null}
              onClick={() => handleFinish(true)}
            >
              {(finishing || protectionTransition !== null) && (
                <Loader2 size={15} className="spin" />
              )}
              {finishing || protectionTransition !== null ? ob.finishing : ob.finishAndEnable}
            </button>
          </div>
        )}
      </footer>
    </div>
  );
}
