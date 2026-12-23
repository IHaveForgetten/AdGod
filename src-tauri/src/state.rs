use crate::config::models::AppSettings;
use crate::config::store::{load_settings, resolve_data_dir, save_settings};
use crate::dns::server::DnsService;
use crate::engine::adblock_engine::{AdblockManager, STARTER_FILTERS};
use crate::engine::browsing_security::BrowsingSecurityEngine;
use crate::dns::filter::STARTER_DNS_FILTERS;
use crate::proxy::ca::CertificateAuthority;
use crate::proxy::core_runner::CoreRunner;
use crate::proxy::handler::ProxyContext;
use crate::proxy::mitm::ProxyServer;
use crate::telemetry::log_bus::LogBus;
use crate::telemetry::sqlite::StatsDb;
use dashmap::{DashMap, DashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use tauri::Emitter;

#[derive(Clone)]
pub struct AppState {
    pub data_dir: PathBuf,
    pub settings: Arc<RwLock<AppSettings>>,
    pub adblock: AdblockManager,
    pub engine_loading: Arc<AtomicBool>,
    pub browsing_security: BrowsingSecurityEngine,
    pub dns: DnsService,
    pub ca: CertificateAuthority,
    pub proxy: ProxyServer,
    pub proxy_ctx: ProxyContext,
    pub core_runner: CoreRunner,
    pub log_bus: LogBus,
    pub stats_db: StatsDb,
}

impl AppState {
    pub fn init() -> Result<Self, String> {
        let data_dir = resolve_data_dir();
        let mut settings = load_settings(&data_dir);

        // Populate starter rule counts
        let starter_ad_count = AdblockManager::count_rules(STARTER_FILTERS);
        for sub in &mut settings.ad_blocker.subscriptions {
            if sub.builtin || sub.url.starts_with("builtin://") {
                sub.rule_count = starter_ad_count;
            }
        }
        let starter_dns_count = STARTER_DNS_FILTERS
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('!') && !l.starts_with('#'))
            .count();
        for list in &mut settings.dns.dns_filters {
            if list.builtin || list.url.starts_with("builtin://") {
                list.rule_count = starter_dns_count;
            }
        }

        let browsing_security = BrowsingSecurityEngine::new(&data_dir);
        settings.browsing_security.threat_count = browsing_security.threat_count();

        // Detect existing external Windows proxy (e.g. Clash/mihomo on 127.0.0.1:7890) for zero-conflict chaining
        if let Some(ext_proxy) = crate::system::win_proxy::detect_external_system_proxy(
            &data_dir,
            &settings.network.proxy_host,
            settings.network.proxy_port,
        ) {
            settings.outbound_proxy.auto_detected_proxy = Some(ext_proxy);
        }

        // Compile only fast built-in rules synchronously so window launches instantly;
        // downloaded third-party filter lists load asynchronously right after setup.
        let need_bg_adblock = AdblockManager::has_downloaded_external_filters(&settings, &data_dir);
        let adblock = AdblockManager::new_fast(&settings);
        let engine_loading = Arc::new(AtomicBool::new(need_bg_adblock));
        let log_bus = LogBus::new();
        let stats_db = StatsDb::open(&data_dir.join("stats.db"))
            .map_err(|e| format!("Failed to open stats SQLite DB: {e}"))?;
        let dns = DnsService::new(&settings, &data_dir, log_bus.clone(), stats_db.clone());
        let ca = CertificateAuthority::load_or_create(&data_dir)?;
        let upstream_direct = ProxyContext::build_direct_client(dns.clone());
        let upstream_proxied = Arc::new(arc_swap::ArcSwap::from_pointee(
            ProxyContext::build_proxied_client(&settings),
        ));

        let settings_arc = Arc::new(RwLock::new(settings));
        let discovered_apps = Arc::new(DashMap::new());
        if let Ok(guard) = settings_arc.read() {
            for app in &guard.apps {
                discovered_apps.insert(app.exe_name.to_ascii_lowercase(), app.clone());
            }
        }

        let pinned_bypass_hosts = Arc::new(DashSet::new());
        if let Ok(raw) = std::fs::read_to_string(data_dir.join("pinned_bypass.json")) {
            if let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) {
                for host in list {
                    let h = host.trim().to_ascii_lowercase();
                    if !h.is_empty() {
                        pinned_bypass_hosts.insert(h);
                    }
                }
            }
        }

        let proxy_ctx = ProxyContext {
            data_dir: data_dir.clone(),
            settings: settings_arc.clone(),
            adblock: adblock.clone(),
            browsing_security: browsing_security.clone(),
            dns: dns.clone(),
            log_bus: log_bus.clone(),
            stats_db: stats_db.clone(),
            upstream_direct,
            upstream_proxied,
            pinned_bypass_hosts,
            tls_fail_counts: Arc::new(DashMap::new()),
            auto_bypass_https_apps: Arc::new(DashSet::new()),
            discovered_apps,
        };
        let proxy = ProxyServer::new(proxy_ctx.clone(), ca.clone());
        let core_runner = CoreRunner::new();

        Ok(Self {
            data_dir,
            settings: settings_arc,
            adblock,
            engine_loading,
            browsing_security,
            dns,
            ca,
            proxy,
            proxy_ctx,
            core_runner,
            log_bus,
            stats_db,
        })
    }

    pub fn snapshot_settings(&self) -> AppSettings {
        self.settings.read().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn is_engine_loading(&self) -> bool {
        self.engine_loading.load(Ordering::Relaxed)
    }

    pub fn spawn_background_adblock_load(&self, app: Option<tauri::AppHandle>) {
        if !self.engine_loading.load(Ordering::Relaxed) {
            return;
        }
        let st = self.clone();
        tauri::async_runtime::spawn(async move {
            let st_work = st.clone();
            let _ = tokio::task::spawn_blocking(move || {
                let cfg = st_work.snapshot_settings();
                st_work.adblock.reload(&cfg, &st_work.data_dir);
                st_work.engine_loading.store(false, Ordering::Relaxed);
            })
            .await;
            if let Some(handle) = app {
                let _ = handle.emit("engine-ready", true);
            }
        });
    }

    pub fn force_reload_adblock(&self) {
        self.engine_loading.store(true, Ordering::Relaxed);
        let cfg = self.snapshot_settings();
        self.adblock.reload(&cfg, &self.data_dir);
        self.engine_loading.store(false, Ordering::Relaxed);
    }

    /// Persist settings & update live runtime flags WITHOUT recompiling Adblock or DNS rule lists.
    pub fn save_light(&self, next: AppSettings, rebuild_proxy: bool) -> Result<AppSettings, String> {
        save_settings(&self.data_dir, &next).map_err(|e| format!("保存配置失败: {e}"))?;
        if let Ok(mut guard) = self.settings.write() {
            *guard = next.clone();
        }
        self.dns.update_settings_only(&next);
        if rebuild_proxy {
            self.proxy_ctx.rebuild_upstream_proxy(&next);
        }
        Ok(next)
    }

    pub fn save_and_sync(&self, next: AppSettings) -> Result<AppSettings, String> {
        let prev = self.snapshot_settings();
        let adblock_changed = serde_json::to_vec(&prev.ad_blocker).ok()
            != serde_json::to_vec(&next.ad_blocker).ok();
        let dns_rules_changed = serde_json::to_vec(&prev.dns.dns_filters).ok()
            != serde_json::to_vec(&next.dns.dns_filters).ok()
            || prev.dns.dns_user_rules != next.dns.dns_user_rules;

        save_settings(&self.data_dir, &next).map_err(|e| format!("保存配置失败: {e}"))?;
        if let Ok(mut guard) = self.settings.write() {
            *guard = next.clone();
        }
        if adblock_changed {
            self.adblock.reload(&next, &self.data_dir);
        }
        if dns_rules_changed {
            self.dns.sync_settings(&next, &self.data_dir);
        } else {
            self.dns.update_settings_only(&next);
        }
        self.proxy_ctx.rebuild_upstream_proxy(&next);
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn save_light_persists_protection_flag_without_reloading_engine() {
        let tmp = std::env::temp_dir().join(format!("adgod_state_light_{}", Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join("filters")).unwrap();
        let mut settings = AppSettings::default();
        let adblock = AdblockManager::new_fast(&settings);
        let log_bus = LogBus::new();
        let stats_db = StatsDb::open(&tmp.join("stats.db")).unwrap();
        let dns = DnsService::new(&settings, &tmp, log_bus.clone(), stats_db.clone());
        let ca = CertificateAuthority::load_or_create(&tmp).unwrap();
        let upstream_direct = ProxyContext::build_direct_client(dns.clone());
        let settings_arc = Arc::new(RwLock::new(settings.clone()));
        let proxy_ctx = ProxyContext {
            data_dir: tmp.clone(),
            settings: settings_arc.clone(),
            adblock: adblock.clone(),
            browsing_security: BrowsingSecurityEngine::new(&tmp),
            dns: dns.clone(),
            log_bus: log_bus.clone(),
            stats_db: stats_db.clone(),
            upstream_direct,
            upstream_proxied: Arc::new(arc_swap::ArcSwap::from_pointee(None)),
            pinned_bypass_hosts: Arc::new(DashSet::new()),
            tls_fail_counts: Arc::new(DashMap::new()),
            auto_bypass_https_apps: Arc::new(DashSet::new()),
            discovered_apps: Arc::new(DashMap::new()),
        };
        let state = AppState {
            data_dir: tmp.clone(),
            settings: settings_arc,
            adblock,
            engine_loading: Arc::new(AtomicBool::new(false)),
            browsing_security: BrowsingSecurityEngine::new(&tmp),
            dns,
            ca: ca.clone(),
            proxy: ProxyServer::new(proxy_ctx.clone(), ca),
            proxy_ctx,
            core_runner: CoreRunner::new(),
            log_bus,
            stats_db,
        };

        let rules_before = state.adblock.total_rules();
        settings.protection_enabled = true;
        let start = std::time::Instant::now();
        let saved = state.save_light(settings, true).unwrap();
        assert!(start.elapsed().as_millis() < 500);
        assert!(saved.protection_enabled);
        assert!(state.snapshot_settings().protection_enabled);
        assert_eq!(state.adblock.total_rules(), rules_before);
        let reloaded = load_settings(&tmp);
        assert!(reloaded.protection_enabled);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
