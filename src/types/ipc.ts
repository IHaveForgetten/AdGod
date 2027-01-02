export type ThemeMode = "system" | "light" | "dark";
export type FilterCategory = "ads" | "privacy" | "annoyances" | "social" | "regional" | "custom";
export type DnsProtocol = "doh" | "dot" | "udp";
export type DnsBlockingMode = "zeroIp" | "nxDomain";
export type LogStatus = "allowed" | "blocked" | "modified" | "bypassed" | "threat";
export type PageId =
  | "home"
  | "protection"
  | "statistics"
  | "apps"
  | "filtering-log"
  | "ad-blocker"
  | "stealth"
  | "dns"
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
  lightweightMode: boolean;
  releaseDelaySeconds: number;
  onboardingCompleted: boolean;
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
  allowInsecureTls?: boolean;
}

export interface AdGodHomeDnsAddresses {
  udp: string;
  tcp: string;
  doh: string | null;
  dot: string | null;
  doq: string | null;
}

export interface AdGodHomeProbeResult {
  endpointUrl: string;
  name: string;
  version: string;
  initialized: boolean;
  protectionEnabled: boolean;
  dnsAddresses: AdGodHomeDnsAddresses;
  authRequiredForStats: boolean;
  doqSupported: boolean;
}

export interface HomeImportProfile {
  sourceFormat: "deepLink" | "profileJson" | string;
  protocolVersion: number;
  name: string;
  host: string | null;
  apiUrl: string | null;
  requestedProtocol: string;
  effectiveProtocol: DnsProtocol;
  protocolFallbackReason: string | null;
  dohUrl: string | null;
  dotUrl: string | null;
  doqUrl: string | null;
  udpAddr: string | null;
  clientId: string;
  allowInsecureTls: boolean;
  apiToken: string | null;
  hasToken: boolean;
  syncConfig: boolean;
  target: string | null;
  version: string | null;
  resolvedEndpoint: string;
  rawPayload: string;
}

export interface ApplyHomeImportRequest {
  name: string;
  host: string | null;
  apiUrl: string | null;
  protocol: DnsProtocol;
  dohUrl: string | null;
  dotUrl: string | null;
  udpAddr: string | null;
  clientId: string;
  allowInsecureTls: boolean;
  apiToken: string | null;
  syncConfig: boolean;
  version: string | null;
}

export interface PortableConfigImportSummary {
  subscriptionsAdded: number;
  userRulesAdded: number;
  allowlistAdded: number;
  dnsUpstreamsAdded: number;
  dnsUpstreamsSkipped: number;
  dnsFiltersAdded: number;
  dnsUserRulesAdded: number;
  stealthUpdated: boolean;
}

export interface ApplyHomeImportResult {
  dashboard: DashboardSnapshot;
  syncedConfig: boolean;
  syncSummary: PortableConfigImportSummary | null;
  syncError: string | null;
}

export interface PortableConfigImportResult {
  dashboard: DashboardSnapshot;
  summary: PortableConfigImportSummary;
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

export type CaptureMode = "systemProxy" | "winDivert";

export interface NetworkSettings {
  proxyHost: string;
  proxyPort: number;
  bridgePort: number;
  manageSystemProxy: boolean;
  httpsFiltering: boolean;
  httpsExclusions: string[];
  bypassPinnedCerts: boolean;
  httpsBrowsersOnly: boolean;
  useBuiltinHttpsExclusions: boolean;
  captureMode: CaptureMode;
  windivertBlockQuic: boolean;
  windivertRedirectTcp: boolean;
  transparentHttpPort: number;
  transparentHttpsPort: number;
}

export interface WinDivertStatus {
  running: boolean;
  driverPresent: boolean;
  driverPath: string | null;
  isElevated: boolean;
  quicDropped: number;
  tcpRedirected: number;
  proxyPortIntercepted: number | null;
  proxyRedirected: number;
  lastError: string | null;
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

export interface OutboundProxySettings {
  autoChain: boolean;
  manualProxy: string;
  autoDetectedProxy: string | null;
  bypassLan: boolean;
  fallbackToDirect: boolean;
  proxyInternalTraffic: boolean;
}

export interface WebDavSyncScope {
  subscriptions: boolean;
  userRules: boolean;
  allowlist: boolean;
  dnsFilters: boolean;
  dnsUserRules: boolean;
  dnsUpstreams: boolean;
  stealth: boolean;
}

export interface WebDavSettings {
  enabled: boolean;
  serverUrl: string;
  username: string;
  password: string;
  remoteDir: string;
  allowInsecureTls: boolean;
  encryptionPassword: string;
  autoBackupEnabled: boolean;
  autoBackupIntervalHours: number;
  maxRemoteBackups: number;
  lastBackupAt: string | null;
  lastBackupStatus: string | null;
  lastBackupError: string | null;
  syncEnabled: boolean;
  syncIntervalMinutes: number;
  syncDeviceId: string;
  syncScope: WebDavSyncScope;
  lastSyncAt: string | null;
  lastSyncStatus: string | null;
  lastSyncError: string | null;
  lastSyncRevision: number;
  lastSyncEtag: string | null;
}

export interface WebDavSyncResult {
  ok: boolean;
  revision: number;
  encrypted: boolean;
  uploaded: boolean;
  appliedLocal: boolean;
  pulledChanges: number;
  pushedChanges: number;
  tombstonesPruned: number;
  syncedAt: string;
  remoteFileName: string;
  needsPassword: boolean;
  error: string | null;
}

export interface WebDavTestResult {
  ok: boolean;
  remoteDir: string;
  existingBackups: number;
  message: string;
}

export interface WebDavBackupEntry {
  fileName: string;
  sourceApp: "desktop" | "macos" | "android" | "ios" | "home" | string;
  encrypted: boolean;
  sizeBytes: number;
  lastModified: string | null;
}

export interface WebDavBackupResult {
  fileName: string;
  encrypted: boolean;
  sizeBytes: number;
  deletedOldCount: number;
  uploadedAt: string;
  retentionWarning: string | null;
  dashboard: DashboardSnapshot;
}

export interface WebDavRestoreResult {
  fileName: string;
  sourceApp: string;
  encrypted: boolean;
  summary: PortableConfigImportSummary;
  desktopSectionApplied: boolean;
  dashboard: DashboardSnapshot;
}

export interface WebDavDeleteResult {
  fileName: string;
  deleted: boolean;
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
  webdav: WebDavSettings;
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

export interface ConnectedExtensionInfo {
  clientId: string;
  browser: string;
  version: string;
  mode: string;
  lastSeenMs: number;
}

export interface ExtensionIntegrationInfo {
  bridgeRunning: boolean;
  bridgePort: number;
  chromeExtPath: string;
  chromeExtExists: boolean;
  firefoxXpiPath: string;
  firefoxXpiExists: boolean;
  connectedClients: ConnectedExtensionInfo[];
}

export interface DashboardSnapshot {
  platform: string;
  settings: AppSettings;
  certStatus: CertStatus;
  activeSystemProxy: string | null;
  chainedUpstream: string | null;
  extensionIntegration: ExtensionIntegrationInfo;
  windivertStatus: WinDivertStatus;
  engineLoading: boolean;
  totalAdRules: number;
  totalDnsRules: number;
  dnsCache: DnsCacheStats;
  stats24h: StatisticsBundle;
  isElevated: boolean;
  autostartElevated: boolean;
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
  requestHeaders?: [string, string][];
  responseHeaders?: [string, string][];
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
