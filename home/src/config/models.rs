use serde::{Deserialize, Serialize};

pub const APP_NAME: &str = "AdGod Home";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HomeConfig {
    pub schema_version: u32,
    pub initialized: bool,
    pub http: HttpConfig,
    pub dns: DnsConfig,
    pub filtering: FilteringConfig,
    pub clients: ClientsConfig,
    pub tls: TlsConfig,
    pub querylog: QueryLogConfig,
    pub statistics: StatisticsConfig,
    pub auth: AuthConfig,
    pub ui: UiConfig,
    pub webdav: WebDavConfig,
}

impl Default for HomeConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            initialized: false,
            http: HttpConfig::default(),
            dns: DnsConfig::default(),
            filtering: FilteringConfig::default(),
            clients: ClientsConfig::default(),
            tls: TlsConfig::default(),
            querylog: QueryLogConfig::default(),
            statistics: StatisticsConfig::default(),
            auth: AuthConfig::default(),
            ui: UiConfig::default(),
            webdav: WebDavConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HttpConfig {
    pub address: String,
    pub session_ttl_hours: u64,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            address: "0.0.0.0:3000".to_string(),
            session_ttl_hours: 168,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BlockingMode {
    Default,
    Nxdomain,
    NullIp,
    CustomIp,
}

impl Default for BlockingMode {
    fn default() -> Self {
        BlockingMode::Default
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UpstreamMode {
    LoadBalance,
    Parallel,
    FastestAddr,
}

impl Default for UpstreamMode {
    fn default() -> Self {
        UpstreamMode::LoadBalance
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DnsConfig {
    pub bind_hosts: Vec<String>,
    pub port: u16,
    pub ratelimit: u32,
    pub ratelimit_whitelist: Vec<String>,
    pub refuse_any: bool,
    pub enable_dnssec: bool,
    pub disable_ipv6: bool,
    pub blocking_mode: BlockingMode,
    pub blocking_ipv4: String,
    pub blocking_ipv6: String,
    pub blocked_response_ttl: u32,
    pub upstream_dns: Vec<String>,
    pub upstream_mode: UpstreamMode,
    pub bootstrap_dns: Vec<String>,
    pub fallback_dns: Vec<String>,
    pub upstream_proxy: String,
    pub upstream_timeout_secs: u64,
    pub cache_enabled: bool,
    pub cache_size: usize,
    pub cache_ttl_min: u32,
    pub cache_ttl_max: u32,
    pub cache_optimistic: bool,
    pub edns_client_subnet_enabled: bool,
    pub edns_client_subnet_custom_ip: String,
    pub use_private_ptr_resolvers: bool,
    pub local_ptr_upstreams: Vec<String>,
}

impl Default for DnsConfig {
    fn default() -> Self {
        Self {
            bind_hosts: vec!["0.0.0.0".to_string()],
            port: 53,
            ratelimit: 20,
            ratelimit_whitelist: Vec::new(),
            refuse_any: true,
            enable_dnssec: false,
            disable_ipv6: false,
            blocking_mode: BlockingMode::Default,
            blocking_ipv4: String::new(),
            blocking_ipv6: String::new(),
            blocked_response_ttl: 10,
            upstream_dns: vec![
                "https://dns.alidns.com/dns-query".to_string(),
                "https://doh.pub/dns-query".to_string(),
            ],
            upstream_mode: UpstreamMode::LoadBalance,
            bootstrap_dns: vec![
                "223.5.5.5".to_string(),
                "119.29.29.29".to_string(),
                "1.1.1.1".to_string(),
                "8.8.8.8".to_string(),
            ],
            fallback_dns: vec!["223.6.6.6".to_string(), "119.29.29.29".to_string()],
            upstream_proxy: String::new(),
            upstream_timeout_secs: 5,
            cache_enabled: true,
            cache_size: 4096,
            cache_ttl_min: 0,
            cache_ttl_max: 86400,
            cache_optimistic: true,
            edns_client_subnet_enabled: false,
            edns_client_subnet_custom_ip: String::new(),
            use_private_ptr_resolvers: true,
            local_ptr_upstreams: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FilterListEntry {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub builtin: bool,
    pub rules_count: usize,
    pub last_updated: Option<String>,
    pub last_error: Option<String>,
    pub etag: Option<String>,
}

impl Default for FilterListEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            url: String::new(),
            enabled: true,
            builtin: false,
            rules_count: 0,
            last_updated: None,
            last_error: None,
            etag: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DnsRewrite {
    pub domain: String,
    pub answer: String,
    pub enabled: bool,
}

impl Default for DnsRewrite {
    fn default() -> Self {
        Self {
            domain: String::new(),
            answer: String::new(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SafeSearchConfig {
    pub enabled: bool,
    pub bing: bool,
    pub duckduckgo: bool,
    pub ecosia: bool,
    pub google: bool,
    pub pixabay: bool,
    pub yandex: bool,
    pub youtube: bool,
}

impl Default for SafeSearchConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            bing: true,
            duckduckgo: true,
            ecosia: true,
            google: true,
            pixabay: true,
            yandex: true,
            youtube: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FilteringConfig {
    pub protection_enabled: bool,
    pub filtering_enabled: bool,
    pub filters: Vec<FilterListEntry>,
    pub whitelist_filters: Vec<FilterListEntry>,
    pub user_rules: Vec<String>,
    #[serde(default)]
    pub synced_allowlist: Vec<String>,
    pub rewrites: Vec<DnsRewrite>,
    pub safe_browsing_enabled: bool,
    pub parental_enabled: bool,
    pub safe_search: SafeSearchConfig,
    pub blocked_services: Vec<String>,
    pub filter_update_interval_hours: u32,
}

impl Default for FilteringConfig {
    fn default() -> Self {
        Self {
            protection_enabled: true,
            filtering_enabled: true,
            filters: vec![
                FilterListEntry {
                    id: "builtin-dns".to_string(),
                    name: "AdGod 内置 DNS 拦截列表".to_string(),
                    url: "builtin://starter_dns_filters.txt".to_string(),
                    enabled: true,
                    builtin: true,
                    rules_count: 0,
                    last_updated: Some("内置".to_string()),
                    last_error: None,
                    etag: None,
                },
                FilterListEntry {
                    id: "adguard-dns-filter".to_string(),
                    name: "AdGuard DNS filter".to_string(),
                    url: "https://adguardteam.github.io/AdGuardSDNSFilter/Filters/filter.txt"
                        .to_string(),
                    enabled: false,
                    builtin: false,
                    rules_count: 0,
                    last_updated: None,
                    last_error: None,
                    etag: None,
                },
                FilterListEntry {
                    id: "anti-ad".to_string(),
                    name: "anti-AD (中文推荐)".to_string(),
                    url: "https://anti-ad.net/adguard.txt".to_string(),
                    enabled: false,
                    builtin: false,
                    rules_count: 0,
                    last_updated: None,
                    last_error: None,
                    etag: None,
                },
                FilterListEntry {
                    id: "oisd-small".to_string(),
                    name: "OISD Small".to_string(),
                    url: "https://small.oisd.nl/".to_string(),
                    enabled: false,
                    builtin: false,
                    rules_count: 0,
                    last_updated: None,
                    last_error: None,
                    etag: None,
                },
            ],
            whitelist_filters: Vec::new(),
            user_rules: Vec::new(),
            synced_allowlist: Vec::new(),
            rewrites: Vec::new(),
            safe_browsing_enabled: true,
            parental_enabled: false,
            safe_search: SafeSearchConfig::default(),
            blocked_services: Vec::new(),
            filter_update_interval_hours: 24,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistentClient {
    pub name: String,
    pub ids: Vec<String>, // IP, CIDR, MAC (aa:bb:cc:dd:ee:ff), or ClientID
    pub tags: Vec<String>,
    pub use_global_settings: bool,
    pub filtering_enabled: bool,
    pub safe_browsing_enabled: bool,
    pub parental_enabled: bool,
    pub safe_search: SafeSearchConfig,
    pub use_global_blocked_services: bool,
    pub blocked_services: Vec<String>,
    pub upstreams: Vec<String>,
    pub ignore_querylog: bool,
    pub ignore_statistics: bool,
}

impl Default for PersistentClient {
    fn default() -> Self {
        Self {
            name: String::new(),
            ids: Vec::new(),
            tags: Vec::new(),
            use_global_settings: true,
            filtering_enabled: true,
            safe_browsing_enabled: true,
            parental_enabled: false,
            safe_search: SafeSearchConfig::default(),
            use_global_blocked_services: true,
            blocked_services: Vec::new(),
            upstreams: Vec::new(),
            ignore_querylog: false,
            ignore_statistics: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ClientsConfig {
    pub persistent: Vec<PersistentClient>,
    pub allowed_clients: Vec<String>,
    pub disallowed_clients: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TlsConfig {
    pub enabled: bool,
    pub server_name: String,
    pub force_https: bool,
    pub port_https: u16,
    pub port_dns_over_tls: u16,
    pub port_dns_over_quic: u16,
    pub allow_unencrypted_doh: bool,
    pub certificate_chain: String,
    pub private_key: String,
    pub certificate_path: String,
    pub private_key_path: String,
}

impl Default for TlsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            server_name: String::new(),
            force_https: false,
            port_https: 443,
            port_dns_over_tls: 853,
            port_dns_over_quic: 853,
            allow_unencrypted_doh: true,
            certificate_chain: String::new(),
            private_key: String::new(),
            certificate_path: String::new(),
            private_key_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct QueryLogConfig {
    pub enabled: bool,
    pub interval_hours: u64,
    pub size_memory: usize,
    pub anonymize_client_ip: bool,
    pub ignored: Vec<String>,
}

impl Default for QueryLogConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_hours: 24 * 7,
            size_memory: 2000,
            anonymize_client_ip: false,
            ignored: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StatisticsConfig {
    pub enabled: bool,
    pub interval_days: u64,
    pub ignored: Vec<String>,
}

impl Default for StatisticsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_days: 30,
            ignored: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub name: String,
    pub password_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiToken {
    pub id: String,
    pub name: String,
    pub token_hash: String,
    pub prefix: String,
    pub read_only: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AuthConfig {
    pub users: Vec<AuthUser>,
    pub api_tokens: Vec<ApiToken>,
    pub lan_info_public: bool,
    pub lan_stats_public: bool,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            users: Vec::new(),
            api_tokens: Vec::new(),
            lan_info_public: true,
            lan_stats_public: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub language: String,
    pub theme: String,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            language: "zh-CN".to_string(),
            theme: "system".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct WebDavSyncScope {
    pub subscriptions: bool,
    pub user_rules: bool,
    pub allowlist: bool,
    pub dns_filters: bool,
    pub dns_user_rules: bool,
    pub dns_upstreams: bool,
    pub stealth: bool,
}

impl Default for WebDavSyncScope {
    fn default() -> Self {
        Self {
            subscriptions: true,
            user_rules: true,
            allowlist: true,
            dns_filters: true,
            dns_user_rules: true,
            dns_upstreams: false,
            stealth: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct WebDavConfig {
    pub enabled: bool,
    pub server_url: String,
    pub username: String,
    pub password: String,
    pub remote_dir: String,
    pub allow_insecure_tls: bool,
    pub encryption_password: String,
    pub auto_backup_enabled: bool,
    pub auto_backup_interval_hours: u32,
    pub max_remote_backups: usize,
    pub last_backup_at: Option<String>,
    pub last_backup_status: Option<String>,
    pub last_backup_error: Option<String>,
    pub sync_enabled: bool,
    pub sync_interval_minutes: u32,
    pub sync_device_id: String,
    pub sync_scope: WebDavSyncScope,
    pub last_sync_at: Option<String>,
    pub last_sync_status: Option<String>,
    pub last_sync_error: Option<String>,
    pub last_sync_revision: u64,
    pub last_sync_etag: Option<String>,
}

impl Default for WebDavConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            server_url: String::new(),
            username: String::new(),
            password: String::new(),
            remote_dir: "/AdGod".to_string(),
            allow_insecure_tls: false,
            encryption_password: String::new(),
            auto_backup_enabled: false,
            auto_backup_interval_hours: 24,
            max_remote_backups: 10,
            last_backup_at: None,
            last_backup_status: None,
            last_backup_error: None,
            sync_enabled: false,
            sync_interval_minutes: 15,
            sync_device_id: String::new(),
            sync_scope: WebDavSyncScope::default(),
            last_sync_at: None,
            last_sync_status: None,
            last_sync_error: None,
            last_sync_revision: 0,
            last_sync_etag: None,
        }
    }
}
