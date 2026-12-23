use crate::config::models::{
    AppSettings, BrowsingSecuritySettings, DnsServerPreset, DnsSettings, FilterCategory,
    FilterSubscription, ManagedApp, NetworkSettings, OutboundMode, OutboundProxyProfile,
    OutboundProxySettings, ProxySubscription, StealthSettings, UserRuleEntry, UserScriptItem,
};
use crate::dns::cache::DnsCacheStats;
use crate::dns::upstream::measure_server_latency;
use crate::engine::browsing_security::TempBypassEntry;
use crate::engine::filter_updater::{download_subscription, download_text_direct};
use crate::engine::userscripts::parse_userscript;
use crate::proxy::ca::CertStatus;
use crate::proxy::clash_api::{ClashApiClient, ClashSyncSnapshot, NodeLatencyResult};
use crate::proxy::core_runner::{CoreRunner, ManagedCoreStatus};
use crate::proxy::outbound::{
    active_internal_proxy_url, probe_common_local_ports, test_outbound_target, test_tcp_latency,
    OutboundTarget,
};
use crate::proxy::subscription::fetch_and_parse_subscription_url;
use crate::state::AppState;
use crate::system::{win_cert, win_dns, win_proxy, win_window};
use crate::telemetry::log_bus::FilterLogEvent;
use crate::telemetry::sqlite::StatisticsBundle;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSnapshot {
    pub settings: AppSettings,
    pub cert_status: CertStatus,
    pub active_system_proxy: Option<String>,
    pub core_status: ManagedCoreStatus,
    pub engine_loading: bool,
    pub total_ad_rules: usize,
    pub total_dns_rules: usize,
    pub dns_cache: DnsCacheStats,
    pub stats_24h: StatisticsBundle,
    pub is_elevated: bool,
    pub data_dir: String,
    pub pinned_hosts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsStatusSnapshot {
    pub rule_count: usize,
    pub cache: DnsCacheStats,
    pub is_elevated: bool,
}

#[tauri::command]
pub fn get_dashboard_state(state: State<'_, AppState>) -> DashboardSnapshot {
    let settings = state.snapshot_settings();
    let pinned_hosts: Vec<String> = state
        .proxy_ctx
        .pinned_bypass_hosts
        .iter()
        .map(|h| h.key().clone())
        .collect();
    let core_status = state.core_runner.status(&state.data_dir, &settings);
    DashboardSnapshot {
        cert_status: state.ca.status(),
        active_system_proxy: win_proxy::get_active_proxy_server(),
        core_status,
        engine_loading: state.is_engine_loading(),
        total_ad_rules: state.adblock.total_rules(),
        total_dns_rules: state.dns.rule_count(),
        dns_cache: state.dns.cache_stats(),
        stats_24h: state.stats_db.query_bundle("24h"),
        is_elevated: win_dns::is_elevated(),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        pinned_hosts,
        settings,
    }
}

async fn sync_system_proxy_for_settings(st: &AppState, saved: &AppSettings) -> Result<(), String> {
    if !saved.network.manage_system_proxy {
        return Ok(());
    }
    let need_proxy = saved.protection_enabled || saved.outbound_proxy.enabled;
    let data_dir = st.data_dir.clone();
    if need_proxy {
        let host = saved.network.proxy_host.clone();
        let port = saved.network.proxy_port;
        tokio::task::spawn_blocking(move || win_proxy::enable_system_proxy(&data_dir, &host, port))
            .await
            .map_err(|e| format!("设置系统代理任务失败: {e}"))?
    } else {
        tokio::task::spawn_blocking(move || win_proxy::restore_system_proxy(&data_dir))
            .await
            .map_err(|e| format!("恢复系统代理任务失败: {e}"))?
    }
}

fn is_non_native_protocol(proto: &str) -> bool {
    matches!(
        proto.to_ascii_lowercase().as_str(),
        "vless" | "vmess" | "trojan" | "ss" | "ssr" | "hysteria" | "hysteria2" | "tuic" | "wireguard" | "anytls"
    )
}

#[tauri::command]
pub async fn toggle_protection(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<DashboardSnapshot, String> {
    let st = state.inner().clone();
    let mut cfg = st.snapshot_settings();
    if enabled {
        // Detect external proxy off the async worker thread BEFORE touching system proxy
        let data_dir = st.data_dir.clone();
        let host = cfg.network.proxy_host.clone();
        let port = cfg.network.proxy_port;
        if let Ok(Some(ext)) = tokio::task::spawn_blocking(move || {
            win_proxy::detect_external_system_proxy(&data_dir, &host, port)
        })
        .await
        {
            cfg.outbound_proxy.auto_detected_proxy = Some(ext);
        }
        // Ensure local proxy listener is actually alive BEFORE pointing Windows system proxy at it
        if let Err(err) = st
            .proxy
            .ensure_started(cfg.network.proxy_host.clone(), cfg.network.proxy_port)
            .await
        {
            return Err(format!("代理端口启动失败，已阻止切换系统代理以免断网：{err}"));
        }
    }

    cfg.protection_enabled = enabled;
    let st_save = st.clone();
    let saved = tokio::task::spawn_blocking(move || st_save.save_light(cfg, true))
        .await
        .map_err(|e| format!("保存任务失败: {e}"))??;

    if enabled && saved.dns.enabled {
        st.dns.start_listener(saved.dns.listen_port).await;
    }

    if let Err(err) = sync_system_proxy_for_settings(&st, &saved).await {
        if enabled {
            let mut rollback = saved;
            rollback.protection_enabled = false;
            let st_rb = st.clone();
            let _ = tokio::task::spawn_blocking(move || st_rb.save_light(rollback, false)).await;
        }
        return Err(err);
    }

    crate::update_tray_visual(&app, saved.protection_enabled, saved.outbound_proxy.enabled);
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn toggle_proxy(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<DashboardSnapshot, String> {
    let st = state.inner().clone();
    let mut cfg = st.snapshot_settings();

    if enabled {
        if cfg.outbound_proxy.auto_detected_proxy.is_none()
            || cfg.outbound_proxy.mode == OutboundMode::AutoChain
        {
            let data_dir = st.data_dir.clone();
            let host = cfg.network.proxy_host.clone();
            let port = cfg.network.proxy_port;
            if let Ok(Some(ext)) = tokio::task::spawn_blocking(move || {
                win_proxy::detect_external_system_proxy(&data_dir, &host, port)
            })
            .await
            {
                cfg.outbound_proxy.auto_detected_proxy = Some(ext);
            }
        }

        if cfg.outbound_proxy.mode == OutboundMode::Direct {
            let has_explicit = !cfg.outbound_proxy.nodes.is_empty()
                || !cfg.outbound_proxy.profiles.is_empty()
                || cfg.outbound_proxy.clash_api.enabled
                || cfg.outbound_proxy.managed_core.enabled;
            cfg.outbound_proxy.mode = if has_explicit {
                OutboundMode::Rules
            } else {
                OutboundMode::AutoChain
            };
        }

        // Auto-start managed Mihomo core when available and selected node requires it
        let core_bin_available = CoreRunner::resolve_binary_path(
            &st.data_dir,
            &cfg.outbound_proxy.managed_core.binary_path,
        )
        .is_some();
        let selected_needs_core = cfg
            .outbound_proxy
            .selected_node_id
            .as_deref()
            .and_then(|id| cfg.outbound_proxy.nodes.iter().find(|n| n.id == id))
            .map(|n| is_non_native_protocol(&n.protocol))
            .unwrap_or(false);
        let should_start_core = core_bin_available
            && !cfg.outbound_proxy.clash_api.enabled
            && !cfg.outbound_proxy.nodes.is_empty()
            && st.core_runner.active_controller().is_none()
            && (cfg.outbound_proxy.managed_core.enabled || selected_needs_core);
        if should_start_core {
            match st.core_runner.start(&st.data_dir, &cfg).await {
                Ok(_) => {
                    cfg.outbound_proxy.managed_core.enabled = true;
                }
                Err(err) => {
                    tracing::warn!("Auto-starting managed core failed during proxy toggle: {err}");
                }
            }
        }

        if let Err(err) = st
            .proxy
            .ensure_started(cfg.network.proxy_host.clone(), cfg.network.proxy_port)
            .await
        {
            return Err(format!("本地混合代理端口启动失败：{err}"));
        }
    } else {
        st.core_runner.stop();
    }

    cfg.outbound_proxy.enabled = enabled;
    let st_save = st.clone();
    let saved = tokio::task::spawn_blocking(move || st_save.save_light(cfg, true))
        .await
        .map_err(|e| format!("保存代理状态失败: {e}"))??;

    if let Err(err) = sync_system_proxy_for_settings(&st, &saved).await {
        if enabled {
            let mut rollback = saved;
            rollback.outbound_proxy.enabled = false;
            let st_rb = st.clone();
            let _ = tokio::task::spawn_blocking(move || st_rb.save_light(rollback, true)).await;
        }
        return Err(err);
    }

    crate::update_tray_visual(&app, saved.protection_enabled, saved.outbound_proxy.enabled);
    let _ = app.emit("proxy-changed", enabled);
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let theme_str = match settings.general.theme {
        crate::config::models::ThemeMode::Dark => "dark",
        crate::config::models::ThemeMode::Light => "light",
        crate::config::models::ThemeMode::System => "system",
    };
    let saved = state.save_and_sync(settings)?;
    if let Some(win) = app.get_webview_window("main") {
        win_window::update_window_theme(&win, theme_str);
    }
    Ok(saved)
}

#[tauri::command]
pub fn set_window_theme(app: AppHandle, theme: String) {
    if let Some(win) = app.get_webview_window("main") {
        win_window::update_window_theme(&win, &theme);
    }
}

#[tauri::command]
pub fn emergency_reset_proxy(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DashboardSnapshot, String> {
    state.core_runner.stop();
    win_proxy::force_reset_system_proxy(&state.data_dir)?;
    let mut cfg = state.snapshot_settings();
    cfg.protection_enabled = false;
    cfg.outbound_proxy.enabled = false;
    let saved = state.save_and_sync(cfg)?;
    crate::update_tray_visual(&app, saved.protection_enabled, saved.outbound_proxy.enabled);
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn toggle_subscription(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    if let Some(sub) = cfg.ad_blocker.subscriptions.iter_mut().find(|s| s.id == id) {
        sub.enabled = enabled;
    }
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn add_subscription(
    state: State<'_, AppState>,
    name: String,
    url: String,
    category: FilterCategory,
) -> Result<DashboardSnapshot, String> {
    let id = format!("custom-{}", Uuid::new_v4().simple());
    let mut sub = FilterSubscription {
        id,
        name: name.trim().to_string(),
        description: "自定义订阅过滤器".into(),
        category,
        url: url.trim().to_string(),
        enabled: true,
        builtin: false,
        rule_count: 0,
        last_updated: None,
        last_error: None,
    };
    let cur_cfg = state.snapshot_settings();
    let proxy_url = active_internal_proxy_url(&cur_cfg);
    let _ = download_subscription(&mut sub, &state.data_dir, proxy_url.as_deref()).await;
    let mut cfg = state.snapshot_settings();
    cfg.ad_blocker.subscriptions.push(sub);
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        let _ = st.save_light(cfg, false);
        st.force_reload_adblock();
    })
    .await
    .map_err(|e| format!("重载规则失败: {e}"))?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn remove_subscription(
    state: State<'_, AppState>,
    id: String,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    cfg.ad_blocker
        .subscriptions
        .retain(|s| s.id != id || s.builtin);
    let _ = fs::remove_file(state.data_dir.join("filters").join(format!("{id}.txt")));
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn update_single_filter(
    state: State<'_, AppState>,
    id: String,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    let proxy_url = active_internal_proxy_url(&cfg);
    if let Some(sub) = cfg.ad_blocker.subscriptions.iter_mut().find(|s| s.id == id) {
        let _ = download_subscription(sub, &state.data_dir, proxy_url.as_deref()).await;
    }
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        let _ = st.save_light(cfg, false);
        st.force_reload_adblock();
    })
    .await
    .map_err(|e| format!("重载规则失败: {e}"))?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn update_all_filters(state: State<'_, AppState>) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    let proxy_url = active_internal_proxy_url(&cfg);
    for sub in cfg.ad_blocker.subscriptions.iter_mut() {
        if sub.enabled && !sub.builtin {
            let _ = download_subscription(sub, &state.data_dir, proxy_url.as_deref()).await;
        }
    }
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        let _ = st.save_light(cfg, false);
        st.force_reload_adblock();
    })
    .await
    .map_err(|e| format!("重载规则失败: {e}"))?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn save_user_rules(
    state: State<'_, AppState>,
    rules: Vec<UserRuleEntry>,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    cfg.ad_blocker.user_rules = rules;
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn add_quick_rule(
    state: State<'_, AppState>,
    rule: String,
    comment: Option<String>,
) -> Result<DashboardSnapshot, String> {
    let trimmed = rule.trim().to_string();
    if trimmed.is_empty() {
        return Err("规则不能为空".into());
    }
    let mut cfg = state.snapshot_settings();
    if !cfg.ad_blocker.user_rules.iter().any(|r| r.rule == trimmed) {
        cfg.ad_blocker.user_rules.insert(
            0,
            UserRuleEntry {
                id: Uuid::new_v4().to_string(),
                rule: trimmed,
                enabled: true,
                comment,
            },
        );
    }
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn save_allowlist(
    state: State<'_, AppState>,
    allowlist: Vec<String>,
    inverted: bool,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    cfg.ad_blocker.allowlist = allowlist;
    cfg.ad_blocker.allowlist_inverted = inverted;
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn set_ad_blocker_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    cfg.ad_blocker.enabled = enabled;
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn update_stealth_settings(
    state: State<'_, AppState>,
    stealth: StealthSettings,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    cfg.stealth = stealth;
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn update_browsing_security(
    state: State<'_, AppState>,
    browsing_security: BrowsingSecuritySettings,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    cfg.browsing_security = browsing_security;
    cfg.browsing_security.threat_count = state.browsing_security.threat_count();
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn update_threat_list(state: State<'_, AppState>) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    let url = cfg.browsing_security.threat_list_url.clone();
    if url.starts_with("http") {
        let proxy_url = active_internal_proxy_url(&cfg);
        let text = download_text_direct(&url, proxy_url.as_deref()).await?;
        let target = state.data_dir.join("filters").join("threats.txt");
        fs::write(target, text).map_err(|e| e.to_string())?;
    }
    let count = state.browsing_security.reload(&state.data_dir);
    cfg.browsing_security.threat_count = count;
    cfg.browsing_security.last_updated = Some(Utc::now().to_rfc3339());
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn get_temp_bypasses(state: State<'_, AppState>) -> Vec<TempBypassEntry> {
    state.browsing_security.list_bypasses()
}

#[tauri::command]
pub fn remove_temp_bypass(state: State<'_, AppState>, domain: String) -> Vec<TempBypassEntry> {
    state.browsing_security.remove_bypass(&domain);
    state.browsing_security.list_bypasses()
}

#[tauri::command]
pub async fn update_dns_settings(
    state: State<'_, AppState>,
    dns: DnsSettings,
) -> Result<DashboardSnapshot, String> {
    let prev = state.snapshot_settings().dns;
    let mut cfg = state.snapshot_settings();
    cfg.dns = dns;
    let saved = state.save_and_sync(cfg)?;
    if prev.listen_port != saved.dns.listen_port || prev.enabled != saved.dns.enabled {
        if saved.dns.enabled {
            state.dns.start_listener(saved.dns.listen_port).await;
        } else {
            state.dns.stop_listener();
        }
    }
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn test_dns_latency(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<u64, String> {
    let mut cfg = state.snapshot_settings();
    let server = cfg
        .dns
        .servers
        .iter()
        .find(|s| s.id == server_id)
        .cloned()
        .ok_or_else(|| "DNS server not found".to_string())?;
    let proxy_url = active_internal_proxy_url(&cfg);
    let latency = measure_server_latency(&server, proxy_url.as_deref()).await?;
    if let Some(target) = cfg.dns.servers.iter_mut().find(|s| s.id == server_id) {
        target.last_latency_ms = Some(latency);
    }
    state.save_and_sync(cfg)?;
    Ok(latency)
}

#[tauri::command]
pub fn add_custom_dns_server(
    state: State<'_, AppState>,
    server: DnsServerPreset,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    let mut item = server;
    if item.id.is_empty() {
        item.id = format!("custom-dns-{}", Uuid::new_v4().simple());
    }
    item.custom = true;
    cfg.dns.selected_server_id = item.id.clone();
    cfg.dns.servers.push(item);
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn clear_dns_cache(state: State<'_, AppState>) -> DnsStatusSnapshot {
    state.dns.clear_cache();
    get_dns_status(state)
}

#[tauri::command]
pub fn get_dns_status(state: State<'_, AppState>) -> DnsStatusSnapshot {
    DnsStatusSnapshot {
        rule_count: state.dns.rule_count(),
        cache: state.dns.cache_stats(),
        is_elevated: win_dns::is_elevated(),
    }
}

#[tauri::command]
pub async fn apply_system_dns_port53(
    state: State<'_, AppState>,
) -> Result<DashboardSnapshot, String> {
    win_dns::set_system_dns_localhost()?;
    let mut cfg = state.snapshot_settings();
    cfg.dns.listen_port = 53;
    cfg.dns.system_dns_port53 = true;
    let saved = state.save_and_sync(cfg)?;
    state.dns.start_listener(saved.dns.listen_port).await;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn restore_system_dns(state: State<'_, AppState>) -> Result<DashboardSnapshot, String> {
    win_dns::restore_system_dns_dhcp()?;
    let mut cfg = state.snapshot_settings();
    cfg.dns.listen_port = 5353;
    cfg.dns.system_dns_port53 = false;
    let saved = state.save_and_sync(cfg)?;
    state.dns.start_listener(saved.dns.listen_port).await;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn get_cert_status(state: State<'_, AppState>) -> CertStatus {
    state.ca.status()
}

#[tauri::command]
pub fn install_root_ca(state: State<'_, AppState>) -> Result<CertStatus, String> {
    let der = state.ca.cert_der();
    win_cert::install_ca_cert(&der)?;
    Ok(state.ca.status())
}

#[tauri::command]
pub fn uninstall_root_ca(state: State<'_, AppState>) -> Result<CertStatus, String> {
    let der = state.ca.cert_der();
    win_cert::uninstall_ca_cert(&der)?;
    Ok(state.ca.status())
}

#[tauri::command]
pub fn regenerate_root_ca(state: State<'_, AppState>) -> Result<CertStatus, String> {
    let old_der = state.ca.cert_der();
    let _ = win_cert::uninstall_ca_cert(&old_der);
    let _ = state.ca.regenerate()?;
    state.proxy_ctx.pinned_bypass_hosts.clear();
    Ok(state.ca.status())
}

#[tauri::command]
pub fn export_root_ca(state: State<'_, AppState>, target_path: String) -> Result<String, String> {
    let pem = state.ca.cert_pem();
    fs::write(&target_path, pem).map_err(|e| format!("导出失败: {e}"))?;
    Ok(target_path)
}

#[tauri::command]
pub async fn update_network_settings(
    state: State<'_, AppState>,
    network: NetworkSettings,
) -> Result<DashboardSnapshot, String> {
    let prev = state.snapshot_settings().network;
    let mut cfg = state.snapshot_settings();
    cfg.network = network;
    let saved = state.save_and_sync(cfg)?;

    if prev.proxy_port != saved.network.proxy_port || prev.proxy_host != saved.network.proxy_host {
        state
            .proxy
            .ensure_started(saved.network.proxy_host.clone(), saved.network.proxy_port)
            .await?;
        if saved.protection_enabled && saved.network.manage_system_proxy {
            win_proxy::enable_system_proxy(
                &state.data_dir,
                &saved.network.proxy_host,
                saved.network.proxy_port,
            )?;
        }
    }
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn set_firefox_enterprise_roots(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<CertStatus, String> {
    win_cert::set_firefox_enterprise_roots(enabled)?;
    Ok(state.ca.status())
}

#[tauri::command]
pub fn clear_pinned_bypass(state: State<'_, AppState>) -> Vec<String> {
    state.proxy_ctx.pinned_bypass_hosts.clear();
    state.proxy_ctx.tls_fail_counts.clear();
    state.proxy_ctx.auto_bypass_https_apps.clear();
    let _ = fs::remove_file(state.data_dir.join("pinned_bypass.json"));
    vec![]
}

#[tauri::command]
pub fn get_managed_apps(state: State<'_, AppState>) -> Vec<ManagedApp> {
    let cfg = state.snapshot_settings();
    let mut map: std::collections::HashMap<String, ManagedApp> = std::collections::HashMap::new();
    for app in cfg.apps {
        map.insert(app.exe_name.to_ascii_lowercase(), app);
    }
    for entry in state.proxy_ctx.discovered_apps.iter() {
        let k = entry.key().clone();
        let d = entry.value();
        map.entry(k)
            .and_modify(|existing| {
                existing.last_seen_ms = existing.last_seen_ms.max(d.last_seen_ms);
                existing.requests_count = existing.requests_count.max(d.requests_count);
                existing.blocked_count = existing.blocked_count.max(d.blocked_count);
            })
            .or_insert_with(|| d.clone());
    }
    let mut out: Vec<ManagedApp> = map.into_values().collect();
    out.sort_by(|a, b| b.requests_count.cmp(&a.requests_count));
    out
}

#[tauri::command]
pub fn update_app_filtering(
    state: State<'_, AppState>,
    exe_name: String,
    exe_path: String,
    filter_traffic: bool,
    filter_https: bool,
) -> Result<Vec<ManagedApp>, String> {
    let mut cfg = state.snapshot_settings();
    if let Some(app) = cfg
        .apps
        .iter_mut()
        .find(|a| a.exe_name.eq_ignore_ascii_case(&exe_name))
    {
        app.filter_traffic = filter_traffic;
        app.filter_https = filter_https;
    } else {
        cfg.apps.push(ManagedApp {
            display_name: exe_name
                .strip_suffix(".exe")
                .or_else(|| exe_name.strip_suffix(".EXE"))
                .unwrap_or(&exe_name)
                .to_string(),
            exe_name: exe_name.clone(),
            exe_path,
            filter_traffic,
            filter_https,
            last_seen_ms: Utc::now().timestamp_millis(),
            requests_count: 0,
            blocked_count: 0,
        });
    }
    state.save_and_sync(cfg)?;
    Ok(get_managed_apps(state))
}

#[tauri::command]
pub fn remove_managed_app(
    state: State<'_, AppState>,
    exe_name: String,
) -> Result<Vec<ManagedApp>, String> {
    let mut cfg = state.snapshot_settings();
    cfg.apps
        .retain(|a| !a.exe_name.eq_ignore_ascii_case(&exe_name));
    state
        .proxy_ctx
        .discovered_apps
        .remove(&exe_name.to_ascii_lowercase());
    state.save_and_sync(cfg)?;
    Ok(get_managed_apps(state))
}

#[tauri::command]
pub fn get_extensions(state: State<'_, AppState>) -> Vec<UserScriptItem> {
    state.snapshot_settings().extensions
}

#[tauri::command]
pub fn toggle_extension(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<Vec<UserScriptItem>, String> {
    let mut cfg = state.snapshot_settings();
    if let Some(ext) = cfg.extensions.iter_mut().find(|e| e.id == id) {
        ext.enabled = enabled;
    }
    let saved = state.save_and_sync(cfg)?;
    Ok(saved.extensions)
}

#[tauri::command]
pub fn save_extension(
    state: State<'_, AppState>,
    id: Option<String>,
    code: String,
    enabled: bool,
) -> Result<Vec<UserScriptItem>, String> {
    let script_id = id.unwrap_or_else(|| format!("ext-{}", Uuid::new_v4().simple()));
    let parsed = parse_userscript(script_id.clone(), &code, None, enabled);
    let mut cfg = state.snapshot_settings();
    if let Some(pos) = cfg.extensions.iter().position(|e| e.id == script_id) {
        let prev_url = cfg.extensions[pos].source_url.clone();
        let mut updated = parsed;
        updated.source_url = prev_url;
        cfg.extensions[pos] = updated;
    } else {
        cfg.extensions.push(parsed);
    }
    let saved = state.save_and_sync(cfg)?;
    Ok(saved.extensions)
}

#[tauri::command]
pub async fn install_extension_url(
    state: State<'_, AppState>,
    url: String,
) -> Result<Vec<UserScriptItem>, String> {
    let cur_cfg = state.snapshot_settings();
    let proxy_url = active_internal_proxy_url(&cur_cfg);
    let code = download_text_direct(url.trim(), proxy_url.as_deref()).await?;
    let id = format!("ext-{}", Uuid::new_v4().simple());
    let parsed = parse_userscript(id, &code, Some(url.trim().to_string()), true);
    let mut cfg = state.snapshot_settings();
    cfg.extensions.push(parsed);
    let saved = state.save_and_sync(cfg)?;
    Ok(saved.extensions)
}

#[tauri::command]
pub fn delete_extension(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<UserScriptItem>, String> {
    let mut cfg = state.snapshot_settings();
    cfg.extensions.retain(|e| e.id != id);
    let saved = state.save_and_sync(cfg)?;
    Ok(saved.extensions)
}

#[tauri::command]
pub fn get_filtering_logs(state: State<'_, AppState>, limit: Option<usize>) -> Vec<FilterLogEvent> {
    state.log_bus.snapshot(limit.unwrap_or(500))
}

#[tauri::command]
pub fn clear_filtering_logs(state: State<'_, AppState>) {
    state.log_bus.clear();
}

#[tauri::command]
pub fn get_statistics(state: State<'_, AppState>, range: String) -> StatisticsBundle {
    state.stats_db.query_bundle(&range)
}

#[tauri::command]
pub fn clear_statistics(state: State<'_, AppState>) {
    state.stats_db.clear();
}

#[tauri::command]
pub fn update_outbound_proxy(
    state: State<'_, AppState>,
    outbound_proxy: OutboundProxySettings,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    cfg.outbound_proxy = outbound_proxy;
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn detect_local_proxy(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let mut cfg = state.snapshot_settings();
    let found = win_proxy::detect_external_system_proxy(
        &state.data_dir,
        &cfg.network.proxy_host,
        cfg.network.proxy_port,
    );
    let resolved = if found.is_some() {
        found
    } else {
        probe_common_local_ports(cfg.network.proxy_port).await
    };
    cfg.outbound_proxy.auto_detected_proxy = resolved.clone();
    state.save_and_sync(cfg)?;
    Ok(resolved)
}

#[tauri::command]
pub async fn test_outbound_proxy(
    state: State<'_, AppState>,
    profile: OutboundProxyProfile,
) -> Result<u64, String> {
    let target = OutboundTarget::from_profile(&profile);
    let res = test_outbound_target(&target).await;
    let mut cfg = state.snapshot_settings();
    if let Some(p) = cfg.outbound_proxy.profiles.iter_mut().find(|x| x.id == profile.id) {
        match &res {
            Ok(ms) => {
                p.last_latency_ms = Some(*ms);
                p.last_error = None;
            }
            Err(err) => {
                p.last_latency_ms = None;
                p.last_error = Some(err.clone());
            }
        }
        let _ = state.save_and_sync(cfg);
    }
    res
}

#[tauri::command]
pub fn import_proxy_uri(
    state: State<'_, AppState>,
    uri: String,
    name: Option<String>,
) -> Result<DashboardSnapshot, String> {
    let target = OutboundTarget::parse_uri(&uri)?;
    let mut cfg = state.snapshot_settings();
    if target.is_self_loop(&cfg.network.proxy_host, cfg.network.proxy_port) {
        return Err("不能将 AdGod 自身监听端口设为上游代理（会造成回环）".into());
    }
    let id = format!("px-{}", Uuid::new_v4().simple());
    let profile = OutboundProxyProfile {
        id: id.clone(),
        name: name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| target.label.clone()),
        protocol: target.protocol,
        host: target.host,
        port: target.port,
        username: target.username,
        password: target.password,
        last_latency_ms: None,
        last_error: None,
    };
    cfg.outbound_proxy.profiles.push(profile);
    cfg.outbound_proxy.selected_profile_id = Some(id);
    if cfg.outbound_proxy.mode == crate::config::models::OutboundMode::Direct
        || cfg.outbound_proxy.mode == crate::config::models::OutboundMode::AutoChain
    {
        cfg.outbound_proxy.mode = crate::config::models::OutboundMode::Global;
    }
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

fn resolve_clash_client(state: &AppState, cfg: &AppSettings) -> ClashApiClient {
    if let Some((url, secret, _)) = state.core_runner.active_controller() {
        ClashApiClient::new(&url, &secret)
    } else {
        ClashApiClient::new(
            &cfg.outbound_proxy.clash_api.controller_url,
            &cfg.outbound_proxy.clash_api.secret,
        )
    }
}

#[tauri::command]
pub async fn import_proxy_subscription(
    state: State<'_, AppState>,
    name: Option<String>,
    url: Option<String>,
    content: Option<String>,
    user_agent: Option<String>,
) -> Result<DashboardSnapshot, String> {
    let sub_id = format!("psub-{}", Uuid::new_v4().simple());
    let cur_cfg = state.snapshot_settings();
    let proxy_url = active_internal_proxy_url(&cur_cfg);
    let fallback_proxy = cur_cfg.outbound_proxy.auto_detected_proxy.clone();
    let fallback_to_direct = cur_cfg.outbound_proxy.fallback_to_direct;

    let clean_url = url.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let clean_ua = user_agent
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let (parsed, usage) = if let Some(ref u) = clean_url {
        fetch_and_parse_subscription_url(
            u,
            &sub_id,
            clean_ua.as_deref(),
            proxy_url.as_deref(),
            fallback_proxy.as_deref(),
            fallback_to_direct,
        )
        .await?
    } else if let Some(c) = content {
        (
            crate::proxy::subscription::parse_subscription_content(&c, Some(&sub_id))?,
            Default::default(),
        )
    } else {
        return Err("请提供订阅 URL 或粘贴节点/YAML 内容".into());
    };

    let sub_name = name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if let Some(ref u) = clean_url {
                url::Url::parse(u)
                    .ok()
                    .and_then(|p| p.host_str().map(String::from))
                    .unwrap_or_else(|| "远程订阅".into())
            } else {
                format!("本地导入 ({} 节点)", parsed.nodes.len())
            }
        });

    let node_count = parsed.nodes.len();
    let sub = ProxySubscription {
        id: sub_id.clone(),
        name: sub_name,
        url: clean_url,
        node_count,
        last_updated: Some(Utc::now().to_rfc3339()),
        last_error: None,
        upload_bytes: usage.upload,
        download_bytes: usage.download,
        total_bytes: usage.total,
        expire_ts: usage.expire,
        enabled: true,
        user_agent: clean_ua,
        format_hint: Some(parsed.format_label),
    };

    let mut cfg = state.snapshot_settings();
    let first_node_id = parsed.nodes.first().map(|n| n.id.clone());
    let first_group_name = parsed.groups.first().map(|g| g.name.clone());

    cfg.outbound_proxy.subscriptions.push(sub);
    cfg.outbound_proxy.nodes.extend(parsed.nodes);
    for g in parsed.groups {
        if let Some(existing) = cfg
            .outbound_proxy
            .groups
            .iter_mut()
            .find(|x| x.name == g.name && x.subscription_id.as_deref() == Some(&sub_id))
        {
            *existing = g;
        } else {
            cfg.outbound_proxy.groups.push(g);
        }
    }
    if cfg.outbound_proxy.selected_node_id.is_none() {
        cfg.outbound_proxy.selected_node_id = first_node_id;
    }
    if cfg.outbound_proxy.selected_group_name.is_none() {
        cfg.outbound_proxy.selected_group_name = first_group_name;
    }

    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn refresh_proxy_subscription(
    state: State<'_, AppState>,
    id: String,
) -> Result<DashboardSnapshot, String> {
    let cur_cfg = state.snapshot_settings();
    let sub_ref = cur_cfg
        .outbound_proxy
        .subscriptions
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| "订阅不存在".to_string())?;
    let sub_url = sub_ref
        .url
        .clone()
        .ok_or_else(|| "该订阅没有配置远程 URL，无法刷新".to_string())?;
    let sub_ua = sub_ref.user_agent.clone();
    let proxy_url = active_internal_proxy_url(&cur_cfg);
    let fallback_proxy = cur_cfg.outbound_proxy.auto_detected_proxy.clone();
    let fallback_to_direct = cur_cfg.outbound_proxy.fallback_to_direct;

    let (parsed, usage) = match fetch_and_parse_subscription_url(
        &sub_url,
        &id,
        sub_ua.as_deref(),
        proxy_url.as_deref(),
        fallback_proxy.as_deref(),
        fallback_to_direct,
    )
    .await
    {
        Ok(res) => res,
        Err(err) => {
            let mut cfg = state.snapshot_settings();
            if let Some(s) = cfg.outbound_proxy.subscriptions.iter_mut().find(|x| x.id == id) {
                s.last_error = Some(err.clone());
            }
            let _ = state.save_and_sync(cfg);
            return Err(err);
        }
    };

    let mut cfg = state.snapshot_settings();
    cfg.outbound_proxy
        .nodes
        .retain(|n| n.subscription_id.as_deref() != Some(&id));
    cfg.outbound_proxy
        .groups
        .retain(|g| g.subscription_id.as_deref() != Some(&id));

    let count = parsed.nodes.len();
    let fmt = parsed.format_label;
    cfg.outbound_proxy.nodes.extend(parsed.nodes);
    cfg.outbound_proxy.groups.extend(parsed.groups);
    if let Some(s) = cfg.outbound_proxy.subscriptions.iter_mut().find(|x| x.id == id) {
        s.node_count = count;
        s.last_updated = Some(Utc::now().to_rfc3339());
        s.last_error = None;
        s.upload_bytes = usage.upload;
        s.download_bytes = usage.download;
        s.total_bytes = usage.total;
        s.expire_ts = usage.expire;
        s.format_hint = Some(fmt);
    }

    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn delete_proxy_subscription(
    state: State<'_, AppState>,
    id: String,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    cfg.outbound_proxy.subscriptions.retain(|s| s.id != id);
    let removed_ids: std::collections::HashSet<String> = cfg
        .outbound_proxy
        .nodes
        .iter()
        .filter(|n| n.subscription_id.as_deref() == Some(&id))
        .map(|n| n.id.clone())
        .collect();
    cfg.outbound_proxy
        .nodes
        .retain(|n| n.subscription_id.as_deref() != Some(&id));
    cfg.outbound_proxy
        .groups
        .retain(|g| g.subscription_id.as_deref() != Some(&id));
    if let Some(ref sel) = cfg.outbound_proxy.selected_node_id {
        if removed_ids.contains(sel) {
            cfg.outbound_proxy.selected_node_id =
                cfg.outbound_proxy.nodes.first().map(|n| n.id.clone());
        }
    }
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn delete_proxy_node(
    state: State<'_, AppState>,
    node_id: String,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    let removed_name = cfg
        .outbound_proxy
        .nodes
        .iter()
        .find(|n| n.id == node_id)
        .map(|n| n.name.clone());
    cfg.outbound_proxy.nodes.retain(|n| n.id != node_id);
    if let Some(name) = removed_name {
        for g in &mut cfg.outbound_proxy.groups {
            g.all.retain(|x| x != &name);
            if g.selected == name {
                g.selected = g.all.first().cloned().unwrap_or_default();
            }
        }
    }
    if cfg.outbound_proxy.selected_node_id.as_deref() == Some(&node_id) {
        cfg.outbound_proxy.selected_node_id =
            cfg.outbound_proxy.nodes.first().map(|n| n.id.clone());
    }
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn select_proxy_node(
    state: State<'_, AppState>,
    group_name: Option<String>,
    node_id: Option<String>,
    node_name: Option<String>,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    let target_name = if let Some(ref nn) = node_name {
        Some(nn.clone())
    } else if let Some(ref nid) = node_id {
        cfg.outbound_proxy
            .nodes
            .iter()
            .find(|n| &n.id == nid)
            .map(|n| n.name.clone())
    } else {
        None
    };

    let active_group = group_name
        .clone()
        .or_else(|| cfg.outbound_proxy.selected_group_name.clone())
        .or_else(|| cfg.outbound_proxy.groups.first().map(|g| g.name.clone()));

    let use_controller = state.core_runner.active_controller().is_some()
        || cfg.outbound_proxy.clash_api.enabled;
    if use_controller {
        if let (Some(g), Some(n)) = (&active_group, &target_name) {
            let api = resolve_clash_client(&state, &cfg);
            api.select_proxy(g, n).await?;
        }
    }

    if let Some(nid) = node_id {
        cfg.outbound_proxy.selected_node_id = Some(nid);
    } else if let Some(ref tn) = target_name {
        if let Some(found) = cfg.outbound_proxy.nodes.iter().find(|n| &n.name == tn) {
            cfg.outbound_proxy.selected_node_id = Some(found.id.clone());
        }
    }
    if let Some(ref g) = active_group {
        cfg.outbound_proxy.selected_group_name = Some(g.clone());
        if let Some(ref tn) = target_name {
            if let Some(grp) = cfg.outbound_proxy.groups.iter_mut().find(|x| &x.name == g) {
                grp.selected = tn.clone();
            }
        }
    }

    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn test_proxy_node_latency(
    state: State<'_, AppState>,
    node_id: Option<String>,
    node_name: Option<String>,
    use_clash_api: bool,
) -> Result<u64, String> {
    let cfg = state.snapshot_settings();
    let core_running = state.core_runner.active_controller().is_some();

    if core_running || use_clash_api {
        let target_name = node_name
            .or_else(|| {
                node_id.as_deref().and_then(|id| {
                    cfg.outbound_proxy
                        .nodes
                        .iter()
                        .find(|n| n.id == id)
                        .map(|n| n.name.clone())
                })
            })
            .ok_or_else(|| "未指定节点名称".to_string())?;
        let api = resolve_clash_client(&state, &cfg);
        let res = api.test_delay(&target_name, 5000).await;
        if let Some(nid) = node_id {
            let mut next_cfg = state.snapshot_settings();
            if let Some(n) = next_cfg.outbound_proxy.nodes.iter_mut().find(|x| x.id == nid) {
                match &res {
                    Ok(ms) => {
                        n.latency_ms = Some(*ms);
                        n.last_error = None;
                    }
                    Err(e) => {
                        n.latency_ms = None;
                        n.last_error = Some(e.clone());
                    }
                }
                let _ = state.save_and_sync(next_cfg);
            }
        }
        return res;
    }

    let nid = node_id.ok_or_else(|| "未指定节点 ID".to_string())?;
    let node = cfg
        .outbound_proxy
        .nodes
        .iter()
        .find(|n| n.id == nid)
        .cloned()
        .ok_or_else(|| "节点不存在".to_string())?;
    let res = if let Some(native) = OutboundTarget::from_node(&node) {
        test_outbound_target(&native).await
    } else {
        test_tcp_latency(&node.server, node.port).await
    };

    let mut next_cfg = state.snapshot_settings();
    if let Some(n) = next_cfg.outbound_proxy.nodes.iter_mut().find(|x| x.id == nid) {
        match &res {
            Ok(ms) => {
                n.latency_ms = Some(*ms);
                n.last_error = None;
            }
            Err(e) => {
                n.latency_ms = None;
                n.last_error = Some(e.clone());
            }
        }
        let _ = state.save_and_sync(next_cfg);
    }
    res
}

#[tauri::command]
pub async fn batch_test_proxy_latencies(
    state: State<'_, AppState>,
    group_name: Option<String>,
    use_clash_api: bool,
) -> Result<Vec<NodeLatencyResult>, String> {
    let cfg = state.snapshot_settings();
    let core_running = state.core_runner.active_controller().is_some();

    if core_running || use_clash_api {
        let api = resolve_clash_client(&state, &cfg);
        let snap = api.fetch_proxies().await?;
        let names: Vec<String> = if let Some(ref gn) = group_name {
            snap.groups
                .iter()
                .find(|g| &g.name == gn)
                .map(|g| {
                    g.all
                        .iter()
                        .filter(|x| !matches!(x.as_str(), "DIRECT" | "REJECT"))
                        .cloned()
                        .collect()
                })
                .unwrap_or_else(|| snap.nodes.iter().map(|n| n.name.clone()).collect())
        } else {
            snap.nodes.iter().map(|n| n.name.clone()).collect()
        };

        let mut results = Vec::new();
        for chunk in names.chunks(8) {
            let mut set = tokio::task::JoinSet::new();
            for name in chunk {
                let c = api.clone();
                let n = name.clone();
                set.spawn(async move {
                    match c.test_delay(&n, 4500).await {
                        Ok(ms) => NodeLatencyResult {
                            key: n,
                            latency_ms: Some(ms),
                            error: None,
                        },
                        Err(e) => NodeLatencyResult {
                            key: n,
                            latency_ms: None,
                            error: Some(e),
                        },
                    }
                });
            }
            while let Some(joined) = set.join_next().await {
                if let Ok(item) = joined {
                    results.push(item);
                }
            }
        }
        return Ok(results);
    }

    let nodes = cfg.outbound_proxy.nodes.clone();
    let mut results = Vec::new();
    for chunk in nodes.chunks(8) {
        let mut set = tokio::task::JoinSet::new();
        for node in chunk {
            let n = node.clone();
            set.spawn(async move {
                let r = if let Some(native) = OutboundTarget::from_node(&n) {
                    test_outbound_target(&native).await
                } else {
                    test_tcp_latency(&n.server, n.port).await
                };
                match r {
                    Ok(ms) => NodeLatencyResult {
                        key: n.id,
                        latency_ms: Some(ms),
                        error: None,
                    },
                    Err(e) => NodeLatencyResult {
                        key: n.id,
                        latency_ms: None,
                        error: Some(e),
                    },
                }
            });
        }
        while let Some(joined) = set.join_next().await {
            if let Ok(item) = joined {
                results.push(item);
            }
        }
    }

    let mut next_cfg = state.snapshot_settings();
    for item in &results {
        if let Some(n) = next_cfg
            .outbound_proxy
            .nodes
            .iter_mut()
            .find(|x| x.id == item.key)
        {
            n.latency_ms = item.latency_ms;
            n.last_error = item.error.clone();
        }
    }
    let _ = state.save_and_sync(next_cfg);
    Ok(results)
}

#[tauri::command]
pub async fn sync_clash_api_proxies(
    state: State<'_, AppState>,
) -> Result<ClashSyncSnapshot, String> {
    let cfg = state.snapshot_settings();
    let api = resolve_clash_client(&state, &cfg);
    let snap = api.fetch_proxies().await?;
    if let Some(port) = snap.mixed_port {
        if state.core_runner.active_controller().is_none() {
            let mut next_cfg = state.snapshot_settings();
            next_cfg.outbound_proxy.clash_api.proxy_port = Some(port);
            let _ = state.save_and_sync(next_cfg);
        }
    }
    Ok(snap)
}

#[tauri::command]
pub async fn set_clash_api_mode(
    state: State<'_, AppState>,
    mode: String,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    let api = resolve_clash_client(&state, &cfg);
    api.set_mode(&mode).await?;
    cfg.outbound_proxy.mode = match mode.to_ascii_lowercase().as_str() {
        "global" => OutboundMode::Global,
        "direct" => OutboundMode::Direct,
        _ => OutboundMode::Rules,
    };
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn get_managed_core_status(state: State<'_, AppState>) -> ManagedCoreStatus {
    let cfg = state.snapshot_settings();
    state.core_runner.status(&state.data_dir, &cfg)
}

#[tauri::command]
pub async fn start_managed_core(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DashboardSnapshot, String> {
    let st = state.inner().clone();
    let mut cfg = st.snapshot_settings();
    st.core_runner.start(&st.data_dir, &cfg).await?;
    cfg.outbound_proxy.managed_core.enabled = true;
    cfg.outbound_proxy.enabled = true;
    if cfg.outbound_proxy.mode == OutboundMode::Direct {
        cfg.outbound_proxy.mode = OutboundMode::Rules;
    }
    st.proxy
        .ensure_started(cfg.network.proxy_host.clone(), cfg.network.proxy_port)
        .await?;
    let saved = st.save_and_sync(cfg)?;
    let _ = sync_system_proxy_for_settings(&st, &saved).await;
    crate::update_tray_visual(&app, saved.protection_enabled, saved.outbound_proxy.enabled);
    let _ = app.emit("proxy-changed", true);
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn stop_managed_core(state: State<'_, AppState>) -> Result<DashboardSnapshot, String> {
    state.core_runner.stop();
    let mut cfg = state.snapshot_settings();
    cfg.outbound_proxy.managed_core.enabled = false;
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub fn export_diagnostics(state: State<'_, AppState>, target_path: String) -> Result<String, String> {
    let snapshot = serde_json::json!({
        "generatedAt": Utc::now().to_rfc3339(),
        "version": env!("CARGO_PKG_VERSION"),
        "certStatus": state.ca.status(),
        "activeSystemProxy": win_proxy::get_active_proxy_server(),
        "totalAdRules": state.adblock.total_rules(),
        "totalDnsRules": state.dns.rule_count(),
        "dnsCache": state.dns.cache_stats(),
        "pinnedHosts": state.proxy_ctx.pinned_bypass_hosts.iter().map(|h| h.key().clone()).collect::<Vec<_>>(),
        "recentLogs": state.log_bus.snapshot(200),
        "stats24h": state.stats_db.query_bundle("24h"),
    });
    let pretty = serde_json::to_string_pretty(&snapshot).map_err(|e| e.to_string())?;
    fs::write(&target_path, pretty).map_err(|e| format!("导出诊断包失败: {e}"))?;
    Ok(target_path)
}
