export type ThemeMode = "system" | "light" | "dark";
export type FilterCategory = "ads" | "privacy" | "annoyances" | "social" | "regional" | "custom";
export type DnsProtocol = "doh" | "dot" | "udp";
export type DnsBlockingMode = "zeroIp" | "nxDomain";
export type LogStatus = "allowed" | "blocked" | "modified" | "bypassed" | "threat";
export type OutboundMode = "autoChain" | "global" | "rules" | "direct";
export type OutboundProtocol = "http" | "https" | "socks5";
export type PageId =
  | "home"
  | "protection"
  | "statistics"
  | "apps"
  | "filtering-log"
  | "ad-blocker"
  | "stealth"
  | "dns"
  | "proxy"
  | "browsing-security"
  | "extensions"
  | "settings";

export interface GeneralSettings {
  theme: ThemeMode;
  language: string;
  autostart: boolean;
  closeToTray: boolean;
  autoUpdateFiltersHours: number;
  startMinimized: boolean;
}

export interface FilterSubscription {
  id: string;
  name: string;
  description: string;
  category: FilterCategory;
  url: string;
  enabled: boolean;
  builtin: boolean;
  ruleCount: number;
  lastUpdated: string | null;
  lastError: string | null;
}

export interface UserRuleEntry {
  id: string;
  rule: string;
  enabled: boolean;
  comment: string | null;
}

export interface AdBlockerSettings {
  enabled: boolean;
  subscriptions: FilterSubscription[];
  userRules: UserRuleEntry[];
  allowlist: string[];
  allowlistInverted: boolean;
}

export interface StealthSettings {
  enabled: boolean;
  blockTrackers: boolean;
  stripTrackingParams: boolean;
  trackingParams: string[];
  hideSearchQueries: boolean;
  sendDnt: boolean;
  hideReferer: boolean;
  spoofUserAgent: boolean;
  customUserAgent: string;
  stripXClientData: boolean;
  selfDestructThirdPartyCookies: boolean;
  thirdPartyCookieTtlMinutes: number;
  blockWebrtc: boolean;
}

export interface DnsServerPreset {
  id: string;
  name: string;
  provider: string;
  description: string;
  protocol: DnsProtocol;
  endpoint: string;
  bootstrapIp: string | null;
  custom: boolean;
  lastLatencyMs: number | null;
}

export interface DnsFilterList {
  id: string;
  name: string;
  url: string;
  enabled: boolean;
  builtin: boolean;
  ruleCount: number;
  lastUpdated: string | null;
}

export interface DnsSettings {
  enabled: boolean;
  listenPort: number;
  systemDnsPort53: boolean;
  selectedServerId: string;
  servers: DnsServerPreset[];
  blockingMode: DnsBlockingMode;
  dnsFilters: DnsFilterList[];
  dnsUserRules: string[];
  cacheEnabled: boolean;
  cacheSize: number;
}

export interface BrowsingSecuritySettings {
  enabled: boolean;
  notifyOnBlock: boolean;
  threatListUrl: string;
  lastUpdated: string | null;
  threatCount: number;
}

export interface NetworkSettings {
  proxyHost: string;
  proxyPort: number;
  manageSystemProxy: boolean;
  httpsFiltering: boolean;
  httpsExclusions: string[];
  bypassPinnedCerts: boolean;
  httpsBrowsersOnly: boolean;
  useBuiltinHttpsExclusions: boolean;
}

export interface ManagedApp {
  exeName: string;
  exePath: string;
  displayName: string;
  filterTraffic: boolean;
  filterHttps: boolean;
  lastSeenMs: number;
  requestsCount: number;
  blockedCount: number;
}

export interface UserScriptItem {
  id: string;
  name: string;
  namespace: string;
  version: string;
  description: string;
  enabled: boolean;
  matches: string[];
  excludes: string[];
  runAt: string;
  sourceUrl: string | null;
  code: string;
}

export interface OutboundProxyProfile {
  id: string;
  name: string;
  protocol: OutboundProtocol;
  host: string;
  port: number;
  username: string | null;
  password: string | null;
  lastLatencyMs: number | null;
  lastError: string | null;
}

export interface ProxySubscription {
  id: string;
  name: string;
  url: string | null;
  nodeCount: number;
  lastUpdated: string | null;
  lastError: string | null;
  uploadBytes: number | null;
  downloadBytes: number | null;
  totalBytes: number | null;
  expireTs: number | null;
  enabled: boolean;
  userAgent: string | null;
  formatHint: string | null;
}

export interface ProxyNode {
  id: string;
  subscriptionId: string | null;
  name: string;
  protocol: string;
  server: string;
  port: number;
  region: string;
  username: string | null;
  password: string | null;
  rawClashConfig: Record<string, unknown> | null;
  latencyMs: number | null;
  lastError: string | null;
}

export interface ProxyGroup {
  name: string;
  groupType: string;
  selected: string;
  all: string[];
  subscriptionId: string | null;
}

export interface ClashApiConfig {
  enabled: boolean;
  controllerUrl: string;
  secret: string;
  proxyPort: number | null;
}

export interface ManagedCoreConfig {
  enabled: boolean;
  binaryPath: string;
  mixedPort: number;
  controllerPort: number;
}

export interface ManagedCoreStatus {
  running: boolean;
  pid: number | null;
  binaryFound: boolean;
  binaryPath: string;
  version: string | null;
  mixedPort: number;
  controllerUrl: string;
  lastError: string | null;
}

export interface ClashProxyItem {
  name: string;
  proxyType: string;
  now: string | null;
  all: string[];
  udp: boolean;
  delayMs: number | null;
  region: string;
}

export interface ClashSyncSnapshot {
  connected: boolean;
  controllerUrl: string;
  version: string | null;
  mode: string;
  mixedPort: number | null;
  groups: ClashProxyItem[];
  nodes: ClashProxyItem[];
}

export interface NodeLatencyResult {
  key: string;
  latencyMs: number | null;
  error: string | null;
}

export interface OutboundProxySettings {
  enabled: boolean;
  mode: OutboundMode;
  selectedProfileId: string | null;
  profiles: OutboundProxyProfile[];
  autoDetectedProxy: string | null;
  bypassLan: boolean;
  bypassChinaCn: boolean;
  directDomains: string[];
  proxyDomains: string[];
  fallbackToDirect: boolean;
  proxyInternalTraffic: boolean;
  subscriptions: ProxySubscription[];
  nodes: ProxyNode[];
  groups: ProxyGroup[];
  selectedNodeId: string | null;
  selectedGroupName: string | null;
  clashApi: ClashApiConfig;
  managedCore: ManagedCoreConfig;
}

export interface AppSettings {
  protectionEnabled: boolean;
  general: GeneralSettings;
  adBlocker: AdBlockerSettings;
  stealth: StealthSettings;
  dns: DnsSettings;
  browsingSecurity: BrowsingSecuritySettings;
  network: NetworkSettings;
  outboundProxy: OutboundProxySettings;
  apps: ManagedApp[];
  extensions: UserScriptItem[];
}

export interface CertStatus {
  exists: boolean;
  installed: boolean;
  firefoxRootsEnabled: boolean;
  commonName: string;
  certPath: string;
  fingerprint: string;
}

export interface DnsCacheStats {
  entries: number;
  hits: number;
  misses: number;
  hitRate: number;
}

export interface HourlyPoint {
  bucketHour: number;
  totalRequests: number;
  adsBlocked: number;
  trackersBlocked: number;
  threatsBlocked: number;
  dnsBlocked: number;
  bytesSaved: number;
}

export interface CompanyStatRow {
  company: string;
  category: string;
  totalRequests: number;
  blockedRequests: number;
  bytesSaved: number;
}

export interface AppStatRow {
  appName: string;
  appPath: string;
  totalRequests: number;
  blockedRequests: number;
  bytesSaved: number;
}

export interface DomainStatRow {
  domain: string;
  totalRequests: number;
  blockedRequests: number;
  bytesSaved: number;
}

export interface OverviewStats {
  totalRequests: number;
  adsBlocked: number;
  trackersBlocked: number;
  threatsBlocked: number;
  dnsBlocked: number;
  bytesSaved: number;
  timeline: HourlyPoint[];
}

export interface StatisticsBundle {
  range: string;
  overview: OverviewStats;
  companies: CompanyStatRow[];
  apps: AppStatRow[];
  domains: DomainStatRow[];
}

export interface DashboardSnapshot {
  settings: AppSettings;
  certStatus: CertStatus;
  activeSystemProxy: string | null;
  coreStatus: ManagedCoreStatus;
  engineLoading: boolean;
  totalAdRules: number;
  totalDnsRules: number;
  dnsCache: DnsCacheStats;
  stats24h: StatisticsBundle;
  isElevated: boolean;
  dataDir: string;
  pinnedHosts: string[];
}

export interface FilterLogEvent {
  id: string;
  timestampMs: number;
  protocol: string;
  method: string;
  url: string;
  domain: string;
  requestType: string;
  status: LogStatus;
  statusCode: number | null;
  appName: string;
  company: string;
  category: string;
  rule: string | null;
  filterList: string | null;
  stealthActions: string[];
  bytesSaved: number;
  durationMs: number;
}

export interface TempBypassEntry {
  domain: string;
  expiresAtMs: number;
}

export interface DnsStatusSnapshot {
  ruleCount: number;
  cache: DnsCacheStats;
  isElevated: boolean;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let val = bytes;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx += 1;
  }
  return idx === 0 ? `${Math.round(val)} B` : `${val.toFixed(1)} ${units[idx]}`;
}

export function formatNumber(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 10_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toLocaleString();
}
