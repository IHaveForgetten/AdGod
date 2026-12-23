import {
  DEFAULT_TRACKING_PARAMS,
  DEFAULT_USER_SCRIPTS,
  type ExtensionSettings,
  type ExtensionStats,
  type FilteringLogEntry,
  type SessionBypass,
  type TabStat,
} from "./types";

const SETTINGS_KEY = "rg_settings";
const STATS_KEY = "rg_stats";
const LOGS_KEY = "rg_logs";
const TAB_STATS_KEY = "rg_tab_stats";
const BYPASSES_KEY = "rg_bypasses";

export function defaultSettings(): ExtensionSettings {
  return {
    protectionEnabled: true,
    general: {
      theme: "system",
      language: "zh-CN",
      showBadge: true,
    },
    rulesets: {
      ads: true,
      privacy: true,
      annoyances: true,
      stealth: true,
      security: true,
    },
    subscriptions: [],
    userRules: [],
    allowlist: [],
    allowlistInverted: false,
    stealth: {
      stripTrackingParams: true,
      trackingParams: [...DEFAULT_TRACKING_PARAMS],
      sendDntGpc: true,
      stripXClientData: true,
      hideThirdPartyReferer: false,
      spoofUserAgent: false,
      customUserAgent:
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
      blockWebrtc: false,
    },
    userScripts: DEFAULT_USER_SCRIPTS,
  };
}

export function emptyStats(): ExtensionStats {
  return {
    totalBlocked: 0,
    adsBlocked: 0,
    trackersBlocked: 0,
    threatsBlocked: 0,
    bytesSaved: 0,
    hourly: [],
    companies: {},
    domains: {},
  };
}

export async function getSettings(): Promise<ExtensionSettings> {
  const res = await chrome.storage.local.get(SETTINGS_KEY);
  const stored = res[SETTINGS_KEY] as Partial<ExtensionSettings> | undefined;
  const def = defaultSettings();
  if (!stored) return def;
  return {
    ...def,
    ...stored,
    general: { ...def.general, ...(stored.general ?? {}) },
    rulesets: { ...def.rulesets, ...(stored.rulesets ?? {}) },
    stealth: { ...def.stealth, ...(stored.stealth ?? {}) },
    subscriptions: Array.isArray(stored.subscriptions) ? stored.subscriptions : [],
    userRules: Array.isArray(stored.userRules) ? stored.userRules : [],
    allowlist: Array.isArray(stored.allowlist) ? stored.allowlist : [],
    userScripts: Array.isArray(stored.userScripts) ? stored.userScripts : def.userScripts,
  };
}

export async function saveSettings(settings: ExtensionSettings): Promise<void> {
  await chrome.storage.local.set({ [SETTINGS_KEY]: settings });
}

export async function getStats(): Promise<ExtensionStats> {
  const res = await chrome.storage.local.get(STATS_KEY);
  return (res[STATS_KEY] as ExtensionStats | undefined) ?? emptyStats();
}

export async function saveStats(stats: ExtensionStats): Promise<void> {
  await chrome.storage.local.set({ [STATS_KEY]: stats });
}

export async function getLogs(): Promise<FilteringLogEntry[]> {
  const res = await chrome.storage.session.get(LOGS_KEY);
  return (res[LOGS_KEY] as FilteringLogEntry[] | undefined) ?? [];
}

export async function pushLog(entry: FilteringLogEntry): Promise<void> {
  const logs = await getLogs();
  logs.unshift(entry);
  if (logs.length > 1000) logs.length = 1000;
  await chrome.storage.session.set({ [LOGS_KEY]: logs });
}

export async function clearLogs(): Promise<void> {
  await chrome.storage.session.set({ [LOGS_KEY]: [] });
}

export async function getTabStats(): Promise<Record<string, TabStat>> {
  const res = await chrome.storage.session.get(TAB_STATS_KEY);
  return (res[TAB_STATS_KEY] as Record<string, TabStat> | undefined) ?? {};
}

export async function incrementTabStat(tabId: number, bytesSaved: number): Promise<number> {
  if (tabId < 0) return 0;
  const map = await getTabStats();
  const key = String(tabId);
  const prev = map[key] ?? { blocked: 0, bytesSaved: 0 };
  const nextCount = prev.blocked + 1;
  map[key] = { blocked: nextCount, bytesSaved: prev.bytesSaved + bytesSaved };
  await chrome.storage.session.set({ [TAB_STATS_KEY]: map });
  return nextCount;
}

export async function resetTabStat(tabId: number): Promise<void> {
  if (tabId < 0) return;
  const map = await getTabStats();
  const key = String(tabId);
  if (map[key]) {
    delete map[key];
    await chrome.storage.session.set({ [TAB_STATS_KEY]: map });
  }
}

export async function getBypasses(): Promise<SessionBypass[]> {
  const res = await chrome.storage.session.get(BYPASSES_KEY);
  return (res[BYPASSES_KEY] as SessionBypass[] | undefined) ?? [];
}

export async function saveBypasses(bypasses: SessionBypass[]): Promise<void> {
  await chrome.storage.session.set({ [BYPASSES_KEY]: bypasses });
}

export function isDomainAllowlisted(hostname: string, settings: ExtensionSettings): boolean {
  const clean = hostname.trim().replace(/\.$/, "").toLowerCase();
  if (!clean) return false;
  if (settings.allowlist.length === 0 && !settings.allowlistInverted) return false;
  const matched = settings.allowlist.some((d) => {
    const entry = d.trim().replace(/^\*\./, "").toLowerCase();
    return entry && (clean === entry || clean.endsWith(`.${entry}`));
  });
  return settings.allowlistInverted ? !matched : matched;
}
