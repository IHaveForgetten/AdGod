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
#[serde(rename_all = "camelCase")]
pub struct GeneralSettings {
    pub theme: ThemeMode,
    pub language: String,
    pub autostart: bool,
    pub close_to_tray: bool,
    pub auto_update_filters_hours: u32,
    pub start_minimized: bool,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkSettings {
    pub proxy_host: String,
    pub proxy_port: u16,
    pub manage_system_proxy: bool,
    pub https_filtering: bool,
    pub https_exclusions: Vec<String>,
    pub bypass_pinned_certs: bool,
    #[serde(default = "default_true")]
    pub https_browsers_only: bool,
    #[serde(default = "default_true")]
    pub use_builtin_https_exclusions: bool,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            proxy_host: "127.0.0.1".into(),
            proxy_port: 18080,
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
#[serde(rename_all = "camelCase")]
pub enum OutboundMode {
    AutoChain,
    Global,
    Rules,
    Direct,
}

impl Default for OutboundMode {
    fn default() -> Self {
        OutboundMode::AutoChain
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OutboundProtocol {
    Http,
    Https,
    Socks5,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboundProxyProfile {
    pub id: String,
    pub name: String,
    pub protocol: OutboundProtocol,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub last_latency_ms: Option<u64>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxySubscription {
    pub id: String,
    pub name: String,
    pub url: Option<String>,
    pub node_count: usize,
    pub last_updated: Option<String>,
    pub last_error: Option<String>,
    pub upload_bytes: Option<u64>,
    pub download_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub expire_ts: Option<i64>,
    pub enabled: bool,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub format_hint: Option<String>,
}

impl Default for ProxySubscription {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            url: None,
            node_count: 0,
            last_updated: None,
            last_error: None,
            upload_bytes: None,
            download_bytes: None,
            total_bytes: None,
            expire_ts: None,
            enabled: true,
            user_agent: None,
            format_hint: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxyNode {
    pub id: String,
    pub subscription_id: Option<String>,
    pub name: String,
    pub protocol: String,
    pub server: String,
    pub port: u16,
    pub region: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub raw_clash_config: Option<serde_json::Value>,
    pub latency_ms: Option<u64>,
    pub last_error: Option<String>,
}

impl Default for ProxyNode {
    fn default() -> Self {
        Self {
            id: String::new(),
            subscription_id: None,
            name: String::new(),
            protocol: "socks5".into(),
            server: String::new(),
            port: 0,
            region: "OTHER".into(),
            username: None,
            password: None,
            raw_clash_config: None,
            latency_ms: None,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxyGroup {
    pub name: String,
    pub group_type: String,
    pub selected: String,
    pub all: Vec<String>,
    pub subscription_id: Option<String>,
}

impl Default for ProxyGroup {
    fn default() -> Self {
        Self {
            name: String::new(),
            group_type: "select".into(),
            selected: String::new(),
            all: vec![],
            subscription_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClashApiConfig {
    pub enabled: bool,
    pub controller_url: String,
    pub secret: String,
    pub proxy_port: Option<u16>,
}

impl Default for ClashApiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            controller_url: "http://127.0.0.1:9090".into(),
            secret: String::new(),
            proxy_port: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ManagedCoreConfig {
    pub enabled: bool,
    pub binary_path: String,
    pub mixed_port: u16,
    pub controller_port: u16,
}

impl Default for ManagedCoreConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            binary_path: String::new(),
            mixed_port: 17890,
            controller_port: 19090,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OutboundProxySettings {
    #[serde(default)]
    pub enabled: bool,
    pub mode: OutboundMode,
    pub selected_profile_id: Option<String>,
    pub profiles: Vec<OutboundProxyProfile>,
    pub auto_detected_proxy: Option<String>,
    pub bypass_lan: bool,
    pub bypass_china_cn: bool,
    pub direct_domains: Vec<String>,
    pub proxy_domains: Vec<String>,
    pub fallback_to_direct: bool,
    pub proxy_internal_traffic: bool,
    #[serde(default)]
    pub subscriptions: Vec<ProxySubscription>,
    #[serde(default)]
    pub nodes: Vec<ProxyNode>,
    #[serde(default)]
    pub groups: Vec<ProxyGroup>,
    #[serde(default)]
    pub selected_node_id: Option<String>,
    #[serde(default)]
    pub selected_group_name: Option<String>,
    #[serde(default)]
    pub clash_api: ClashApiConfig,
    #[serde(default)]
    pub managed_core: ManagedCoreConfig,
}

impl Default for OutboundProxySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: OutboundMode::AutoChain,
            selected_profile_id: None,
            profiles: vec![],
            auto_detected_proxy: None,
            bypass_lan: true,
            bypass_china_cn: true,
            direct_domains: vec!["localhost", "*.local", "*.lan", "*.cn"]
                .into_iter()
                .map(String::from)
                .collect(),
            proxy_domains: vec![
                "*.google.com",
                "*.googleapis.com",
                "*.github.com",
                "*.youtube.com",
                "*.openai.com",
                "*.cloudflare.com",
                "filters.adtidy.org",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            fallback_to_direct: true,
            proxy_internal_traffic: true,
            subscriptions: vec![],
            nodes: vec![],
            groups: vec![],
            selected_node_id: None,
            selected_group_name: None,
            clash_api: ClashApiConfig::default(),
            managed_core: ManagedCoreConfig::default(),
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
            apps: vec![],
            extensions: vec![],
        }
    }
}
