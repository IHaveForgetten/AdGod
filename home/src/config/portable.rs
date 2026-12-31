use crate::config::models::{
    BlockingMode, DnsRewrite, FilterListEntry, HomeConfig, PersistentClient, SafeSearchConfig,
    UpstreamMode,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableConfigV1 {
    pub schema_version: u32,
    pub exported_at: String,
    pub source_app: String,
    #[serde(default)]
    pub subscriptions: Vec<PortableSubscription>,
    #[serde(default)]
    pub user_rules: Vec<PortableUserRule>,
    #[serde(default)]
    pub allowlist: Vec<String>,
    #[serde(default)]
    pub allowlist_inverted: bool,
    #[serde(default)]
    pub dns: PortableDnsSection,
    #[serde(default)]
    pub stealth: Option<serde_json::Value>,
    #[serde(default)]
    pub home: Option<PortableHomeExtension>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableSubscription {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_category() -> String {
    "ads".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableUserRule {
    #[serde(default)]
    pub id: String,
    pub rule: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PortableDnsSection {
    #[serde(default)]
    pub upstreams: Vec<PortableUpstream>,
    #[serde(default)]
    pub dns_filters: Vec<PortableDnsFilter>,
    #[serde(default)]
    pub dns_user_rules: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableUpstream {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub endpoint: String,
    #[serde(default)]
    pub bootstrap_ip: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableDnsFilter {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PortableHomeExtension {
    #[serde(default)]
    pub whitelist_filters: Vec<PortableDnsFilter>,
    #[serde(default)]
    pub rewrites: Vec<DnsRewrite>,
    #[serde(default)]
    pub blocking_mode: Option<BlockingMode>,
    #[serde(default)]
    pub blocking_ipv4: Option<String>,
    #[serde(default)]
    pub blocking_ipv6: Option<String>,
    #[serde(default)]
    pub upstream_mode: Option<UpstreamMode>,
    #[serde(default)]
    pub bootstrap_dns: Option<Vec<String>>,
    #[serde(default)]
    pub fallback_dns: Option<Vec<String>>,
    #[serde(default)]
    pub safe_browsing_enabled: Option<bool>,
    #[serde(default)]
    pub parental_enabled: Option<bool>,
    #[serde(default)]
    pub safe_search: Option<SafeSearchConfig>,
    #[serde(default)]
    pub blocked_services: Option<Vec<String>>,
    #[serde(default)]
    pub clients: Option<Vec<PersistentClient>>,
}

fn classify_endpoint(line: &str) -> (String, String) {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    let raw = if lower.starts_with("[/") {
        trimmed
            .find(']')
            .map(|idx| trimmed[idx + 1..].trim())
            .unwrap_or(trimmed)
    } else {
        trimmed
    };
    let raw_lower = raw.to_ascii_lowercase();
    let proto = if raw_lower.starts_with("https://") {
        "doh"
    } else if raw_lower.starts_with("tls://") {
        "dot"
    } else if raw_lower.starts_with("quic://") {
        "doq"
    } else if raw_lower.starts_with("tcp://") {
        "tcp"
    } else {
        "udp"
    };
    (proto.to_string(), trimmed.to_string())
}

pub fn export_portable_v1(cfg: &HomeConfig) -> PortableConfigV1 {
    let upstreams = cfg
        .dns
        .upstream_dns
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#')
        })
        .map(|(i, line)| {
            let (protocol, endpoint) = classify_endpoint(line);
            PortableUpstream {
                id: format!("home-upstream-{}", i + 1),
                name: endpoint.clone(),
                protocol,
                endpoint,
                bootstrap_ip: cfg.dns.bootstrap_dns.first().cloned(),
            }
        })
        .collect();

    let dns_filters = cfg
        .filtering
        .filters
        .iter()
        .map(|f| PortableDnsFilter {
            id: f.id.clone(),
            name: f.name.clone(),
            url: f.url.clone(),
            enabled: f.enabled,
        })
        .collect();

    let whitelist_filters = cfg
        .filtering
        .whitelist_filters
        .iter()
        .map(|f| PortableDnsFilter {
            id: f.id.clone(),
            name: f.name.clone(),
            url: f.url.clone(),
            enabled: f.enabled,
        })
        .collect();

    let user_rules = cfg
        .filtering
        .user_rules
        .iter()
        .enumerate()
        .map(|(i, rule)| PortableUserRule {
            id: format!("home-rule-{}", i + 1),
            rule: rule.clone(),
            enabled: true,
            comment: None,
        })
        .collect();

    PortableConfigV1 {
        schema_version: 1,
        exported_at: Utc::now().to_rfc3339(),
        source_app: "home".to_string(),
        subscriptions: Vec::new(),
        user_rules,
        allowlist: Vec::new(),
        allowlist_inverted: false,
        dns: PortableDnsSection {
            upstreams,
            dns_filters,
            dns_user_rules: cfg.filtering.user_rules.clone(),
        },
        stealth: None,
        home: Some(PortableHomeExtension {
            whitelist_filters,
            rewrites: cfg.filtering.rewrites.clone(),
            blocking_mode: Some(cfg.dns.blocking_mode),
            blocking_ipv4: Some(cfg.dns.blocking_ipv4.clone()),
            blocking_ipv6: Some(cfg.dns.blocking_ipv6.clone()),
            upstream_mode: Some(cfg.dns.upstream_mode),
            bootstrap_dns: Some(cfg.dns.bootstrap_dns.clone()),
            fallback_dns: Some(cfg.dns.fallback_dns.clone()),
            safe_browsing_enabled: Some(cfg.filtering.safe_browsing_enabled),
            parental_enabled: Some(cfg.filtering.parental_enabled),
            safe_search: Some(cfg.filtering.safe_search.clone()),
            blocked_services: Some(cfg.filtering.blocked_services.clone()),
            clients: Some(cfg.clients.persistent.clone()),
        }),
    }
}

pub fn apply_portable_v1(cfg: &mut HomeConfig, incoming: &PortableConfigV1) -> Result<(), String> {
    if incoming.schema_version != 1 {
        return Err(format!(
            "Unsupported schemaVersion: {} (expected 1)",
            incoming.schema_version
        ));
    }

    if !incoming.dns.upstreams.is_empty() {
        cfg.dns.upstream_dns = incoming
            .dns
            .upstreams
            .iter()
            .map(|u| u.endpoint.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        for u in &incoming.dns.upstreams {
            if let Some(ip) = &u.bootstrap_ip {
                let t = ip.trim();
                if !t.is_empty() && !cfg.dns.bootstrap_dns.iter().any(|b| b == t) {
                    cfg.dns.bootstrap_dns.push(t.to_string());
                }
            }
        }
    }

    if !incoming.dns.dns_filters.is_empty() {
        cfg.filtering.filters = incoming
            .dns
            .dns_filters
            .iter()
            .map(|f| {
                let is_builtin = f.url.starts_with("builtin://");
                FilterListEntry {
                    id: if f.id.trim().is_empty() {
                        Uuid::new_v4().to_string()
                    } else {
                        f.id.trim().to_string()
                    },
                    name: f.name.clone(),
                    url: f.url.clone(),
                    enabled: f.enabled,
                    builtin: is_builtin,
                    rules_count: 0,
                    last_updated: if is_builtin {
                        Some("内置".to_string())
                    } else {
                        None
                    },
                    last_error: None,
                    etag: None,
                }
            })
            .collect();
    }

    // Merge dnsUserRules, enabled userRules (if DNS-compatible), and allowlist as @@||domain^
    let mut rules: Vec<String> = Vec::new();
    let push_unique = |vec: &mut Vec<String>, r: &str| {
        let t = r.trim();
        if !t.is_empty() && !vec.iter().any(|x| x == t) {
            vec.push(t.to_string());
        }
    };

    for r in &incoming.dns.dns_user_rules {
        push_unique(&mut rules, r);
    }
    for ur in &incoming.user_rules {
        if ur.enabled {
            let t = ur.rule.trim();
            // Skip browser cosmetic rules (##, #@#, $$)
            if !t.contains("##") && !t.contains("#@#") && !t.contains("$$") {
                push_unique(&mut rules, t);
            }
        }
    }
    for dom in &incoming.allowlist {
        let clean = dom
            .trim()
            .trim_end_matches('.')
            .trim_start_matches("*.")
            .to_ascii_lowercase();
        if clean.contains('.') {
            push_unique(&mut rules, &format!("@@||{clean}^"));
        }
    }
    if !rules.is_empty() || !incoming.dns.dns_user_rules.is_empty() {
        cfg.filtering.user_rules = rules;
    }

    if let Some(ext) = &incoming.home {
        if !ext.whitelist_filters.is_empty() {
            cfg.filtering.whitelist_filters = ext
                .whitelist_filters
                .iter()
                .map(|f| FilterListEntry {
                    id: if f.id.trim().is_empty() {
                        Uuid::new_v4().to_string()
                    } else {
                        f.id.trim().to_string()
                    },
                    name: f.name.clone(),
                    url: f.url.clone(),
                    enabled: f.enabled,
                    builtin: f.url.starts_with("builtin://"),
                    rules_count: 0,
                    last_updated: None,
                    last_error: None,
                    etag: None,
                })
                .collect();
        }
        if !ext.rewrites.is_empty() {
            cfg.filtering.rewrites = ext.rewrites.clone();
        }
        if let Some(m) = ext.blocking_mode {
            cfg.dns.blocking_mode = m;
        }
        if let Some(ip4) = &ext.blocking_ipv4 {
            cfg.dns.blocking_ipv4 = ip4.clone();
        }
        if let Some(ip6) = &ext.blocking_ipv6 {
            cfg.dns.blocking_ipv6 = ip6.clone();
        }
        if let Some(um) = ext.upstream_mode {
            cfg.dns.upstream_mode = um;
        }
        if let Some(b) = &ext.bootstrap_dns {
            cfg.dns.bootstrap_dns = b.clone();
        }
        if let Some(f) = &ext.fallback_dns {
            cfg.dns.fallback_dns = f.clone();
        }
        if let Some(sb) = ext.safe_browsing_enabled {
            cfg.filtering.safe_browsing_enabled = sb;
        }
        if let Some(p) = ext.parental_enabled {
            cfg.filtering.parental_enabled = p;
        }
        if let Some(ss) = &ext.safe_search {
            cfg.filtering.safe_search = ss.clone();
        }
        if let Some(bs) = &ext.blocked_services {
            cfg.filtering.blocked_services = bs.clone();
        }
        if let Some(c) = &ext.clients {
            cfg.clients.persistent = c.clone();
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_config_v1_round_trips() {
        let mut cfg = HomeConfig::default();
        cfg.dns.blocking_mode = BlockingMode::CustomIp;
        cfg.dns.blocking_ipv4 = "192.168.1.2".into();
        cfg.dns.upstream_dns = vec![
            "[/cn/]223.5.5.5".into(),
            "https://dns.cloudflare.com/dns-query".into(),
        ];
        cfg.filtering.user_rules = vec!["||ads.example.com^".into(), "@@||ok.example.com^".into()];
        cfg.filtering.rewrites = vec![DnsRewrite {
            domain: "*.lan".into(),
            answer: "192.168.1.1".into(),
            enabled: true,
        }];
        cfg.filtering.blocked_services = vec!["tiktok".into(), "bilibili".into()];

        let exported = export_portable_v1(&cfg);
        let json = serde_json::to_string(&exported).unwrap();
        assert!(json.contains("\"schemaVersion\":1"));
        assert!(json.contains("\"sourceApp\":\"home\""));

        let parsed: PortableConfigV1 = serde_json::from_str(&json).unwrap();
        let mut restored = HomeConfig::default();
        apply_portable_v1(&mut restored, &parsed).unwrap();

        assert_eq!(restored.dns.blocking_mode, BlockingMode::CustomIp);
        assert_eq!(restored.dns.blocking_ipv4, "192.168.1.2");
        assert_eq!(restored.dns.upstream_dns, cfg.dns.upstream_dns);
        assert_eq!(restored.filtering.user_rules, cfg.filtering.user_rules);
        assert_eq!(restored.filtering.rewrites, cfg.filtering.rewrites);
        assert_eq!(restored.filtering.blocked_services, cfg.filtering.blocked_services);
    }

    #[test]
    fn portable_import_skips_cosmetic_rules_and_maps_allowlist() {
        let incoming: PortableConfigV1 = serde_json::from_str(
            r#"{
                "schemaVersion": 1,
                "exportedAt": "2026-12-26T12:00:00Z",
                "sourceApp": "desktop",
                "userRules": [
                    { "id": "1", "rule": "||bad.example^", "enabled": true },
                    { "id": "2", "rule": "example.com##.ad-banner", "enabled": true }
                ],
                "allowlist": ["bank.example.com"],
                "dns": {
                    "upstreams": [],
                    "dnsFilters": [],
                    "dnsUserRules": ["||telemetry.example^"]
                }
            }"#,
        )
        .unwrap();
        let mut cfg = HomeConfig::default();
        apply_portable_v1(&mut cfg, &incoming).unwrap();
        assert!(cfg.filtering.user_rules.contains(&"||telemetry.example^".to_string()));
        assert!(cfg.filtering.user_rules.contains(&"||bad.example^".to_string()));
        assert!(cfg.filtering.user_rules.contains(&"@@||bank.example.com^".to_string()));
        assert!(!cfg.filtering.user_rules.iter().any(|r| r.contains("##")));
    }
}
