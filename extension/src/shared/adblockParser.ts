import type { UserScriptConfig } from "./types";

const RESOURCE_TYPE_MAP: Record<string, chrome.declarativeNetRequest.ResourceType> = {
  script: "script" as chrome.declarativeNetRequest.ResourceType,
  image: "image" as chrome.declarativeNetRequest.ResourceType,
  stylesheet: "stylesheet" as chrome.declarativeNetRequest.ResourceType,
  xmlhttprequest: "xmlhttprequest" as chrome.declarativeNetRequest.ResourceType,
  subdocument: "sub_frame" as chrome.declarativeNetRequest.ResourceType,
  document: "main_frame" as chrome.declarativeNetRequest.ResourceType,
  font: "font" as chrome.declarativeNetRequest.ResourceType,
  media: "media" as chrome.declarativeNetRequest.ResourceType,
  object: "object" as chrome.declarativeNetRequest.ResourceType,
  ping: "ping" as chrome.declarativeNetRequest.ResourceType,
  websocket: "websocket" as chrome.declarativeNetRequest.ResourceType,
};

const DEFAULT_TYPES = [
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
] as chrome.declarativeNetRequest.ResourceType[];

export interface ParsedCosmeticRule {
  domains: string[];
  selector: string;
  isException: boolean;
}

function isAscii(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    if (s.charCodeAt(i) > 127) return false;
  }
  return true;
}

export function parseNetworkRuleToDnr(
  rawRule: string,
  id: number
): chrome.declarativeNetRequest.Rule | null {
  const line = rawRule.trim();
  if (
    !line ||
    line.startsWith("!") ||
    line.startsWith("[") ||
    line.includes("##") ||
    line.includes("#@#") ||
    line.includes("#?#") ||
    line.includes("#%#")
  ) {
    return null;
  }

  let isAllow = false;
  let body = line;
  if (body.startsWith("@@")) {
    isAllow = true;
    body = body.slice(2);
  }

  let optionsPart = "";
  const dollarIdx = body.lastIndexOf("$");
  if (dollarIdx > 0) {
    optionsPart = body.slice(dollarIdx + 1);
    body = body.slice(0, dollarIdx);
  }

  const urlFilter = body.trim();
  if (!urlFilter || urlFilter.length > 220 || !isAscii(urlFilter)) {
    return null;
  }

  let resourceTypes: chrome.declarativeNetRequest.ResourceType[] = [];
  let domainType: "firstParty" | "thirdParty" | undefined;
  let initiatorDomains: string[] | undefined;
  let excludedInitiatorDomains: string[] | undefined;
  let priority = isAllow ? 5000 : 10;

  if (optionsPart) {
    const tokens = optionsPart.split(",").map((t) => t.trim());
    for (const tok of tokens) {
      const low = tok.toLowerCase();
      if (!low) continue;
      if (low === "third-party" || low === "3p") {
        domainType = "thirdParty";
      } else if (low === "first-party" || low === "1p" || low === "~third-party") {
        domainType = "firstParty";
      } else if (low === "important") {
        priority = isAllow ? 6000 : 2000;
      } else if (low.startsWith("domain=")) {
        const list = tok
          .slice(7)
          .split("|")
          .map((d) => d.trim().toLowerCase())
          .filter(Boolean);
        const inc = list.filter((d) => !d.startsWith("~"));
        const exc = list.filter((d) => d.startsWith("~")).map((d) => d.slice(1));
        if (inc.length > 0) initiatorDomains = inc;
        if (exc.length > 0) excludedInitiatorDomains = exc;
      } else if (RESOURCE_TYPE_MAP[low]) {
        resourceTypes.push(RESOURCE_TYPE_MAP[low]);
      } else if (low === "document" && isAllow) {
        resourceTypes.push("main_frame" as chrome.declarativeNetRequest.ResourceType);
      }
    }
  }

  if (resourceTypes.length === 0) {
    resourceTypes = isAllow
      ? (["main_frame", ...DEFAULT_TYPES] as chrome.declarativeNetRequest.ResourceType[])
      : DEFAULT_TYPES;
  }

  const condition: chrome.declarativeNetRequest.RuleCondition = {
    urlFilter,
    resourceTypes,
  };
  if (domainType) condition.domainType = domainType;
  if (initiatorDomains) condition.initiatorDomains = initiatorDomains;
  if (excludedInitiatorDomains) condition.excludedInitiatorDomains = excludedInitiatorDomains;

  return {
    id,
    priority,
    action: {
      type: (isAllow ? "allow" : "block") as chrome.declarativeNetRequest.RuleActionType,
    },
    condition,
  };
}

export function parseCosmeticRule(rawRule: string): ParsedCosmeticRule | null {
  const line = rawRule.trim();
  if (!line || line.startsWith("!")) return null;
  if (line.includes("#@#")) {
    const idx = line.indexOf("#@#");
    const domains = line
      .slice(0, idx)
      .split(",")
      .map((s) => s.trim().toLowerCase())
      .filter(Boolean);
    const selector = line.slice(idx + 3).trim();
    if (!selector) return null;
    return { domains, selector, isException: true };
  }
  if (line.includes("##")) {
    const idx = line.indexOf("##");
    const domains = line
      .slice(0, idx)
      .split(",")
      .map((s) => s.trim().toLowerCase())
      .filter(Boolean);
    const selector = line.slice(idx + 2).trim();
    if (!selector) return null;
    return { domains, selector, isException: false };
  }
  return null;
}

export function compileFilterText(
  text: string,
  startId: number,
  maxRules: number
): { dnrRules: chrome.declarativeNetRequest.Rule[]; cosmeticCount: number } {
  const dnrRules: chrome.declarativeNetRequest.Rule[] = [];
  let nextId = startId;
  let cosmeticCount = 0;
  for (const line of text.split(/\r?\n/)) {
    if (parseCosmeticRule(line)) {
      cosmeticCount++;
      continue;
    }
    if (dnrRules.length >= maxRules) continue;
    const rule = parseNetworkRuleToDnr(line, nextId);
    if (rule) {
      dnrRules.push(rule);
      nextId++;
    }
  }
  return { dnrRules, cosmeticCount };
}

export function parseUserScriptMeta(code: string, fallbackId: string): UserScriptConfig {
  let name = "Unnamed Script";
  let namespace = "https://adgod.local";
  let version = "1.0.0";
  let description = "";
  const matches: string[] = [];
  const excludes: string[] = [];
  let runAt: "document_start" | "document_end" | "document_idle" = "document_end";

  let inMeta = false;
  for (const raw of code.split(/\r?\n/)) {
    const line = raw.trim();
    if (line.includes("==UserScript==")) {
      inMeta = true;
      continue;
    }
    if (line.includes("==/UserScript==")) break;
    if (!inMeta || !line.startsWith("//")) continue;
    const rest = line.slice(2).trim();
    if (!rest.startsWith("@")) continue;
    const m = rest.slice(1).match(/^([^\s]+)\s+(.+)$/);
    if (!m) continue;
    const key = m[1].toLowerCase();
    const val = m[2].trim();
    if (key === "name") name = val;
    else if (key === "namespace") namespace = val;
    else if (key === "version") version = val;
    else if (key === "description") description = val;
    else if (key === "match" || key === "include") {
      matches.push(val.startsWith("*://") ? val.replace(/^\*:\/\//, "https?://") : val);
    } else if (key === "exclude") excludes.push(val);
    else if (key === "run-at") {
      if (val === "document-start") runAt = "document_start";
      else if (val === "document-idle") runAt = "document_idle";
      else runAt = "document_end";
    }
  }

  // Normalize chrome.userScripts match patterns (does not accept regex-like https?://)
  const normalizedMatches = (matches.length > 0 ? matches : ["http://*/*", "https://*/*"]).flatMap(
    (p) => {
      if (p.startsWith("https?://")) {
        const tail = p.slice("https?://".length);
        return [`http://${tail}`, `https://${tail}`];
      }
      return [p];
    }
  );

  // Never allow underscore-leading IDs (Chrome userScripts constraint)
  const safeId = fallbackId.replace(/^_+/, "s-");

  return {
    id: safeId,
    name,
    namespace,
    version,
    description,
    enabled: true,
    matches: Array.from(new Set(normalizedMatches)),
    excludes,
    runAt,
    code,
  };
}
