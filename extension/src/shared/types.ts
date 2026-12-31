export type ThemeMode = "system" | "light" | "dark";
export type Language = "zh-CN" | "en-US";
export type DesktopIntegrationMode = "auto" | "standalone";

export interface DesktopIntegrationConfig {
  mode: DesktopIntegrationMode;
  bridgePort: number;
  autoSyncRules: boolean;
}

export interface DesktopStats24h {
  totalRequests?: number;
  totalBlocked: number;
  adsBlocked: number;
  trackersBlocked: number;
  threatsBlocked: number;
  dnsBlocked: number;
  bytesSaved: number;
}

export interface DesktopHourlyPoint {
  bucketHour: number;
  totalRequests: number;
  adsBlocked: number;
  trackersBlocked: number;
  threatsBlocked: number;
  dnsBlocked: number;
  bytesSaved: number;
}

export interface DesktopCompanyStatRow {
  company: string;
  category: string;
  totalRequests: number;
  blockedRequests: number;
  bytesSaved: number;
}

export interface DesktopAppStatRow {
  appName: string;
  appPath: string;
  totalRequests: number;
  blockedRequests: number;
  bytesSaved: number;
}

export interface DesktopDomainStatRow {
  domain: string;
  totalRequests: number;
  blockedRequests: number;
  bytesSaved: number;
}

export interface DesktopOverviewStats {
  totalRequests: number;
  adsBlocked: number;
  trackersBlocked: number;
  threatsBlocked: number;
  dnsBlocked: number;
  bytesSaved: number;
  timeline: DesktopHourlyPoint[];
}

export interface DesktopStatisticsBundle {
  range: string;
  overview: DesktopOverviewStats;
  companies: DesktopCompanyStatRow[];
  apps: DesktopAppStatRow[];
  domains: DesktopDomainStatRow[];
}

export interface DesktopBridgeState {
  connected: boolean;
  managingNetwork: boolean;
  lastCheckedMs: number;
  lastSyncMs: number | null;
  version: string | null;
  bridgePort: number;
  protectionEnabled: boolean;
  chainedUpstream: string | null;
  adBlockerEnabled: boolean;
  stealthEnabled: boolean;
  browsingSecurityEnabled: boolean;
  totalAdRules: number;
  totalDnsRules: number;
  userRulesCount: number;
  allowlistCount: number;
  siteAllowlisted: boolean;
  stats24h: DesktopStats24h | null;
}

export interface RulesetToggles {
  ads: boolean;
  privacy: boolean;
  annoyances: boolean;
  stealth: boolean;
  security: boolean;
}

export interface CustomSubscription {
  id: string;
  name: string;
  url: string;
  enabled: boolean;
  ruleCount: number;
  lastUpdated: string | null;
  lastError: string | null;
}

export interface UserRule {
  id: string;
  rule: string;
  enabled: boolean;
  comment?: string;
}

export interface UserScriptConfig {
  id: string;
  name: string;
  namespace: string;
  version: string;
  description: string;
  enabled: boolean;
  matches: string[];
  excludes: string[];
  runAt: "document_start" | "document_end" | "document_idle";
  code: string;
}

export interface StealthConfig {
  stripTrackingParams: boolean;
  trackingParams: string[];
  sendDntGpc: boolean;
  stripXClientData: boolean;
  hideThirdPartyReferer: boolean;
  spoofUserAgent: boolean;
  customUserAgent: string;
  blockWebrtc: boolean;
}

export interface ExtensionSettings {
  protectionEnabled: boolean;
  general: {
    theme: ThemeMode;
    language: Language;
    showBadge: boolean;
  };
  rulesets: RulesetToggles;
  subscriptions: CustomSubscription[];
  userRules: UserRule[];
  allowlist: string[];
  allowlistInverted: boolean;
  stealth: StealthConfig;
  desktop: DesktopIntegrationConfig;
  userScripts: UserScriptConfig[];
}

export interface FilteringLogEntry {
  id: string;
  timestampMs: number;
  tabId: number;
  url: string;
  domain: string;
  initiator: string;
  resourceType: string;
  action: "blocked" | "redirected" | "modified" | "threat";
  ruleId: number;
  rulesetId: string;
  company: string;
  category: string;
  bytesSaved: number;
}

export interface HourlyBucket {
  hour: number;
  ads: number;
  trackers: number;
  threats: number;
  bytesSaved: number;
}

export interface CompanyStat {
  company: string;
  category: string;
  blocked: number;
  bytesSaved: number;
}

export interface DomainStat {
  domain: string;
  blocked: number;
  bytesSaved: number;
}

export interface ExtensionStats {
  totalBlocked: number;
  adsBlocked: number;
  trackersBlocked: number;
  threatsBlocked: number;
  bytesSaved: number;
  hourly: HourlyBucket[];
  companies: Record<string, CompanyStat>;
  domains: Record<string, DomainStat>;
}

export interface TabStat {
  blocked: number;
  bytesSaved: number;
}

export interface SessionBypass {
  domain: string;
  ruleId: number;
  expiresAtMs: number;
}

export type RuntimeMessage =
  | { type: "GET_STATE"; tabId?: number; domain?: string }
  | { type: "TOGGLE_GLOBAL"; enabled: boolean }
  | { type: "TOGGLE_SITE"; domain: string; enabled: boolean }
  | { type: "UPDATE_SETTINGS"; settings: ExtensionSettings }
  | { type: "ADD_QUICK_RULE"; rule: string; comment?: string }
  | { type: "ADD_COSMETIC_RULE"; domain: string; selector: string }
  | { type: "UPDATE_SUBSCRIPTIONS" }
  | { type: "LAUNCH_PICKER"; tabId?: number }
  | { type: "GET_LOGS" }
  | { type: "CLEAR_LOGS" }
  | { type: "CLEAR_STATS" }
  | { type: "GET_DESKTOP_STATS"; range?: "24h" | "7d" | "30d" | "all" }
  | { type: "CLEAR_DESKTOP_STATS" }
  | { type: "BYPASS_THREAT"; domain: string; url?: string }
  | { type: "SYNC_USERSCRIPTS" }
  | { type: "CHECK_USERSCRIPTS_API" }
  | { type: "SYNC_WITH_DESKTOP" }
  | { type: "OPEN_DESKTOP_PAGE"; page?: string }
  | { type: "REFRESH_DESKTOP_STATUS"; domain?: string }
  | { type: "SHOW_TOAST"; text: string; kind?: "ok" | "err" | "info" }
  | { type: "GET_COSMETIC_STATE"; hostname: string }
  | { type: "TOGGLE_MODULE"; module: "stealth" | "security"; enabled: boolean }
  | { type: "REFRESH_COSMETIC" };

export const DEFAULT_TRACKING_PARAMS = [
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

export const DEFAULT_USER_SCRIPTS: UserScriptConfig[] = [
  {
    id: "clean-reader-demo",
    name: "AdGod 精简阅读样式增强",
    namespace: "https://adgod.local/userscripts",
    version: "1.0.0",
    description: "隐藏常见悬浮分享条、底部促销栏与邮件订阅遮罩弹窗",
    enabled: false,
    matches: ["http://*/*", "https://*/*"],
    excludes: [],
    runAt: "document_end",
    code: `// ==UserScript==
// @name         AdGod 精简阅读样式增强
// @namespace    https://adgod.local/userscripts
// @version      1.0.0
// @description  隐藏常见悬浮分享条、底部促销栏与邮件订阅遮罩弹窗
// @match        *://*/*
// @run-at       document-end
// ==/UserScript==

(function () {
  'use strict';
  const style = document.createElement('style');
  style.id = 'adgod-ext-clean-reader';
  style.textContent = '.floating-share-bar, .sticky-promo-footer, .newsletter-popup-overlay { display: none !important; }';
  (document.head || document.documentElement).appendChild(style);
})();
`,
  },
];

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let val = bytes;
  let i = 0;
  while (val >= 1024 && i < units.length - 1) {
    val /= 1024;
    i++;
  }
  return i === 0 ? `${Math.round(val)} B` : `${val.toFixed(1)} ${units[i]}`;
}

export function formatNumber(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 10_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toLocaleString();
}
