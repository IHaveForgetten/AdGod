use crate::bridge::{BridgeServer, ConnectedExtensionInfo, ExtensionIntegrationInfo};
use crate::config::models::AppSettings;
use crate::config::store::{load_settings, resolve_data_dir, save_settings};
use crate::dns::server::DnsService;
use crate::engine::adblock_engine::{AdblockManager, STARTER_FILTERS};
use crate::engine::browsing_security::BrowsingSecurityEngine;
use crate::dns::filter::STARTER_DNS_FILTERS;
use crate::proxy::ca::CertificateAuthority;
use crate::proxy::handler::ProxyContext;
use crate::proxy::mitm::ProxyServer;
use crate::proxy::windivert::WinDivertEngine;
use crate::telemetry::log_bus::LogBus;
use crate::telemetry::sqlite::StatsDb;
use chrono::Utc;
use dashmap::{DashMap, DashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    pub windivert: WinDivertEngine,
    pub filters_updating: Arc<AtomicBool>,
    pub webdav_backing_up: Arc<AtomicBool>,
    pub webdav_sync_dirty_at: Arc<std::sync::Mutex<Option<std::time::Instant>>>,
    pub frontend_ready: Arc<AtomicBool>,
    pub window_show_gen: Arc<AtomicU64>,
    pub bridge: BridgeServer,
    pub connected_extensions: Arc<DashMap<String, ConnectedExtensionInfo>>,
    pub pending_home_import: Arc<std::sync::Mutex<Option<String>>>,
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
        let upstream_direct_h1 = ProxyContext::build_direct_client_h1(dns.clone());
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
            upstream_direct_h1,
            upstream_proxied,
            pinned_bypass_hosts,
            tls_fail_counts: Arc::new(DashMap::new()),
            auto_bypass_https_apps: Arc::new(DashSet::new()),
            discovered_apps,
        };
        let proxy = ProxyServer::new(proxy_ctx.clone(), ca.clone());
        let windivert = WinDivertEngine::new();
        let filters_updating = Arc::new(AtomicBool::new(false));
        let webdav_backing_up = Arc::new(AtomicBool::new(false));
        let webdav_sync_dirty_at = Arc::new(std::sync::Mutex::new(None));
        let frontend_ready = Arc::new(AtomicBool::new(false));
        let window_show_gen = Arc::new(AtomicU64::new(0));
        let bridge = BridgeServer::new();
        let connected_extensions = Arc::new(DashMap::new());
        let pending_home_import = Arc::new(std::sync::Mutex::new(None));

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
            windivert,
            filters_updating,
            webdav_backing_up,
            webdav_sync_dirty_at,
            frontend_ready,
            window_show_gen,
            bridge,
            connected_extensions,
            pending_home_import,
            log_bus,
            stats_db,
        })
    }

    pub fn set_pending_home_import(&self, raw: String) {
        if let Ok(mut guard) = self.pending_home_import.lock() {
            *guard = Some(raw);
        }
    }

    pub fn get_pending_home_import(&self) -> Option<String> {
        self.pending_home_import
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
    }

    pub fn clear_pending_home_import(&self) {
        if let Ok(mut guard) = self.pending_home_import.lock() {
            *guard = None;
        }
    }

    pub fn mark_frontend_ready(&self) {
        self.frontend_ready.store(true, Ordering::SeqCst);
    }

    pub fn reset_frontend_ready(&self) {
        self.frontend_ready.store(false, Ordering::SeqCst);
    }

    pub fn is_frontend_ready(&self) -> bool {
        self.frontend_ready.load(Ordering::SeqCst)
    }

    pub fn bump_window_show_gen(&self) -> u64 {
        self.window_show_gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn current_window_show_gen(&self) -> u64 {
        self.window_show_gen.load(Ordering::SeqCst)
    }

    pub fn mark_webdav_sync_dirty(&self) {
        if let Ok(mut guard) = self.webdav_sync_dirty_at.lock() {
            *guard = Some(std::time::Instant::now());
        }
    }

    pub fn clear_webdav_sync_dirty(&self) {
        if let Ok(mut guard) = self.webdav_sync_dirty_at.lock() {
            *guard = None;
        }
    }

    pub fn take_due_webdav_sync_debounce(&self, delay: std::time::Duration) -> bool {
        if let Ok(mut guard) = self.webdav_sync_dirty_at.lock() {
            if let Some(ts) = *guard {
                if ts.elapsed() >= delay {
                    *guard = None;
                    return true;
                }
            }
        }
        false
    }

    /// Update the auto-detected upstream proxy in memory & rebuild HTTP client ONLY when it changes.
    pub fn update_detected_proxy_runtime(&self, next: Option<String>) -> bool {
        let mut changed = false;
        let updated_cfg = if let Ok(mut guard) = self.settings.write() {
            if guard.outbound_proxy.auto_detected_proxy != next {
                guard.outbound_proxy.auto_detected_proxy = next;
                changed = true;
            }
            Some(guard.clone())
        } else {
            None
        };
        if changed {
            if let Some(cfg) = updated_cfg {
                self.proxy_ctx.rebuild_upstream_proxy(&cfg);
            }
        }
        changed
    }

    pub fn extension_integration_info(&self) -> ExtensionIntegrationInfo {
        let cfg = self.snapshot_settings();
        let (bridge_running, active_port) = self.bridge.status();
        let bridge_port = if bridge_running {
            active_port
        } else {
            cfg.network.bridge_port
        };

        let mut exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        if exe_dir.as_os_str().is_empty() {
            exe_dir = PathBuf::from(".");
        }

        let bundled_chrome = exe_dir.join("extensions").join("chrome");
        let bundled_firefox = exe_dir.join("extensions").join("adgod-firefox.xpi");

        let mut search_roots = vec![exe_dir.clone()];
        let mut cur = exe_dir.as_path();
        for _ in 0..5 {
            if let Some(parent) = cur.parent() {
                search_roots.push(parent.to_path_buf());
                cur = parent;
            } else {
                break;
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            search_roots.push(cwd);
        }

        let (chrome_path, chrome_exists) = if bundled_chrome.join("manifest.json").exists() {
            (bundled_chrome, true)
        } else if let Some(found) = search_roots
            .iter()
            .map(|r| r.join("extension").join("dist"))
            .find(|p| p.join("manifest.json").exists())
        {
            (found, true)
        } else {
            (bundled_chrome, false)
        };

        let (firefox_path, firefox_exists) = if bundled_firefox.is_file() {
            (bundled_firefox, true)
        } else if let Some(found) = search_roots
            .iter()
            .map(|r| r.join("extension").join("adgod-firefox.xpi"))
            .find(|p| p.is_file())
        {
            (found, true)
        } else {
            (bundled_firefox, false)
        };

        let now_ms = Utc::now().timestamp_millis();
        self.connected_extensions
            .retain(|_, info| now_ms - info.last_seen_ms <= 5 * 60 * 1000);
        let mut connected_clients: Vec<ConnectedExtensionInfo> = self
            .connected_extensions
            .iter()
            .map(|entry| entry.value().clone())
            .collect();
        connected_clients.sort_by(|a, b| b.last_seen_ms.cmp(&a.last_seen_ms));

        ExtensionIntegrationInfo {
            bridge_running,
            bridge_port,
            chrome_ext_path: chrome_path.to_string_lossy().to_string(),
            chrome_ext_exists: chrome_exists,
            firefox_xpi_path: firefox_path.to_string_lossy().to_string(),
            firefox_xpi_exists: firefox_exists,
            connected_clients,
        }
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
        self.save_and_sync_inner(next, true)
    }

    pub fn save_and_sync_without_dirty(&self, next: AppSettings) -> Result<AppSettings, String> {
        self.save_and_sync_inner(next, false)
    }

    fn save_and_sync_inner(&self, next: AppSettings, mark_dirty: bool) -> Result<AppSettings, String> {
        let prev = self.snapshot_settings();
        let adblock_changed = serde_json::to_vec(&prev.ad_blocker).ok()
            != serde_json::to_vec(&next.ad_blocker).ok();
        let dns_rules_changed = serde_json::to_vec(&prev.dns.dns_filters).ok()
            != serde_json::to_vec(&next.dns.dns_filters).ok()
            || prev.dns.dns_user_rules != next.dns.dns_user_rules;
        let dns_servers_changed = serde_json::to_vec(&prev.dns.servers).ok()
            != serde_json::to_vec(&next.dns.servers).ok();
        let stealth_sync_changed = prev.stealth.enabled != next.stealth.enabled
            || prev.stealth.block_trackers != next.stealth.block_trackers
            || prev.stealth.strip_tracking_params != next.stealth.strip_tracking_params
            || prev.stealth.send_dnt != next.stealth.send_dnt
            || prev.stealth.hide_referer != next.stealth.hide_referer
            || prev.stealth.block_webrtc != next.stealth.block_webrtc;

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
        if mark_dirty
            && next.webdav.enabled
            && next.webdav.sync_enabled
            && (adblock_changed || dns_rules_changed || dns_servers_changed || stealth_sync_changed)
        {
            self.mark_webdav_sync_dirty();
        }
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
        let upstream_direct_h1 = ProxyContext::build_direct_client_h1(dns.clone());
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
            upstream_direct_h1,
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
            windivert: WinDivertEngine::new(),
            filters_updating: Arc::new(AtomicBool::new(false)),
            webdav_backing_up: Arc::new(AtomicBool::new(false)),
            webdav_sync_dirty_at: Arc::new(std::sync::Mutex::new(None)),
            frontend_ready: Arc::new(AtomicBool::new(false)),
            window_show_gen: Arc::new(AtomicU64::new(0)),
            bridge: BridgeServer::new(),
            connected_extensions: Arc::new(DashMap::new()),
            pending_home_import: Arc::new(std::sync::Mutex::new(None)),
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
