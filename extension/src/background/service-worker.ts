import { compileFilterText, parseCosmeticRule } from "../shared/adblockParser";
import { lookupCompany } from "../shared/companyDb";
import {
  clearLogs,
  defaultSettings,
  emptyDesktopState,
  emptyStats,
  getDesktopState,
  getLogs,
  getSettings,
  getStats,
  getTabStats,
  incrementTabStat,
  isDomainAllowlisted,
  pushLog,
  resetTabStat,
  saveDesktopState,
  saveSettings,
  saveStats,
} from "../shared/storage";
import type { DesktopBridgeState, ExtensionSettings, RuntimeMessage } from "../shared/types";
import {
  openDesktopPage,
  probeDesktopStatus,
  pushDesktopRule,
  setDesktopAllowlist,
  setDesktopProtection,
  syncWithDesktopApi,
  type BridgeStatusApiResponse,
} from "./desktopBridge";
import {
  addSessionBypass,
  cleanupExpiredBypasses,
  syncDynamicRules,
  syncRulesets,
} from "./dnrManager";
import { isUserScriptsAvailable, syncUserScripts } from "./userScriptsManager";

const SUB_TEXT_KEY = "rg_sub_texts";

const HAS_ACTION_COUNT_BADGE =
  typeof chrome.declarativeNetRequest.setExtensionActionOptions === "function";

async function getStoredSubTexts(): Promise<Record<string, string>> {
  const res = await chrome.storage.local.get(SUB_TEXT_KEY);
  return (res[SUB_TEXT_KEY] as Record<string, string> | undefined) ?? {};
}

async function saveStoredSubTexts(map: Record<string, string>): Promise<void> {
  await chrome.storage.local.set({ [SUB_TEXT_KEY]: map });
}

function makeIconPaths(active: boolean): Record<string, string> {
  return active
    ? {
        "16": "icons/icon-16.png",
        "32": "icons/icon-32.png",
        "48": "icons/icon-48.png",
        "128": "icons/icon-128.png",
      }
    : {
        "16": "icons/icon-paused-16.png",
        "32": "icons/icon-paused-32.png",
        "48": "icons/icon-paused-48.png",
        "128": "icons/icon-paused-128.png",
      };
}

async function syncTabBadge(tabId: number, count: number, showBadge: boolean): Promise<void> {
  if (HAS_ACTION_COUNT_BADGE || tabId < 0) return;
  try {
    const text = showBadge && count > 0 ? (count > 999 ? "999+" : String(count)) : "";
    await chrome.action.setBadgeText({ tabId, text });
    if (text) {
      await chrome.action.setBadgeBackgroundColor({ tabId, color: "#4e9f60" });
    }
  } catch {
    // ignore closed/invalid tab errors
  }
}

async function updateTabIcon(tabId?: number, url?: string): Promise<void> {
  try {
    const [settings, desktopState] = await Promise.all([getSettings(), getDesktopState()]);
    const isIntegrated = settings.desktop.mode === "auto" && desktopState.connected;
    let active = isIntegrated ? desktopState.protectionEnabled : settings.protectionEnabled;
    if (active && url && /^https?:\/\//i.test(url)) {
      const host = new URL(url).hostname;
      if (isDomainAllowlisted(host, settings)) active = false;
    }
    const target: chrome.action.TabIconDetails = {
      path: makeIconPaths(active),
      ...(tabId !== undefined && tabId >= 0 ? { tabId } : {}),
    };
    await chrome.action.setIcon(target);
  } catch {
    // ignore invalid tab errors
  }
}

function statusResponseToState(
  resp: BridgeStatusApiResponse,
  lastSyncMs: number | null,
  autoMode: boolean
): DesktopBridgeState {
  const managingNetwork = autoMode && resp.online && resp.protectionEnabled;
  return {
    connected: resp.online,
    managingNetwork,
    lastCheckedMs: Date.now(),
    lastSyncMs,
    version: resp.version,
    bridgePort: resp.bridgePort,
    protectionEnabled: resp.protectionEnabled,
    chainedUpstream: resp.chainedUpstream ?? null,
    totalAdRules: resp.totalAdRules,
    totalDnsRules: resp.totalDnsRules,
    userRulesCount: resp.userRulesCount,
    allowlistCount: resp.allowlistCount,
    siteAllowlisted: resp.siteAllowlisted,
    stats24h: resp.stats24h,
  };
}

function mergeDesktopSyncIntoSettings(
  settings: ExtensionSettings,
  remoteRules: Array<{ id?: string; rule: string; enabled: boolean; comment?: string | null }>,
  remoteAllowlist: string[]
): { changed: boolean; addedExtRules: number; addedExtAllowlist: number } {
  let addedExtRules = 0;
  let addedExtAllowlist = 0;
  for (const r of remoteRules) {
    const clean = (r.rule || "").trim();
    if (!clean) continue;
    if (!settings.userRules.some((cur) => cur.rule.trim() === clean)) {
      settings.userRules.push({
        id: r.id && r.id.trim() ? r.id.trim() : `desk-${Date.now()}-${addedExtRules}`,
        rule: clean,
        enabled: r.enabled !== false,
        comment: r.comment ?? undefined,
      });
      addedExtRules++;
    }
  }
  for (const raw of remoteAllowlist) {
    const dom = raw.trim().replace(/^\*\./, "").replace(/\.$/, "").toLowerCase();
    if (!dom) continue;
    if (!settings.allowlist.some((d) => d.trim().toLowerCase() === dom)) {
      settings.allowlist.push(dom);
      addedExtAllowlist++;
    }
  }
  return {
    changed: addedExtRules > 0 || addedExtAllowlist > 0,
    addedExtRules,
    addedExtAllowlist,
  };
}

async function performBidirectionalSync(settings: ExtensionSettings): Promise<{
  ok: boolean;
  settings: ExtensionSettings;
  desktopState: DesktopBridgeState;
  summary: {
    addedToDesktopRules: number;
    addedToDesktopAllowlist: number;
    addedToExtRules: number;
    addedToExtAllowlist: number;
  };
}> {
  const prevDesktop = await getDesktopState(settings.desktop.bridgePort);
  const res = await syncWithDesktopApi(
    settings.desktop.bridgePort,
    settings.desktop.mode,
    settings.userRules,
    settings.allowlist
  );
  if (!res || !res.ok) {
    return {
      ok: false,
      settings,
      desktopState: prevDesktop,
      summary: {
        addedToDesktopRules: 0,
        addedToDesktopAllowlist: 0,
        addedToExtRules: 0,
        addedToExtAllowlist: 0,
      },
    };
  }
  const merged = mergeDesktopSyncIntoSettings(settings, res.userRules, res.allowlist);
  if (merged.changed) {
    await saveSettings(settings);
    await notifyTabRefreshCosmetic();
  }
  const nextDesktop: DesktopBridgeState = {
    ...prevDesktop,
    connected: true,
    lastCheckedMs: Date.now(),
    lastSyncMs: res.syncedAtMs || Date.now(),
    userRulesCount: res.userRules.length,
    allowlistCount: res.allowlist.length,
  };
  await saveDesktopState(nextDesktop);
  return {
    ok: true,
    settings,
    desktopState: nextDesktop,
    summary: {
      addedToDesktopRules: res.addedToDesktopRules,
      addedToDesktopAllowlist: res.addedToDesktopAllowlist,
      addedToExtRules: merged.addedExtRules,
      addedToExtAllowlist: merged.addedExtAllowlist,
    },
  };
}

async function refreshDesktopAndReconcile(
  settings: ExtensionSettings,
  opts?: { domain?: string; force?: boolean; autoSyncOnConnect?: boolean }
): Promise<DesktopBridgeState> {
  const prev = await getDesktopState(settings.desktop.bridgePort);
  if (settings.desktop.mode === "standalone") {
    const off: DesktopBridgeState = {
      ...emptyDesktopState(settings.desktop.bridgePort),
      lastCheckedMs: Date.now(),
      lastSyncMs: prev.lastSyncMs,
    };
    await saveDesktopState(off);
    if (prev.managingNetwork) {
      await fullSync(settings, false);
    }
    return off;
  }

  if (!opts?.force && Date.now() - prev.lastCheckedMs < 8000) {
    return prev;
  }

  const resp = await probeDesktopStatus(
    settings.desktop.bridgePort,
    settings.desktop.mode,
    opts?.domain
  );
  if (!resp || !resp.online) {
    const off: DesktopBridgeState = {
      ...emptyDesktopState(settings.desktop.bridgePort),
      lastCheckedMs: Date.now(),
      lastSyncMs: prev.lastSyncMs,
    };
    await saveDesktopState(off);
    if (prev.managingNetwork) {
      await fullSync(settings, false);
    }
    return off;
  }

  let next = statusResponseToState(resp, prev.lastSyncMs, true);
  await saveDesktopState(next);

  if (!prev.connected && settings.desktop.autoSyncRules && opts?.autoSyncOnConnect !== false) {
    const synced = await performBidirectionalSync(settings);
    if (synced.ok) {
      next = { ...next, lastSyncMs: synced.desktopState.lastSyncMs };
      await saveDesktopState(next);
    }
  }

  if (
    prev.managingNetwork !== next.managingNetwork ||
    prev.protectionEnabled !== next.protectionEnabled
  ) {
    await fullSync(settings, next.managingNetwork);
  }
  return next;
}

async function createContextMenus(): Promise<void> {
  try {
    await chrome.contextMenus.removeAll();
    chrome.contextMenus.create({
      id: "rg-pick",
      title: "AdGod: 屏蔽此页面广告（元素选择器）",
      contexts: ["page"],
    });
    chrome.contextMenus.create({
      id: "rg-block-target",
      title: "AdGod: 屏蔽此链接/图片地址",
      contexts: ["link", "image", "video", "audio"],
    });
    chrome.contextMenus.create({
      id: "rg-toggle-site",
      title: "AdGod: 在此网站暂停 / 恢复保护",
      contexts: ["page"],
    });
    chrome.contextMenus.create({
      id: "rg-open-log",
      title: "AdGod: 打开实时过滤日志",
      contexts: ["page", "action"],
    });
  } catch (err) {
    console.warn("[AdGod] contextMenus init error:", err);
  }
}

async function notifyTabToast(
  tabId: number,
  text: string,
  kind: "ok" | "err" | "info" = "ok"
): Promise<void> {
  try {
    await chrome.tabs.sendMessage(tabId, { type: "SHOW_TOAST", text, kind });
  } catch {
    try {
      await chrome.action.setBadgeText({ tabId, text: "OK" });
      await chrome.action.setBadgeBackgroundColor({ tabId, color: "#4e9f60" });
    } catch {
      // ignore
    }
  }
}

async function notifyTabRefreshCosmetic(tabId?: number): Promise<void> {
  if (tabId !== undefined && tabId >= 0) {
    try {
      await chrome.tabs.sendMessage(tabId, { type: "REFRESH_COSMETIC" });
    } catch {
      // ignore
    }
    return;
  }
  const tabs = await chrome.tabs.query({ url: ["http://*/*", "https://*/*"] });
  for (const t of tabs) {
    if (t.id !== undefined) {
      try {
        await chrome.tabs.sendMessage(t.id, { type: "REFRESH_COSMETIC" });
      } catch {
        // ignore
      }
    }
  }
}

async function refreshAllSubscriptions(): Promise<ExtensionSettings> {
  const settings = await getSettings();
  const subTexts = await getStoredSubTexts();
  for (const sub of settings.subscriptions) {
    if (!sub.enabled || !/^https?:\/\//i.test(sub.url)) continue;
    try {
      const resp = await fetch(sub.url, { cache: "no-cache" });
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
      const text = await resp.text();
      subTexts[sub.id] = text;
      const compiled = compileFilterText(text, 35000, 14000);
      sub.ruleCount = compiled.dnrRules.length + compiled.cosmeticCount;
      sub.lastUpdated = new Date().toISOString();
      sub.lastError = null;
    } catch (err) {
      sub.lastError = String(err);
    }
  }
  await saveStoredSubTexts(subTexts);
  await saveSettings(settings);
  const desktopState = await getDesktopState(settings.desktop.bridgePort);
  const networkEnabled = desktopState.managingNetwork ? false : settings.protectionEnabled;
  await syncDynamicRules(settings, subTexts, networkEnabled);
  return settings;
}

async function recordBlockedEvent(params: {
  tabId: number;
  url: string;
  initiator: string;
  resourceType: string;
  ruleId: number;
  rulesetId: string;
  dedupeWithRecent?: boolean;
}): Promise<void> {
  const { tabId, url, initiator, resourceType, ruleId, rulesetId, dedupeWithRecent } = params;

  if (dedupeWithRecent) {
    const recent = await getLogs();
    const now = Date.now();
    const dup = recent.find(
      (entry) =>
        entry.tabId === tabId &&
        entry.url === url &&
        now - entry.timestampMs < 1500
    );
    if (dup) return;
  }

  let domain = "";
  try {
    domain = new URL(url).hostname;
  } catch {
    domain = url;
  }
  const { company, category } = lookupCompany(domain);
  const isThreat = rulesetId === "ruleset_security";
  const isStealth = rulesetId === "ruleset_stealth";
  const isTracker =
    rulesetId === "ruleset_privacy" ||
    category === "Analytics" ||
    category === "Telemetry";
  const saved = isStealth ? 0 : resourceType === "image" ? 48000 : 28000;

  await pushLog({
    id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
    timestampMs: Date.now(),
    tabId,
    url,
    domain,
    initiator,
    resourceType,
    action: isThreat ? "threat" : isStealth ? "redirected" : "blocked",
    ruleId,
    rulesetId,
    company,
    category,
    bytesSaved: saved,
  });

  if (!isStealth) {
    const [nextTabCount, settings, stats] = await Promise.all([
      incrementTabStat(tabId, saved),
      getSettings(),
      getStats(),
    ]);
    await syncTabBadge(tabId, nextTabCount, settings.general.showBadge);

    stats.totalBlocked++;
    stats.bytesSaved += saved;
    if (isThreat) stats.threatsBlocked++;
    else if (isTracker) stats.trackersBlocked++;
    else stats.adsBlocked++;

    const hour = Math.floor(Date.now() / 3600000);
    let bucket = stats.hourly.find((h) => h.hour === hour);
    if (!bucket) {
      bucket = { hour, ads: 0, trackers: 0, threats: 0, bytesSaved: 0 };
      stats.hourly.push(bucket);
      if (stats.hourly.length > 72) stats.hourly.shift();
    }
    if (isThreat) bucket.threats++;
    else if (isTracker) bucket.trackers++;
    else bucket.ads++;
    bucket.bytesSaved += saved;

    const cEntry = stats.companies[company] ?? {
      company,
      category,
      blocked: 0,
      bytesSaved: 0,
    };
    cEntry.blocked++;
    cEntry.bytesSaved += saved;
    stats.companies[company] = cEntry;

    const dEntry = stats.domains[domain] ?? { domain, blocked: 0, bytesSaved: 0 };
    dEntry.blocked++;
    dEntry.bytesSaved += saved;
    stats.domains[domain] = dEntry;

    await saveStats(stats);
  }
}

async function fullSync(
  settings: ExtensionSettings,
  desktopManagingNetwork?: boolean
): Promise<void> {
  const effectiveDesktopManaged =
    desktopManagingNetwork ??
    (settings.desktop.mode === "auto" && (await getDesktopState(settings.desktop.bridgePort)).managingNetwork);
  const networkEnabled = effectiveDesktopManaged ? false : settings.protectionEnabled;
  const subTexts = await getStoredSubTexts();
  await syncRulesets(settings, networkEnabled);
  await syncDynamicRules(settings, subTexts, networkEnabled);
  if (effectiveDesktopManaged) {
    if (HAS_ACTION_COUNT_BADGE) {
      await chrome.declarativeNetRequest.setExtensionActionOptions({
        displayActionCountAsBadgeText: false,
      });
    }
    try {
      await chrome.action.setBadgeText({ text: settings.general.showBadge ? "PC" : "" });
      await chrome.action.setBadgeBackgroundColor({ color: "#4e9f60" });
    } catch {
      // ignore
    }
  } else if (HAS_ACTION_COUNT_BADGE) {
    await chrome.declarativeNetRequest.setExtensionActionOptions({
      displayActionCountAsBadgeText: settings.general.showBadge,
    });
    try {
      await chrome.action.setBadgeText({ text: "" });
    } catch {
      // ignore
    }
  } else {
    const tabs = await chrome.tabs.query({});
    const tabStats = await getTabStats();
    for (const t of tabs) {
      if (t.id !== undefined) {
        const count = tabStats[String(t.id)]?.blocked ?? 0;
        await syncTabBadge(t.id, count, settings.general.showBadge);
      }
    }
  }
  await updateTabIcon();
  await notifyTabRefreshCosmetic();
}

chrome.runtime.onInstalled.addListener(async ({ reason }) => {
  const current = await getSettings();
  if (reason === chrome.runtime.OnInstalledReason.INSTALL) {
    await saveSettings(defaultSettings());
  }
  const settings = reason === chrome.runtime.OnInstalledReason.INSTALL ? defaultSettings() : current;
  await createContextMenus();
  const desktopState = await refreshDesktopAndReconcile(settings, { force: true });
  await fullSync(settings, desktopState.managingNetwork);
  await syncUserScripts(settings.userScripts);
  await chrome.alarms.create("rg-desktop-heartbeat", { periodInMinutes: 1 });
  await chrome.alarms.create("rg-periodic-update", { periodInMinutes: 720 });
  await chrome.alarms.create("rg-cleanup-bypasses", { periodInMinutes: 5 });
});

chrome.runtime.onStartup.addListener(async () => {
  const settings = await getSettings();
  await createContextMenus();
  const desktopState = await refreshDesktopAndReconcile(settings, { force: true });
  await fullSync(settings, desktopState.managingNetwork);
  await syncUserScripts(settings.userScripts);
  await chrome.alarms.create("rg-desktop-heartbeat", { periodInMinutes: 1 });
});

chrome.permissions?.onAdded?.addListener(async (perms) => {
  if (perms.permissions?.includes("userScripts")) {
    const settings = await getSettings();
    await syncUserScripts(settings.userScripts);
  }
});

chrome.permissions?.onRemoved?.addListener(async (perms) => {
  if (perms.permissions?.includes("userScripts")) {
    const settings = await getSettings();
    await syncUserScripts(settings.userScripts);
  }
});

chrome.alarms.onAlarm.addListener(async (alarm) => {
  if (alarm.name === "rg-desktop-heartbeat") {
    const settings = await getSettings();
    await refreshDesktopAndReconcile(settings, { force: true });
  } else if (alarm.name === "rg-periodic-update") {
    await refreshAllSubscriptions();
  } else if (alarm.name === "rg-cleanup-bypasses") {
    await cleanupExpiredBypasses();
  }
});

chrome.tabs.onActivated.addListener(async ({ tabId }) => {
  try {
    const [tab, settings, tabStats] = await Promise.all([
      chrome.tabs.get(tabId),
      getSettings(),
      getTabStats(),
    ]);
    let domain: string | undefined;
    if (tab.url && /^https?:\/\//i.test(tab.url)) {
      domain = new URL(tab.url).hostname.toLowerCase();
    }
    const desktopState = await refreshDesktopAndReconcile(settings, { domain, force: false });
    await updateTabIcon(tabId, tab.url);
    if (!desktopState.managingNetwork) {
      await syncTabBadge(tabId, tabStats[String(tabId)]?.blocked ?? 0, settings.general.showBadge);
    }
  } catch {
    // ignore
  }
});

chrome.tabs.onUpdated.addListener(async (tabId, changeInfo, tab) => {
  if (changeInfo.status === "loading" && changeInfo.url) {
    await resetTabStat(tabId);
    const settings = await getSettings();
    await syncTabBadge(tabId, 0, settings.general.showBadge);
  }
  if (changeInfo.status === "loading" || changeInfo.url) {
    await updateTabIcon(tabId, changeInfo.url ?? tab.url);
  }
});

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  const tabId = tab?.id;
  if (info.menuItemId === "rg-open-log") {
    await chrome.tabs.create({ url: chrome.runtime.getURL("log/log.html") });
    return;
  }
  if (tabId === undefined) return;

  if (info.menuItemId === "rg-pick") {
    try {
      await chrome.scripting.executeScript({
        target: { tabId },
        files: ["content/element-picker.js"],
      });
    } catch (err) {
      await notifyTabToast(tabId, `无法在此页面启动选择器: ${err}`, "err");
    }
    return;
  }

  if (info.menuItemId === "rg-block-target") {
    const targetUrl = info.srcUrl || info.linkUrl;
    if (!targetUrl) return;
    try {
      const parsed = new URL(targetUrl);
      const rule = `||${parsed.hostname}${parsed.pathname}`;
      const settings = await getSettings();
      if (!settings.userRules.some((r) => r.rule === rule)) {
        settings.userRules.unshift({
          id: `ur-${Date.now()}`,
          rule,
          enabled: true,
          comment: "Added from context menu",
        });
        await saveSettings(settings);
        const desktopState = await getDesktopState(settings.desktop.bridgePort);
        if (settings.desktop.mode === "auto" && desktopState.connected) {
          void pushDesktopRule(settings.desktop.bridgePort, settings.desktop.mode, rule, "Added from browser context menu");
        }
        if (!desktopState.managingNetwork) {
          await syncDynamicRules(settings, await getStoredSubTexts(), settings.protectionEnabled);
        }
      }
      await notifyTabToast(tabId, `AdGod 已添加屏蔽规则: ${parsed.hostname}`, "ok");
    } catch (err) {
      await notifyTabToast(tabId, `添加规则失败: ${err}`, "err");
    }
    return;
  }

  if (info.menuItemId === "rg-toggle-site" && tab?.url && /^https?:\/\//i.test(tab.url)) {
    const host = new URL(tab.url).hostname.toLowerCase();
    const settings = await getSettings();
    const exists = settings.allowlist.includes(host);
    if (exists) {
      settings.allowlist = settings.allowlist.filter((d) => d !== host);
    } else {
      settings.allowlist.push(host);
    }
    await saveSettings(settings);
    const desktopState = await getDesktopState(settings.desktop.bridgePort);
    if (settings.desktop.mode === "auto" && desktopState.connected) {
      await setDesktopAllowlist(settings.desktop.bridgePort, settings.desktop.mode, host, !exists);
    }
    await fullSync(settings, desktopState.managingNetwork);
    await updateTabIcon(tabId, tab.url);
    await notifyTabToast(
      tabId,
      exists ? `AdGod 已恢复保护 ${host}` : `AdGod 已在此网站暂停 (${host})`,
      "info"
    );
  }
});

// Track matched DNR rules (Chrome unpacked / Firefox with extensions.dnr.feedback=true)
if (chrome.declarativeNetRequest.onRuleMatchedDebug) {
  chrome.declarativeNetRequest.onRuleMatchedDebug.addListener(async (info) => {
    try {
      await recordBlockedEvent({
        tabId: info.request.tabId,
        url: info.request.url,
        initiator: info.request.initiator ?? "",
        resourceType: info.request.type,
        ruleId: info.rule.ruleId,
        rulesetId: info.rule.rulesetId ?? "dynamic",
      });
    } catch (err) {
      console.warn("[AdGod] onRuleMatchedDebug err:", err);
    }
  });
}

// Firefox MV3 telemetry fallback: DNR blocks surface as NS_ERROR_ABORT on webRequest.onErrorOccurred
if (chrome.webRequest?.onErrorOccurred) {
  chrome.webRequest.onErrorOccurred.addListener(
    async (details) => {
      if (details.error !== "NS_ERROR_ABORT") return;
      try {
        const settings = await getSettings();
        if (!settings.protectionEnabled) return;
        const firefoxDetails = details as chrome.webRequest.OnErrorOccurredDetails & {
          originUrl?: string;
        };
        const initiatorUrl = firefoxDetails.originUrl ?? details.initiator ?? "";
        if (initiatorUrl && /^https?:\/\//i.test(initiatorUrl)) {
          const host = new URL(initiatorUrl).hostname;
          if (isDomainAllowlisted(host, settings)) return;
        }
        await recordBlockedEvent({
          tabId: details.tabId,
          url: details.url,
          initiator: initiatorUrl,
          resourceType: details.type,
          ruleId: 0,
          rulesetId: "dnr-firefox",
          dedupeWithRecent: true,
        });
      } catch {
        // ignore telemetry errors
      }
    },
    { urls: ["http://*/*", "https://*/*"] }
  );
}

chrome.runtime.onMessage.addListener((message: RuntimeMessage, _sender, sendResponse) => {
  (async () => {
    try {
      switch (message.type) {
        case "GET_STATE": {
          const [settings, stats, tabStats] = await Promise.all([
            getSettings(),
            getStats(),
            getTabStats(),
          ]);
          const desktopState = await refreshDesktopAndReconcile(settings, {
            domain: message.domain,
            force: true,
          });
          const tabStat =
            message.tabId !== undefined
              ? (tabStats[String(message.tabId)] ?? { blocked: 0, bytesSaved: 0 })
              : { blocked: 0, bytesSaved: 0 };
          sendResponse({
            ok: true,
            settings,
            stats,
            tabStat,
            desktopState,
            userScriptsAvailable: isUserScriptsAvailable(),
          });
          break;
        }
        case "TOGGLE_GLOBAL": {
          const settings = await getSettings();
          let desktopState = await getDesktopState(settings.desktop.bridgePort);
          settings.protectionEnabled = message.enabled;
          await saveSettings(settings);
          if (settings.desktop.mode === "auto" && desktopState.connected) {
            const resp = await setDesktopProtection(
              settings.desktop.bridgePort,
              settings.desktop.mode,
              message.enabled
            );
            if (resp) {
              desktopState = statusResponseToState(resp, desktopState.lastSyncMs, true);
              await saveDesktopState(desktopState);
            } else {
              desktopState = {
                ...emptyDesktopState(settings.desktop.bridgePort),
                lastCheckedMs: Date.now(),
                lastSyncMs: desktopState.lastSyncMs,
              };
              await saveDesktopState(desktopState);
            }
          }
          await fullSync(settings, desktopState.managingNetwork);
          sendResponse({ ok: true, settings, desktopState });
          break;
        }
        case "TOGGLE_SITE": {
          const domain = message.domain.trim().toLowerCase();
          const settings = await getSettings();
          if (message.enabled) {
            settings.allowlist = settings.allowlist.filter((d) => d !== domain);
          } else if (!settings.allowlist.includes(domain)) {
            settings.allowlist.push(domain);
          }
          await saveSettings(settings);
          let desktopState = await getDesktopState(settings.desktop.bridgePort);
          if (settings.desktop.mode === "auto" && desktopState.connected) {
            const allowRes = await setDesktopAllowlist(
              settings.desktop.bridgePort,
              settings.desktop.mode,
              domain,
              !message.enabled
            );
            if (allowRes?.ok) {
              desktopState = {
                ...desktopState,
                siteAllowlisted: allowRes.siteAllowlisted,
                allowlistCount: allowRes.allowlist.length,
              };
              await saveDesktopState(desktopState);
            }
          }
          await fullSync(settings, desktopState.managingNetwork);
          sendResponse({ ok: true, settings, desktopState });
          break;
        }
        case "UPDATE_SETTINGS": {
          await saveSettings(message.settings);
          const desktopState = await refreshDesktopAndReconcile(message.settings, {
            force: true,
            autoSyncOnConnect: false,
          });
          await fullSync(message.settings, desktopState.managingNetwork);
          sendResponse({ ok: true, settings: message.settings, desktopState });
          break;
        }
        case "ADD_QUICK_RULE": {
          const settings = await getSettings();
          const clean = message.rule.trim();
          if (clean && !settings.userRules.some((r) => r.rule === clean)) {
            settings.userRules.unshift({
              id: `ur-${Date.now()}`,
              rule: clean,
              enabled: true,
              comment: message.comment,
            });
            await saveSettings(settings);
            const desktopState = await getDesktopState(settings.desktop.bridgePort);
            if (settings.desktop.mode === "auto" && desktopState.connected) {
              await pushDesktopRule(
                settings.desktop.bridgePort,
                settings.desktop.mode,
                clean,
                message.comment
              );
            }
            if (parseCosmeticRule(clean)) {
              await notifyTabRefreshCosmetic();
            } else if (!desktopState.managingNetwork) {
              await syncDynamicRules(settings, await getStoredSubTexts(), settings.protectionEnabled);
            }
          }
          sendResponse({ ok: true, settings });
          break;
        }
        case "ADD_COSMETIC_RULE": {
          const settings = await getSettings();
          const rule = `${message.domain}##${message.selector}`;
          if (!settings.userRules.some((r) => r.rule === rule)) {
            settings.userRules.unshift({
              id: `cos-${Date.now()}`,
              rule,
              enabled: true,
              comment: "Created via Element Picker",
            });
            await saveSettings(settings);
            const desktopState = await getDesktopState(settings.desktop.bridgePort);
            if (settings.desktop.mode === "auto" && desktopState.connected) {
              await pushDesktopRule(
                settings.desktop.bridgePort,
                settings.desktop.mode,
                rule,
                "Created via Element Picker"
              );
            }
          }
          await notifyTabRefreshCosmetic();
          sendResponse({ ok: true, rule });
          break;
        }
        case "SYNC_WITH_DESKTOP": {
          const settings = await getSettings();
          const synced = await performBidirectionalSync(settings);
          if (!synced.ok) {
            sendResponse({ ok: false, error: "Desktop client unreachable" });
            break;
          }
          if (settings.desktop.mode === "auto") {
            const refreshed = await refreshDesktopAndReconcile(synced.settings, {
              force: true,
              autoSyncOnConnect: false,
            });
            sendResponse({
              ok: true,
              settings: synced.settings,
              desktopState: refreshed,
              summary: synced.summary,
            });
          } else {
            sendResponse({
              ok: true,
              settings: synced.settings,
              desktopState: synced.desktopState,
              summary: synced.summary,
            });
          }
          break;
        }
        case "OPEN_DESKTOP_PAGE": {
          const settings = await getSettings();
          const opened = await openDesktopPage(
            settings.desktop.bridgePort,
            settings.desktop.mode,
            message.page
          );
          sendResponse({ ok: opened });
          break;
        }
        case "REFRESH_DESKTOP_STATUS": {
          const settings = await getSettings();
          const desktopState = await refreshDesktopAndReconcile(settings, {
            domain: message.domain,
            force: true,
          });
          sendResponse({ ok: true, desktopState });
          break;
        }
        case "UPDATE_SUBSCRIPTIONS": {
          const settings = await refreshAllSubscriptions();
          sendResponse({ ok: true, settings });
          break;
        }
        case "LAUNCH_PICKER": {
          let tabId = message.tabId;
          if (tabId === undefined) {
            const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
            tabId = tab?.id;
          }
          if (tabId !== undefined) {
            await chrome.scripting.executeScript({
              target: { tabId },
              files: ["content/element-picker.js"],
            });
          }
          sendResponse({ ok: true });
          break;
        }
        case "GET_LOGS": {
          sendResponse({ ok: true, logs: await getLogs() });
          break;
        }
        case "CLEAR_LOGS": {
          await clearLogs();
          sendResponse({ ok: true });
          break;
        }
        case "CLEAR_STATS": {
          await saveStats(emptyStats());
          sendResponse({ ok: true });
          break;
        }
        case "BYPASS_THREAT": {
          await addSessionBypass(message.domain);
          sendResponse({ ok: true });
          break;
        }
        case "SYNC_USERSCRIPTS": {
          const settings = await getSettings();
          const res = await syncUserScripts(settings.userScripts);
          sendResponse({ ok: true, ...res });
          break;
        }
        case "CHECK_USERSCRIPTS_API": {
          sendResponse({ ok: true, available: isUserScriptsAvailable() });
          break;
        }
        default:
          sendResponse({ ok: false, error: "Unknown message type" });
      }
    } catch (err) {
      sendResponse({ ok: false, error: String(err) });
    }
  })();
  return true;
});
