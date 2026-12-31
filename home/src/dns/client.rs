use crate::config::models::{ClientsConfig, FilteringConfig, PersistentClient, SafeSearchConfig};
use arc_swap::ArcSwap;
use dashmap::DashMap;
use ipnet::IpNet;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct ClientIdentity {
    pub ip: IpAddr,
    pub client_id: Option<String>,
    pub mac: Option<String>,
    pub display_name: String,
    pub persistent_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EffectiveClientPolicy {
    pub identity: ClientIdentity,
    pub filtering_enabled: bool,
    pub safe_browsing_enabled: bool,
    pub parental_enabled: bool,
    pub safe_search: SafeSearchConfig,
    pub blocked_services: Vec<String>,
    pub custom_upstreams: Vec<String>,
    pub ignore_querylog: bool,
    pub ignore_statistics: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeClientInfo {
    pub ip: String,
    pub mac: Option<String>,
    pub client_id: Option<String>,
    pub name: String,
    pub source: String,
    pub queries: u64,
    pub blocked: u64,
    pub last_seen_ms: i64,
}

struct CompiledClient {
    data: PersistentClient,
    exact_ips: Vec<IpAddr>,
    cidrs: Vec<IpNet>,
    macs: Vec<String>,
    ids_lower: Vec<String>,
}

struct ClientMatcherState {
    persistent: Vec<CompiledClient>,
    allowed_ips: Vec<IpAddr>,
    allowed_nets: Vec<IpNet>,
    allowed_ids: Vec<String>,
    disallowed_ips: Vec<IpAddr>,
    disallowed_nets: Vec<IpNet>,
    disallowed_ids: Vec<String>,
}

fn compile_acls(entries: &[String]) -> (Vec<IpAddr>, Vec<IpNet>, Vec<String>) {
    let mut ips = Vec::new();
    let mut nets = Vec::new();
    let mut ids = Vec::new();
    for raw in entries {
        let s = raw.trim();
        if s.is_empty() {
            continue;
        }
        if let Ok(ip) = s.parse::<IpAddr>() {
            ips.push(ip);
        } else if let Ok(net) = s.parse::<IpNet>() {
            nets.push(net);
        } else {
            ids.push(s.to_ascii_lowercase());
        }
    }
    (ips, nets, ids)
}

fn looks_like_mac(s: &str) -> bool {
    let parts: Vec<&str> = s.split(':').collect();
    parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone)]
pub struct ClientRegistry {
    state: Arc<ArcSwap<ClientMatcherState>>,
    arp_table: Arc<ArcSwap<HashMap<IpAddr, String>>>,
    runtime: Arc<DashMap<String, RuntimeClientInfo>>,
}

impl ClientRegistry {
    pub fn new(cfg: &ClientsConfig) -> Self {
        let reg = Self {
            state: Arc::new(ArcSwap::from_pointee(Self::compile(cfg))),
            arp_table: Arc::new(ArcSwap::from_pointee(read_arp_table())),
            runtime: Arc::new(DashMap::new()),
        };
        reg
    }

    pub fn reload(&self, cfg: &ClientsConfig) {
        self.state.store(Arc::new(Self::compile(cfg)));
    }

    pub fn refresh_arp(&self) {
        let table = read_arp_table();
        if !table.is_empty() {
            self.arp_table.store(Arc::new(table));
        }
    }

    fn compile(cfg: &ClientsConfig) -> ClientMatcherState {
        let mut persistent = Vec::with_capacity(cfg.persistent.len());
        for c in &cfg.persistent {
            let mut exact_ips = Vec::new();
            let mut cidrs = Vec::new();
            let mut macs = Vec::new();
            let mut ids_lower = Vec::new();
            for raw in &c.ids {
                let s = raw.trim();
                if s.is_empty() {
                    continue;
                }
                if let Ok(ip) = s.parse::<IpAddr>() {
                    exact_ips.push(ip);
                } else if let Ok(net) = s.parse::<IpNet>() {
                    cidrs.push(net);
                } else if looks_like_mac(s) {
                    macs.push(s.to_ascii_lowercase());
                } else {
                    ids_lower.push(s.to_ascii_lowercase());
                }
            }
            persistent.push(CompiledClient {
                data: c.clone(),
                exact_ips,
                cidrs,
                macs,
                ids_lower,
            });
        }
        let (allowed_ips, allowed_nets, allowed_ids) = compile_acls(&cfg.allowed_clients);
        let (disallowed_ips, disallowed_nets, disallowed_ids) =
            compile_acls(&cfg.disallowed_clients);
        ClientMatcherState {
            persistent,
            allowed_ips,
            allowed_nets,
            allowed_ids,
            disallowed_ips,
            disallowed_nets,
            disallowed_ids,
        }
    }

    pub fn is_access_allowed(&self, ip: IpAddr, client_id: Option<&str>) -> bool {
        let st = self.state.load();
        let cid_lower = client_id.map(|s| s.trim().to_ascii_lowercase());

        let matches_acl = |ips: &[IpAddr], nets: &[IpNet], ids: &[String]| -> bool {
            if ips.contains(&ip) || nets.iter().any(|n| n.contains(&ip)) {
                return true;
            }
            if let Some(ref cid) = cid_lower {
                if ids.iter().any(|x| x == cid) {
                    return true;
                }
            }
            false
        };

        if !st.allowed_ips.is_empty() || !st.allowed_nets.is_empty() || !st.allowed_ids.is_empty() {
            return matches_acl(&st.allowed_ips, &st.allowed_nets, &st.allowed_ids);
        }
        if matches_acl(&st.disallowed_ips, &st.disallowed_nets, &st.disallowed_ids) {
            return false;
        }
        true
    }

    pub fn resolve_policy(
        &self,
        ip: IpAddr,
        client_id: Option<&str>,
        global_filtering: &FilteringConfig,
    ) -> EffectiveClientPolicy {
        let st = self.state.load();
        let arp = self.arp_table.load();
        let mac = arp.get(&ip).cloned();
        let cid_clean = client_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let cid_lower = cid_clean.as_ref().map(|s| s.to_ascii_lowercase());

        // Priority: ClientID -> exact IP -> MAC -> CIDR
        let matched = st
            .persistent
            .iter()
            .find(|c| {
                cid_lower
                    .as_ref()
                    .map(|cid| c.ids_lower.iter().any(|x| x == cid))
                    .unwrap_or(false)
            })
            .or_else(|| st.persistent.iter().find(|c| c.exact_ips.contains(&ip)))
            .or_else(|| {
                mac.as_ref().and_then(|m| {
                    st.persistent
                        .iter()
                        .find(|c| c.macs.iter().any(|cm| cm == m))
                })
            })
            .or_else(|| {
                st.persistent
                    .iter()
                    .find(|c| c.cidrs.iter().any(|n| n.contains(&ip)))
            });

        if let Some(c) = matched {
            let d = &c.data;
            let identity = ClientIdentity {
                ip,
                client_id: cid_clean,
                mac,
                display_name: d.name.clone(),
                persistent_name: Some(d.name.clone()),
            };
            let (filtering_enabled, safe_browsing_enabled, parental_enabled, safe_search) =
                if d.use_global_settings {
                    (
                        global_filtering.filtering_enabled,
                        global_filtering.safe_browsing_enabled,
                        global_filtering.parental_enabled,
                        global_filtering.safe_search.clone(),
                    )
                } else {
                    (
                        d.filtering_enabled,
                        d.safe_browsing_enabled,
                        d.parental_enabled,
                        d.safe_search.clone(),
                    )
                };
            let blocked_services = if d.use_global_blocked_services {
                global_filtering.blocked_services.clone()
            } else {
                d.blocked_services.clone()
            };
            return EffectiveClientPolicy {
                identity,
                filtering_enabled,
                safe_browsing_enabled,
                parental_enabled,
                safe_search,
                blocked_services,
                custom_upstreams: d.upstreams.clone(),
                ignore_querylog: d.ignore_querylog,
                ignore_statistics: d.ignore_statistics,
            };
        }

        let display_name = cid_clean.clone().unwrap_or_else(|| ip.to_string());
        EffectiveClientPolicy {
            identity: ClientIdentity {
                ip,
                client_id: cid_clean,
                mac,
                display_name,
                persistent_name: None,
            },
            filtering_enabled: global_filtering.filtering_enabled,
            safe_browsing_enabled: global_filtering.safe_browsing_enabled,
            parental_enabled: global_filtering.parental_enabled,
            safe_search: global_filtering.safe_search.clone(),
            blocked_services: global_filtering.blocked_services.clone(),
            custom_upstreams: Vec::new(),
            ignore_querylog: false,
            ignore_statistics: false,
        }
    }

    pub fn record_activity(&self, identity: &ClientIdentity, blocked: bool) {
        let key = identity
            .client_id
            .clone()
            .unwrap_or_else(|| identity.ip.to_string());
        if self.runtime.len() > 2048 && !self.runtime.contains_key(&key) {
            return;
        }
        let now = now_ms();
        let source = if identity.persistent_name.is_some() {
            "persistent"
        } else if identity.client_id.is_some() {
            "client_id"
        } else if identity.mac.is_some() {
            "arp"
        } else {
            "ip"
        };
        let mut entry = self
            .runtime
            .entry(key)
            .or_insert_with(|| RuntimeClientInfo {
                ip: identity.ip.to_string(),
                mac: identity.mac.clone(),
                client_id: identity.client_id.clone(),
                name: identity.display_name.clone(),
                source: source.to_string(),
                queries: 0,
                blocked: 0,
                last_seen_ms: now,
            });
        entry.queries += 1;
        if blocked {
            entry.blocked += 1;
        }
        entry.name = identity.display_name.clone();
        entry.source = source.to_string();
        entry.last_seen_ms = now;
        if entry.mac.is_none() {
            entry.mac = identity.mac.clone();
        }
    }

    pub fn list_runtime_clients(&self) -> Vec<RuntimeClientInfo> {
        let mut items: Vec<RuntimeClientInfo> =
            self.runtime.iter().map(|r| r.value().clone()).collect();
        items.sort_by(|a, b| b.queries.cmp(&a.queries).then(b.last_seen_ms.cmp(&a.last_seen_ms)));
        items
    }
}

#[cfg(target_os = "linux")]
fn read_arp_table() -> HashMap<IpAddr, String> {
    let mut map = HashMap::new();
    let Ok(text) = std::fs::read_to_string("/proc/net/arp") else {
        return map;
    };
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 4 {
            if let Ok(ip) = cols[0].parse::<IpAddr>() {
                let mac = cols[3].to_ascii_lowercase();
                if mac != "00:00:00:00:00:00" && looks_like_mac(&mac) {
                    map.insert(ip, mac);
                }
            }
        }
    }
    map
}

#[cfg(not(target_os = "linux"))]
fn read_arp_table() -> HashMap<IpAddr, String> {
    HashMap::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_priority_clientid_then_ip_then_cidr() {
        let cfg = ClientsConfig {
            persistent: vec![
                PersistentClient {
                    name: "LAN Default".into(),
                    ids: vec!["192.168.1.0/24".into()],
                    use_global_settings: false,
                    parental_enabled: false,
                    ..Default::default()
                },
                PersistentClient {
                    name: "Kids Tablet".into(),
                    ids: vec!["192.168.1.50".into()],
                    use_global_settings: false,
                    parental_enabled: true,
                    ..Default::default()
                },
                PersistentClient {
                    name: "DoH Laptop".into(),
                    ids: vec!["laptop-bob".into()],
                    use_global_settings: false,
                    filtering_enabled: false,
                    ..Default::default()
                },
            ],
            allowed_clients: vec![],
            disallowed_clients: vec!["192.168.1.99".into()],
        };
        let reg = ClientRegistry::new(&cfg);
        let global = FilteringConfig::default();

        // ClientID overrides IP and CIDR
        let p1 = reg.resolve_policy("192.168.1.50".parse().unwrap(), Some("laptop-bob"), &global);
        assert_eq!(p1.identity.display_name, "DoH Laptop");
        assert!(!p1.filtering_enabled);

        // Exact IP overrides CIDR
        let p2 = reg.resolve_policy("192.168.1.50".parse().unwrap(), None, &global);
        assert_eq!(p2.identity.display_name, "Kids Tablet");
        assert!(p2.parental_enabled);

        // CIDR fallback
        let p3 = reg.resolve_policy("192.168.1.77".parse().unwrap(), None, &global);
        assert_eq!(p3.identity.display_name, "LAN Default");

        // Access control
        assert!(!reg.is_access_allowed("192.168.1.99".parse().unwrap(), None));
        assert!(reg.is_access_allowed("192.168.1.77".parse().unwrap(), None));
    }
}
