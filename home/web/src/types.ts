export interface AuthState {
  initialized: boolean;
  authenticated: boolean;
  name?: string;
  isAdmin?: boolean;
  language: string;
  theme: string;
  version: string;
  appName?: string;
}

export interface CacheStats {
  enabled: boolean;
  size: number;
  entries: number;
  hits: number;
  misses: number;
  optimisticHits: number;
  hitRate: number;
}

export interface ServerStatus {
  name: string;
  version: string;
  running: boolean;
  protectionEnabled: boolean;
  filteringEnabled: boolean;
  safeBrowsingEnabled: boolean;
  parentalEnabled: boolean;
  safeSearchEnabled: boolean;
  dnsAddresses: string[];
  dnsPort: number;
  httpAddress: string;
  localIps: string[];
  language: string;
  theme: string;
  rulesCount: number;
  cache: CacheStats;
  tlsEnabled: boolean;
  tlsServerName?: string;
  tlsSelfSigned?: boolean;
  doqSupported: boolean;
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

export interface ClientStatRow {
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

export interface StatisticsBundle {
  range: string;
  avgProcessingMs: number;
  overview: {
    totalRequests: number;
    adsBlocked: number;
    trackersBlocked: number;
    threatsBlocked: number;
    dnsBlocked: number;
    bytesSaved: number;
    timeline: HourlyPoint[];
  };
  companies: CompanyStatRow[];
  clients: ClientStatRow[];
  domains: DomainStatRow[];
  topQueriedDomains: DomainStatRow[];
  topBlockedDomains: DomainStatRow[];
}

export interface QueryLogEntry {
  time: string;
  client: string;
  clientName?: string | null;
  clientId?: string | null;
  clientProto: string;
  domain: string;
  qtype: string;
  status: string;
  reason: string;
  rule?: string | null;
  filterId?: string | null;
  upstream?: string | null;
  cached: boolean;
  answer: string[];
  elapsedMs: number;
  company: string;
  category: string;
}

export interface FilterListEntry {
  id: string;
  name: string;
  url: string;
  enabled: boolean;
  builtin: boolean;
  rules_count: number;
  last_updated?: string | null;
  last_error?: string | null;
}

export interface DnsRewrite {
  domain: string;
  answer: string;
  enabled: boolean;
}

export interface SafeSearchConfig {
  enabled: boolean;
  bing: boolean;
  duckduckgo: boolean;
  ecosia: boolean;
  google: boolean;
  pixabay: boolean;
  yandex: boolean;
  youtube: boolean;
}

export interface ServiceDef {
  id: string;
  name: string;
  category: string;
  domains: string[];
}

export interface PersistentClient {
  name: string;
  ids: string[];
  tags: string[];
  use_global_settings: boolean;
  filtering_enabled: boolean;
  safe_browsing_enabled: boolean;
  parental_enabled: boolean;
  safe_search: SafeSearchConfig;
  use_global_blocked_services: boolean;
  blocked_services: string[];
  upstreams: string[];
  ignore_querylog: boolean;
  ignore_statistics: boolean;
}

export interface RuntimeClientInfo {
  ip: string;
  mac?: string | null;
  clientId?: string | null;
  name: string;
  source: string;
  queries: number;
  blocked: number;
  lastSeenMs: number;
}
