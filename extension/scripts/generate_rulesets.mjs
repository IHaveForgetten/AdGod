import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..", "..");
const filtersPath = path.join(rootDir, "src-tauri", "assets", "starter_filters.txt");
const threatsPath = path.join(rootDir, "src-tauri", "assets", "starter_threats.txt");
const outDir = path.join(rootDir, "extension", "assets", "rules");

fs.mkdirSync(outDir, { recursive: true });

const filtersText = fs.readFileSync(filtersPath, "utf8");
const threatsText = fs.readFileSync(threatsPath, "utf8");

const DEFAULT_BLOCK_TYPES = [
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
];

function isAscii(str) {
  for (let i = 0; i < str.length; i++) {
    if (str.charCodeAt(i) > 127) return false;
  }
  return true;
}

const adsRules = [];
const privacyRules = [];
const annoyancesRules = [];
const globalSelectors = [];
const domainSelectors = {};

let section = "ads";
let adId = 1;
let privacyId = 1000;
let annoyId = 2000;

const RESOURCE_TYPE_MAP = {
  script: "script",
  image: "image",
  stylesheet: "stylesheet",
  xmlhttprequest: "xmlhttprequest",
  xhr: "xmlhttprequest",
  subdocument: "sub_frame",
  document: "main_frame",
  font: "font",
  media: "media",
  object: "object",
  ping: "ping",
  websocket: "websocket",
  other: "other",
};

function parseDnrCondition(line) {
  let body = line;
  let optionsPart = "";
  const dollarIdx = body.lastIndexOf("$");
  if (dollarIdx > 0) {
    optionsPart = body.slice(dollarIdx + 1);
    body = body.slice(0, dollarIdx);
  }
  const urlFilter = body.trim();
  if (!urlFilter || urlFilter.length < 3 || urlFilter.length > 180 || !isAscii(urlFilter)) {
    return null;
  }

  let resourceTypes = [];
  let domainType;
  let initiatorDomains;
  let excludedInitiatorDomains;
  let priority = 1;

  if (optionsPart) {
    for (const rawTok of optionsPart.split(",")) {
      const tok = rawTok.trim();
      const low = tok.toLowerCase();
      if (!low) continue;
      if (low === "third-party" || low === "3p") {
        domainType = "thirdParty";
      } else if (low === "first-party" || low === "1p" || low === "~third-party") {
        domainType = "firstParty";
      } else if (low === "important") {
        priority = 2;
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
      }
    }
  }

  if (resourceTypes.length === 0) {
    resourceTypes = DEFAULT_BLOCK_TYPES;
  }

  const condition = {
    urlFilter,
    resourceTypes: Array.from(new Set(resourceTypes)),
  };
  if (domainType) condition.domainType = domainType;
  if (initiatorDomains) condition.initiatorDomains = initiatorDomains;
  if (excludedInitiatorDomains) condition.excludedInitiatorDomains = excludedInitiatorDomains;
  return { urlFilter, priority, condition };
}

for (const rawLine of filtersText.split(/\r?\n/)) {
  const line = rawLine.trim();
  if (!line) continue;
  if (line.startsWith("!")) {
    const low = line.toLowerCase();
    if (low.includes("tracking") || low.includes("analytics")) {
      section = "privacy";
    } else if (
      low.includes("chinese") ||
      low.includes("advertising") ||
      low.includes("monetag") ||
      low.includes("vignette") ||
      low.includes("generic") ||
      low.includes("test")
    ) {
      section = "ads";
    } else if (low.includes("annoyance") || low.includes("social")) {
      section = "annoyances";
    }
    continue;
  }

  // Cosmetic rules
  if (line.includes("##") && !line.includes("#@#")) {
    const idx = line.indexOf("##");
    const domainsPart = line.slice(0, idx).trim();
    const selector = line.slice(idx + 2).trim();
    if (!selector) continue;
    if (!domainsPart) {
      if (!globalSelectors.includes(selector)) globalSelectors.push(selector);
    } else {
      for (const d of domainsPart.split(",").map((s) => s.trim()).filter(Boolean)) {
        if (!domainSelectors[d]) domainSelectors[d] = [];
        if (!domainSelectors[d].includes(selector)) domainSelectors[d].push(selector);
      }
    }
    continue;
  }

  if (line.startsWith("@@") || line.includes("#@#") || !isAscii(line)) continue;

  const parsed = parseDnrCondition(line);
  if (!parsed) continue;
  const { urlFilter, priority, condition } = parsed;

  const isTracker =
    section === "privacy" ||
    /analytics|tracking|tracker|telemetry|pixel|beacon|hm\.baidu|mmstat|umeng|cnzz|hotjar|mixpanel|amplitude|scorecardresearch|clarity\.ms|bugly|growingio|sensorsdata|talkingdata/i.test(
      urlFilter
    );

  const isAnnoy =
    section === "annoyances" ||
    /popads|popcash|propellerads|facebook\.net\/signals|snapchat|pinterest|linkedin/i.test(
      urlFilter
    );

  if (isTracker && privacyId < 1999) {
    privacyRules.push({
      id: privacyId++,
      priority,
      action: { type: "block" },
      condition,
    });
  } else if (isAnnoy && annoyId < 2999) {
    annoyancesRules.push({
      id: annoyId++,
      priority,
      action: { type: "block" },
      condition,
    });
  } else if (adId < 999) {
    adsRules.push({
      id: adId++,
      priority,
      action: { type: "block" },
      condition,
    });
  }
}

// Stealth ruleset (URL param stripping + privacy headers)
const TRACKING_PARAMS = [
  "utm_source",
  "utm_medium",
  "utm_campaign",
  "utm_term",
  "utm_content",
  "fbclid",
  "gclid",
  "msclkid",
  "yclid",
  "mc_cid",
  "mc_eid",
  "spm",
  "vd_source",
  "share_source",
  "_hsenc",
  "_hsmi",
];

const stealthRules = [
  {
    id: 3001,
    priority: 1,
    action: {
      type: "redirect",
      redirect: {
        transform: {
          queryTransform: {
            removeParams: TRACKING_PARAMS,
          },
        },
      },
    },
    condition: {
      urlFilter: "*://*/*?*",
      resourceTypes: ["main_frame", "sub_frame"],
    },
  },
  {
    id: 3002,
    priority: 1,
    action: {
      type: "modifyHeaders",
      requestHeaders: [
        { header: "DNT", operation: "set", value: "1" },
        { header: "Sec-GPC", operation: "set", value: "1" },
        { header: "X-Client-Data", operation: "remove" },
      ],
    },
    condition: {
      urlFilter: "*",
      resourceTypes: ["main_frame", "sub_frame", "xmlhttprequest", "script", "image", "other"],
    },
  },
];

// Security ruleset (Browsing Security threat warning redirect + subresource block)
const securityRules = [];
let secId = 4000;
const seenThreats = new Set();

for (const rawLine of threatsText.split(/\r?\n/)) {
  const line = rawLine.trim();
  if (!line || line.startsWith("#") || line.startsWith("!")) continue;
  const host = line.split("/")[0].trim().toLowerCase();
  if (!host.includes(".") || !isAscii(host) || seenThreats.has(host)) continue;
  seenThreats.add(host);
  if (secId + 1 >= 4999) break;

  securityRules.push({
    id: secId++,
    priority: 2,
    action: {
      type: "redirect",
      redirect: {
        extensionPath: "/blocked/blocked.html",
      },
    },
    condition: {
      urlFilter: `||${host}^`,
      resourceTypes: ["main_frame"],
    },
  });
  securityRules.push({
    id: secId++,
    priority: 1,
    action: { type: "block" },
    condition: {
      urlFilter: `||${host}^`,
      resourceTypes: DEFAULT_BLOCK_TYPES,
    },
  });
}

// Keep ruleset non-empty even if annoyances had few matching starter entries
if (annoyancesRules.length === 0) {
  annoyancesRules.push({
    id: 2000,
    priority: 1,
    action: { type: "block" },
    condition: {
      urlFilter: "||annoyance-placeholder.adgod.invalid^",
      resourceTypes: DEFAULT_BLOCK_TYPES,
    },
  });
}

fs.writeFileSync(path.join(outDir, "ads.json"), JSON.stringify(adsRules, null, 2));
fs.writeFileSync(path.join(outDir, "privacy.json"), JSON.stringify(privacyRules, null, 2));
fs.writeFileSync(path.join(outDir, "annoyances.json"), JSON.stringify(annoyancesRules, null, 2));
fs.writeFileSync(path.join(outDir, "stealth.json"), JSON.stringify(stealthRules, null, 2));
fs.writeFileSync(path.join(outDir, "security.json"), JSON.stringify(securityRules, null, 2));
fs.writeFileSync(
  path.join(outDir, "cosmetic_starter.json"),
  JSON.stringify({ globalSelectors, domainSelectors }, null, 2)
);

console.log(
  `Generated DNR rulesets: ads=${adsRules.length}, privacy=${privacyRules.length}, annoyances=${annoyancesRules.length}, stealth=${stealthRules.length}, security=${securityRules.length}, cosmetic=${globalSelectors.length}`
);
