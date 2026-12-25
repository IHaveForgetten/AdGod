import { compileFilterText, parseNetworkRuleToDnr } from "../shared/adblockParser";
import { getBypasses, saveBypasses } from "../shared/storage";
import type { ExtensionSettings } from "../shared/types";

const STATIC_RULESET_IDS = [
  "ruleset_ads",
  "ruleset_privacy",
  "ruleset_annoyances",
  "ruleset_stealth",
  "ruleset_security",
] as const;

const DYNAMIC_ALLOWLIST_START = 10000;
const DYNAMIC_STEALTH_START = 20000;
const DYNAMIC_USER_START = 25000;
const DYNAMIC_SUB_START = 35000;
const MAX_DYNAMIC_RULES = 14000; // safe margin under Chrome 30,000 limit
const SESSION_BYPASS_START = 50000;

export async function syncRulesets(
  settings: ExtensionSettings,
  networkEnabled = settings.protectionEnabled
): Promise<void> {
  const enableIds: string[] = [];
  const disableIds: string[] = [];

  const desired: Record<string, boolean> = networkEnabled
    ? {
        ruleset_ads: settings.rulesets.ads,
        ruleset_privacy: settings.rulesets.privacy,
        ruleset_annoyances: settings.rulesets.annoyances,
        ruleset_stealth: settings.rulesets.stealth,
        ruleset_security: settings.rulesets.security,
      }
    : {
        ruleset_ads: false,
        ruleset_privacy: false,
        ruleset_annoyances: false,
        ruleset_stealth: false,
        ruleset_security: false,
      };

  for (const id of STATIC_RULESET_IDS) {
    if (desired[id]) enableIds.push(id);
    else disableIds.push(id);
  }

  await chrome.declarativeNetRequest.updateEnabledRulesets({
    enableRulesetIds: enableIds,
    disableRulesetIds: disableIds,
  });
}

export async function syncDynamicRules(
  settings: ExtensionSettings,
  subscriptionRuleTexts: Record<string, string> = {},
  networkEnabled = settings.protectionEnabled
): Promise<void> {
  const existing = await chrome.declarativeNetRequest.getDynamicRules();
  const removeRuleIds = existing.map((r) => r.id);
  const addRules: chrome.declarativeNetRequest.Rule[] = [];

  if (!networkEnabled) {
    await chrome.declarativeNetRequest.updateDynamicRules({ removeRuleIds, addRules: [] });
    return;
  }

  // 1. Allowlist rules (10000..19999)
  let allowId = DYNAMIC_ALLOWLIST_START;
  if (settings.allowlistInverted && settings.allowlist.length > 0) {
    const cleanDomains = settings.allowlist
      .map((d) => d.trim().replace(/^\*\./, "").toLowerCase())
      .filter(Boolean);
    if (cleanDomains.length > 0) {
      addRules.push({
        id: allowId++,
        priority: 10000,
        action: { type: "allowAllRequests" as chrome.declarativeNetRequest.RuleActionType },
        condition: {
          excludedInitiatorDomains: cleanDomains,
          resourceTypes: ["main_frame" as chrome.declarativeNetRequest.ResourceType],
        },
      });
    }
  } else {
    for (const raw of settings.allowlist) {
      const domain = raw.trim().replace(/^\*\./, "").toLowerCase();
      if (!domain || allowId >= 19999) continue;
      addRules.push({
        id: allowId++,
        priority: 10000,
        action: { type: "allowAllRequests" as chrome.declarativeNetRequest.RuleActionType },
        condition: {
          requestDomains: [domain],
          resourceTypes: ["main_frame" as chrome.declarativeNetRequest.ResourceType],
        },
      });
      addRules.push({
        id: allowId++,
        priority: 10000,
        action: { type: "allow" as chrome.declarativeNetRequest.RuleActionType },
        condition: {
          initiatorDomains: [domain],
          resourceTypes: [
            "sub_frame",
            "stylesheet",
            "script",
            "image",
            "font",
            "object",
            "xmlhttprequest",
            "ping",
            "media",
            "websocket",
            "other",
          ] as chrome.declarativeNetRequest.ResourceType[],
        },
      });
    }
  }

  // 2. Stealth Mode dynamic overrides (20000..24999)
  let stealthId = DYNAMIC_STEALTH_START;
  if (settings.rulesets.stealth) {
    if (settings.stealth.stripTrackingParams && settings.stealth.trackingParams.length > 0) {
      addRules.push({
        id: stealthId++,
        priority: 5,
        action: {
          type: "redirect" as chrome.declarativeNetRequest.RuleActionType,
          redirect: {
            transform: {
              queryTransform: {
                removeParams: settings.stealth.trackingParams.slice(0, 64),
              },
            },
          },
        },
        condition: {
          urlFilter: "*://*/*?*",
          resourceTypes: ["main_frame", "sub_frame"] as chrome.declarativeNetRequest.ResourceType[],
        },
      });
    }

    const reqHeaders: chrome.declarativeNetRequest.ModifyHeaderInfo[] = [];
    if (settings.stealth.sendDntGpc) {
      reqHeaders.push({
        header: "DNT",
        operation: "set" as chrome.declarativeNetRequest.HeaderOperation,
        value: "1",
      });
      reqHeaders.push({
        header: "Sec-GPC",
        operation: "set" as chrome.declarativeNetRequest.HeaderOperation,
        value: "1",
      });
    }
    if (settings.stealth.stripXClientData) {
      reqHeaders.push({
        header: "X-Client-Data",
        operation: "remove" as chrome.declarativeNetRequest.HeaderOperation,
      });
    }
    if (settings.stealth.spoofUserAgent && settings.stealth.customUserAgent.trim()) {
      reqHeaders.push({
        header: "User-Agent",
        operation: "set" as chrome.declarativeNetRequest.HeaderOperation,
        value: settings.stealth.customUserAgent.trim(),
      });
    }
    if (reqHeaders.length > 0) {
      addRules.push({
        id: stealthId++,
        priority: 5,
        action: {
          type: "modifyHeaders" as chrome.declarativeNetRequest.RuleActionType,
          requestHeaders: reqHeaders,
        },
        condition: {
          urlFilter: "*",
          resourceTypes: [
            "main_frame",
            "sub_frame",
            "xmlhttprequest",
            "script",
            "image",
            "other",
          ] as chrome.declarativeNetRequest.ResourceType[],
        },
      });
    }

    if (settings.stealth.hideThirdPartyReferer) {
      addRules.push({
        id: stealthId++,
        priority: 5,
        action: {
          type: "modifyHeaders" as chrome.declarativeNetRequest.RuleActionType,
          requestHeaders: [
            {
              header: "Referer",
              operation: "remove" as chrome.declarativeNetRequest.HeaderOperation,
            },
          ],
        },
        condition: {
          urlFilter: "*",
          domainType: "thirdParty" as chrome.declarativeNetRequest.DomainType,
          resourceTypes: [
            "sub_frame",
            "xmlhttprequest",
            "script",
            "image",
            "other",
          ] as chrome.declarativeNetRequest.ResourceType[],
        },
      });
    }
  }

  // 3. User rules (25000..34999)
  let userId = DYNAMIC_USER_START;
  for (const entry of settings.userRules) {
    if (!entry.enabled || userId >= 34999) continue;
    const compiled = parseNetworkRuleToDnr(entry.rule, userId);
    if (compiled) {
      addRules.push(compiled);
      userId++;
    }
  }

  // 4. Custom filter subscriptions (35000..49999)
  let subId = DYNAMIC_SUB_START;
  for (const sub of settings.subscriptions) {
    if (!sub.enabled) continue;
    const text = subscriptionRuleTexts[sub.id];
    if (!text) continue;
    const remaining = MAX_DYNAMIC_RULES - (subId - DYNAMIC_SUB_START);
    if (remaining <= 0) break;
    const { dnrRules } = compileFilterText(text, subId, remaining);
    for (const r of dnrRules) {
      addRules.push(r);
      subId++;
    }
  }

  await chrome.declarativeNetRequest.updateDynamicRules({
    removeRuleIds,
    addRules,
  });
}

export async function addSessionBypass(domain: string): Promise<void> {
  const clean = domain.trim().toLowerCase();
  if (!clean) return;
  const bypasses = await getBypasses();
  const now = Date.now();
  const valid = bypasses.filter((b) => b.expiresAtMs > now && b.domain !== clean);
  const usedIds = new Set(valid.map((b) => b.ruleId));
  let ruleId = SESSION_BYPASS_START;
  while (usedIds.has(ruleId)) ruleId++;

  valid.push({ domain: clean, ruleId, expiresAtMs: now + 15 * 60 * 1000 });
  await saveBypasses(valid);

  await chrome.declarativeNetRequest.updateSessionRules({
    removeRuleIds: [ruleId],
    addRules: [
      {
        id: ruleId,
        priority: 20000,
        action: { type: "allow" as chrome.declarativeNetRequest.RuleActionType },
        condition: {
          urlFilter: `||${clean}^`,
          resourceTypes: ["main_frame", "sub_frame", "script", "image", "xmlhttprequest", "other"] as chrome.declarativeNetRequest.ResourceType[],
        },
      },
    ],
  });
}

export async function cleanupExpiredBypasses(): Promise<void> {
  const bypasses = await getBypasses();
  const now = Date.now();
  const expired = bypasses.filter((b) => b.expiresAtMs <= now);
  if (expired.length === 0) return;
  const active = bypasses.filter((b) => b.expiresAtMs > now);
  await chrome.declarativeNetRequest.updateSessionRules({
    removeRuleIds: expired.map((b) => b.ruleId),
  });
  await saveBypasses(active);
}
