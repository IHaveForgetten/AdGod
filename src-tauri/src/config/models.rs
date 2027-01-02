use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        ThemeMode::System
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GeneralSettings {
    pub theme: ThemeMode,
    pub language: String,
    pub autostart: bool,
    pub close_to_tray: bool,
    pub auto_update_filters_hours: u32,
    pub start_minimized: bool,
    #[serde(default = "default_true")]
    pub lightweight_mode: bool,
    #[serde(default = "default_release_delay")]
    pub release_delay_seconds: u32,
    #[serde(default)]
    pub onboarding_completed: bool,
}

fn default_release_delay() -> u32 {
    30
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            language: "zh-CN".to_string(),
            autostart: false,
            close_to_tray: true,
            auto_update_filters_hours: 12,
            start_minimized: false,
            lightweight_mode: true,
            release_delay_seconds: default_release_delay(),
            onboarding_completed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FilterCategory {
    Ads,
    Privacy,
    Annoyances,
    Social,
    Regional,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterSubscription {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: FilterCategory,
    pub url: String,
    pub enabled: bool,
    pub builtin: bool,
    pub rule_count: usize,
    pub last_updated: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRuleEntry {
    pub id: String,
    pub rule: String,
    pub enabled: bool,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdBlockerSettings {
    pub enabled: bool,
    pub subscriptions: Vec<FilterSubscription>,
    pub user_rules: Vec<UserRuleEntry>,
    pub allowlist: Vec<String>,
    pub allowlist_inverted: bool,
}

impl Default for AdBlockerSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            subscriptions: vec![
                FilterSubscription {
                    id: "builtin-starter".into(),
                    name: "AdGod 内置基础规则".into(),
                    description: "开箱即用的国内外广告、追踪器、公告弹窗与元素隐藏规则集（离线可用）".into(),
                    category: FilterCategory::Ads,
                    url: "builtin://starter_filters.txt".into(),
                    enabled: true,
                    builtin: true,
                    rule_count: 0,
                    last_updated: Some("内置".into()),
                    last_error: None,
                },
                FilterSubscription {
                    id: "adguard-base".into(),
                    name: "AdGuard 基础过滤器".into(),
                    description: "AdGuard Base Filter：配合 EasyList 全面拦截全球网页广告".into(),
                    category: FilterCategory::Ads,
                    url: "https://filters.adtidy.org/extension/chromium/filters/2.txt".into(),
                    enabled: true,
                    builtin: false,
                    rule_count: 0,
                    last_updated: None,
                    last_error: None,
                },
                FilterSubscription {
                    id: "adguard-chinese".into(),
                    name: "AdGuard 中文过滤器".into(),
                    description: "AdGuard Chinese Filter：针对中文主流网站的专属广告拦截规则".into(),
                    category: FilterCategory::Regional,
                    url: "https://filters.adtidy.org/extension/chromium/filters/224.txt".into(),
                    enabled: true,
                    builtin: false,
                    rule_count: 0,
                    last_updated: None,
                    last_error: None,
                },
                FilterSubscription {
                    id: "adguard-tracking".into(),
                    name: "AdGuard 跟踪保护过滤器".into(),
                    description: "拦截统计分析、用户行为追踪器与广告画像脚本".into(),
                    category: FilterCategory::Privacy,
                    url: "https://filters.adtidy.org/extension/chromium/filters/3.txt".into(),
                    enabled: true,
                    builtin: false,
                    rule_count: 0,
                    last_updated: None,
                    last_error: None,
                },
                FilterSubscription {
                    id: "adguard-annoyances".into(),
                    name: "AdGuard 烦人元素过滤器".into(),
                    description: "隐藏 Cookie 提示横幅、浮窗挂件、App 下载引导等页面干扰元素".into(),
                    category: FilterCategory::Annoyances,
                    url: "https://filters.adtidy.org/extension/chromium/filters/14.txt".into(),
                    enabled: false,
                    builtin: false,
                    rule_count: 0,
                    last_updated: None,
                    last_error: None,
                },
                FilterSubscription {
                    id: "adguard-social".into(),
                    name: "AdGuard 社交媒体过滤器".into(),
                    description: "屏蔽各类“点赞/分享/关注”社交插件及其跨站追踪脚本".into(),
                    category: FilterCategory::Social,
                    url: "https://filters.adtidy.org/extension/chromium/filters/4.txt".into(),
                    enabled: false,
                    builtin: false,
                    rule_count: 0,
                    last_updated: None,
                    last_error: None,
                },
                FilterSubscription {
                    id: "easylist-china".into(),
                    name: "EasyList China".into(),
                    description: "社区维护的中文网站补充广告过滤列表".into(),
                    category: FilterCategory::Regional,
                    url: "https://filters.adtidy.org/extension/chromium/filters/104.txt".into(),
                    enabled: false,
                    builtin: false,
                    rule_count: 0,
                    last_updated: None,
                    last_error: None,
                },
            ],
            user_rules: vec![],
            allowlist: vec![],
            allowlist_inverted: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StealthSettings {
    pub enabled: bool,
    pub block_trackers: bool,
    pub strip_tracking_params: bool,
    pub tracking_params: Vec<String>,
    pub hide_search_queries: bool,
    pub send_dnt: bool,
    pub hide_referer: bool,
    pub spoof_user_agent: bool,
    pub custom_user_agent: String,
    pub strip_x_client_data: bool,
    pub self_destruct_third_party_cookies: bool,
    pub third_party_cookie_ttl_minutes: u32,
    pub block_webrtc: bool,
}

impl Default for StealthSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            block_trackers: true,
            strip_tracking_params: true,
            tracking_params: vec![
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
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            hide_search_queries: true,
            send_dnt: true,
            hide_referer: true,
            spoof_user_agent: false,
            custom_user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".into(),
            strip_x_client_data: true,
            self_destruct_third_party_cookies: true,
            third_party_cookie_ttl_minutes: 0,
            block_webrtc: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DnsProtocol {
    Doh,
    Dot,
    Udp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DnsBlockingMode {
    ZeroIp,
    NxDomain,
}

impl Default for DnsBlockingMode {
    fn default() -> Self {
        DnsBlockingMode::ZeroIp
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsServerPreset {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub description: String,
    pub protocol: DnsProtocol,
    pub endpoint: String,
    pub bootstrap_ip: Option<String>,
    pub custom: bool,
    pub last_latency_ms: Option<u64>,
    #[serde(default)]
    pub allow_insecure_tls: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsFilterList {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub builtin: bool,
    pub rule_count: usize,
    pub last_updated: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsSettings {
    pub enabled: bool,
    pub listen_port: u16,
    pub system_dns_port53: bool,
    pub selected_server_id: String,
    pub servers: Vec<DnsServerPreset>,
    pub blocking_mode: DnsBlockingMode,
    pub dns_filters: Vec<DnsFilterList>,
    pub dns_user_rules: Vec<String>,
    pub cache_enabled: bool,
    pub cache_size: usize,
}

impl Default for DnsSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            listen_port: 5353,
            system_dns_port53: false,
            selected_server_id: "alidns-doh".into(),
            servers: vec![
                DnsServerPreset {
                    id: "adguard-doh".into(),
                    name: "AdGuard DNS (DoH)".into(),
                    provider: "AdGuard".into(),
                    description: "默认加密 DNS，兼具广告与追踪域名拦截".into(),
                    protocol: DnsProtocol::Doh,
                    endpoint: "https://dns.adguard-dns.com/dns-query".into(),
                    bootstrap_ip: Some("94.140.14.14".into()),
                    custom: false,
                    last_latency_ms: None,
                    allow_insecure_tls: false,
                },
                DnsServerPreset {
                    id: "adguard-dot".into(),
                    name: "AdGuard DNS (DoT)".into(),
                    provider: "AdGuard".into(),
                    description: "通过 TLS 853 端口加密的 AdGuard DNS".into(),
                    protocol: DnsProtocol::Dot,
                    endpoint: "tls://dns.adguard-dns.com".into(),
                    bootstrap_ip: Some("94.140.14.14".into()),
                    custom: false,
                    last_latency_ms: None,
                    allow_insecure_tls: false,
                },
                DnsServerPreset {
                    id: "alidns-doh".into(),
                    name: "阿里公共 DNS (DoH)".into(),
                    provider: "Alibaba".into(),
                    description: "国内高速低延迟 HTTPS 加密解析".into(),
                    protocol: DnsProtocol::Doh,
                    endpoint: "https://dns.alidns.com/dns-query".into(),
                    bootstrap_ip: Some("223.5.5.5".into()),
                    custom: false,
                    last_latency_ms: None,
                    allow_insecure_tls: false,
                },
                DnsServerPreset {
                    id: "dnspod-doh".into(),
                    name: "DNSPod 腾讯 DNS (DoH)".into(),
                    provider: "Tencent".into(),
                    description: "国内稳定可靠的 HTTPS 加密解析".into(),
                    protocol: DnsProtocol::Doh,
                    endpoint: "https://doh.pub/dns-query".into(),
                    bootstrap_ip: Some("119.29.29.29".into()),
                    custom: false,
                    last_latency_ms: None,
                    allow_insecure_tls: false,
                },
                DnsServerPreset {
                    id: "cloudflare-doh".into(),
                    name: "Cloudflare 1.1.1.1 (DoH)".into(),
                    provider: "Cloudflare".into(),
                    description: "注重隐私保护的全球高速加密 DNS".into(),
                    protocol: DnsProtocol::Doh,
                    endpoint: "https://cloudflare-dns.com/dns-query".into(),
                    bootstrap_ip: Some("1.1.1.1".into()),
                    custom: false,
                    last_latency_ms: None,
                    allow_insecure_tls: false,
                },
                DnsServerPreset {
                    id: "quad9-doh".into(),
                    name: "Quad9 (DoH)".into(),
                    provider: "Quad9".into(),
                    description: "自带恶意域名安全拦截的加密 DNS".into(),
                    protocol: DnsProtocol::Doh,
                    endpoint: "https://dns.quad9.net/dns-query".into(),
                    bootstrap_ip: Some("9.9.9.9".into()),
                    custom: false,
                    last_latency_ms: None,
                    allow_insecure_tls: false,
                },
                DnsServerPreset {
                    id: "google-doh".into(),
                    name: "Google DNS (DoH)".into(),
                    provider: "Google".into(),
                    description: "全球覆盖广泛的公共 HTTPS DNS".into(),
                    protocol: DnsProtocol::Doh,
                    endpoint: "https://dns.google/dns-query".into(),
                    bootstrap_ip: Some("8.8.8.8".into()),
                    custom: false,
                    last_latency_ms: None,
                    allow_insecure_tls: false,
                },
                DnsServerPreset {
                    id: "alidns-udp".into(),
                    name: "阿里公共 DNS (UDP)".into(),
                    provider: "Alibaba".into(),
                    description: "传统 UDP 53 端口极速解析（未加密）".into(),
                    protocol: DnsProtocol::Udp,
                    endpoint: "223.5.5.5:53".into(),
                    bootstrap_ip: Some("223.5.5.5".into()),
                    custom: false,
                    last_latency_ms: None,
                    allow_insecure_tls: false,
                },
            ],
            blocking_mode: DnsBlockingMode::ZeroIp,
            dns_filters: vec![DnsFilterList {
                id: "builtin-dns".into(),
                name: "AdGod 内置 DNS 拦截列表".into(),
                url: "builtin://starter_dns_filters.txt".into(),
                enabled: true,
                builtin: true,
                rule_count: 0,
                last_updated: Some("内置".into()),
            }],
            dns_user_rules: vec![],
            cache_enabled: true,
            cache_size: 4096,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowsingSecuritySettings {
    pub enabled: bool,
    pub notify_on_block: bool,
    pub threat_list_url: String,
    pub last_updated: Option<String>,
    pub threat_count: usize,
}

impl Default for BrowsingSecuritySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            notify_on_block: true,
            threat_list_url: "https://urlhaus.abuse.ch/downloads/hostfile/".into(),
            last_updated: Some("内置".into()),
            threat_count: 0,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_bridge_port() -> u16 {
    18081
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CaptureMode {
    SystemProxy,
    WinDivert,
}

impl Default for CaptureMode {
    fn default() -> Self {
        CaptureMode::SystemProxy
    }
}

fn default_transparent_http_port() -> u16 {
    18082
}

fn default_transparent_https_port() -> u16 {
    18083
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkSettings {
    pub proxy_host: String,
    pub proxy_port: u16,
    #[serde(default = "default_bridge_port")]
    pub bridge_port: u16,
    pub manage_system_proxy: bool,
    pub https_filtering: bool,
    pub https_exclusions: Vec<String>,
    pub bypass_pinned_certs: bool,
    #[serde(default = "default_true")]
    pub https_browsers_only: bool,
    #[serde(default = "default_true")]
    pub use_builtin_https_exclusions: bool,
    #[serde(default)]
    pub capture_mode: CaptureMode,
    #[serde(default = "default_true")]
    pub windivert_block_quic: bool,
    #[serde(default = "default_true")]
    pub windivert_redirect_tcp: bool,
    #[serde(default = "default_transparent_http_port")]
    pub transparent_http_port: u16,
    #[serde(default = "default_transparent_https_port")]
    pub transparent_https_port: u16,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            proxy_host: "127.0.0.1".into(),
            proxy_port: 18080,
            bridge_port: 18081,
            manage_system_proxy: true,
            https_filtering: true,
            https_exclusions: vec![
                "*.windowsupdate.com",
                "*.update.microsoft.com",
                "ocsp.*",
                "crl.*",
                "localhost",
                "127.0.0.1",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            bypass_pinned_certs: true,
            https_browsers_only: true,
            use_builtin_https_exclusions: true,
            capture_mode: CaptureMode::SystemProxy,
            windivert_block_quic: true,
            windivert_redirect_tcp: true,
            transparent_http_port: 18082,
            transparent_https_port: 18083,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedApp {
    pub exe_name: String,
    pub exe_path: String,
    pub display_name: String,
    pub filter_traffic: bool,
    pub filter_https: bool,
    pub last_seen_ms: i64,
    pub requests_count: u64,
    pub blocked_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserScriptItem {
    pub id: String,
    pub name: String,
    pub namespace: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    pub matches: Vec<String>,
    pub excludes: Vec<String>,
    pub run_at: String,
    pub source_url: Option<String>,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OutboundProtocol {
    Http,
    Https,
    Socks5,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OutboundProxySettings {
    #[serde(default = "default_true")]
    pub auto_chain: bool,
    #[serde(default)]
    pub manual_proxy: String,
    #[serde(default)]
    pub auto_detected_proxy: Option<String>,
    #[serde(default = "default_true")]
    pub bypass_lan: bool,
    #[serde(default = "default_true")]
    pub fallback_to_direct: bool,
    #[serde(default = "default_true")]
    pub proxy_internal_traffic: bool,
}

impl Default for OutboundProxySettings {
    fn default() -> Self {
        Self {
            auto_chain: true,
            manual_proxy: String::new(),
            auto_detected_proxy: None,
            bypass_lan: true,
            fallback_to_direct: true,
            proxy_internal_traffic: true,
        }
    }
}

fn default_webdav_remote_dir() -> String {
    "/AdGod".into()
}

fn default_webdav_interval_hours() -> u32 {
    24
}

fn default_webdav_max_backups() -> u32 {
    10
}

fn default_webdav_sync_interval_minutes() -> u32 {
    15
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct WebDavSyncScope {
    #[serde(default = "default_true")]
    pub subscriptions: bool,
    #[serde(default = "default_true")]
    pub user_rules: bool,
    #[serde(default = "default_true")]
    pub allowlist: bool,
    #[serde(default = "default_true")]
    pub dns_filters: bool,
    #[serde(default = "default_true")]
    pub dns_user_rules: bool,
    pub dns_upstreams: bool,
    #[serde(default = "default_true")]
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
#[serde(rename_all = "camelCase", default)]
pub struct WebDavSettings {
    pub enabled: bool,
    pub server_url: String,
    pub username: String,
    pub password: String,
    #[serde(default = "default_webdav_remote_dir")]
    pub remote_dir: String,
    pub allow_insecure_tls: bool,
    pub encryption_password: String,
    pub auto_backup_enabled: bool,
    #[serde(default = "default_webdav_interval_hours")]
    pub auto_backup_interval_hours: u32,
    #[serde(default = "default_webdav_max_backups")]
    pub max_remote_backups: u32,
    pub last_backup_at: Option<String>,
    pub last_backup_status: Option<String>,
    pub last_backup_error: Option<String>,
    pub sync_enabled: bool,
    #[serde(default = "default_webdav_sync_interval_minutes")]
    pub sync_interval_minutes: u32,
    pub sync_device_id: String,
    #[serde(default)]
    pub sync_scope: WebDavSyncScope,
    pub last_sync_at: Option<String>,
    pub last_sync_status: Option<String>,
    pub last_sync_error: Option<String>,
    pub last_sync_revision: u64,
    pub last_sync_etag: Option<String>,
}

impl Default for WebDavSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            server_url: String::new(),
            username: String::new(),
            password: String::new(),
            remote_dir: default_webdav_remote_dir(),
            allow_insecure_tls: false,
            encryption_password: String::new(),
            auto_backup_enabled: false,
            auto_backup_interval_hours: default_webdav_interval_hours(),
            max_remote_backups: default_webdav_max_backups(),
            last_backup_at: None,
            last_backup_status: None,
            last_backup_error: None,
            sync_enabled: false,
            sync_interval_minutes: default_webdav_sync_interval_minutes(),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub protection_enabled: bool,
    pub general: GeneralSettings,
    pub ad_blocker: AdBlockerSettings,
    pub stealth: StealthSettings,
    pub dns: DnsSettings,
    pub browsing_security: BrowsingSecuritySettings,
    pub network: NetworkSettings,
    pub outbound_proxy: OutboundProxySettings,
    #[serde(default)]
    pub webdav: WebDavSettings,
    pub apps: Vec<ManagedApp>,
    pub extensions: Vec<UserScriptItem>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            protection_enabled: false,
            general: GeneralSettings::default(),
            ad_blocker: AdBlockerSettings::default(),
            stealth: StealthSettings::default(),
            dns: DnsSettings::default(),
            browsing_security: BrowsingSecuritySettings::default(),
            network: NetworkSettings::default(),
            outbound_proxy: OutboundProxySettings::default(),
            webdav: WebDavSettings::default(),
            apps: vec![],
            extensions: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_general_settings_defaults_onboarding_completed_false_and_round_trips() {
        let legacy_json = r#"{
            "theme": "dark",
            "language": "en-US",
            "autostart": true,
            "closeToTray": true,
            "autoUpdateFiltersHours": 24,
            "startMinimized": false
        }"#;
        let parsed: GeneralSettings = serde_json::from_str(legacy_json).unwrap();
        assert!(!parsed.onboarding_completed);
        assert_eq!(parsed.theme, ThemeMode::Dark);
        assert_eq!(parsed.language, "en-US");
        assert!(parsed.autostart);

        let mut updated = parsed;
        updated.onboarding_completed = true;
        let serialized = serde_json::to_string(&updated).unwrap();
        assert!(serialized.contains("\"onboardingCompleted\":true"));
        let reparsed: GeneralSettings = serde_json::from_str(&serialized).unwrap();
        assert!(reparsed.onboarding_completed);
    }

    #[test]
    fn legacy_app_settings_defaults_webdav_fields() {
        let legacy = r#"{"protectionEnabled": true}"#;
        let parsed: AppSettings = serde_json::from_str(legacy).unwrap();
        assert!(parsed.protection_enabled);
        assert!(!parsed.webdav.enabled);
        assert_eq!(parsed.webdav.remote_dir, "/AdGod");
        assert_eq!(parsed.webdav.auto_backup_interval_hours, 24);
        assert_eq!(parsed.webdav.max_remote_backups, 10);
        assert!(parsed.webdav.last_backup_at.is_none());
        assert!(parsed.webdav.last_backup_status.is_none());
        assert!(parsed.webdav.last_backup_error.is_none());
        assert!(!parsed.webdav.sync_enabled);
        assert_eq!(parsed.webdav.sync_interval_minutes, 15);
        assert!(parsed.webdav.sync_device_id.is_empty());
        assert!(parsed.webdav.sync_scope.subscriptions);
        assert!(parsed.webdav.sync_scope.user_rules);
        assert!(parsed.webdav.sync_scope.allowlist);
        assert!(parsed.webdav.sync_scope.dns_filters);
        assert!(parsed.webdav.sync_scope.dns_user_rules);
        assert!(!parsed.webdav.sync_scope.dns_upstreams);
        assert!(parsed.webdav.sync_scope.stealth);
        assert!(parsed.webdav.last_sync_at.is_none());
        assert_eq!(parsed.webdav.last_sync_revision, 0);
        assert!(parsed.webdav.last_sync_etag.is_none());
    }

    #[test]
    fn legacy_webdav_v10_defaults_sync_fields() {
        let legacy_dav = r#"{
            "enabled": true,
            "serverUrl": "https://dav.example.com/dav",
            "remoteDir": "/AdGod",
            "autoBackupEnabled": true,
            "autoBackupIntervalHours": 12,
            "maxRemoteBackups": 5
        }"#;
        let parsed: WebDavSettings = serde_json::from_str(legacy_dav).unwrap();
        assert!(parsed.enabled);
        assert!(!parsed.sync_enabled);
        assert_eq!(parsed.sync_interval_minutes, 15);
        assert!(!parsed.sync_scope.dns_upstreams);
        assert!(parsed.sync_scope.subscriptions);
        assert!(parsed.sync_scope.stealth);
    }
}
