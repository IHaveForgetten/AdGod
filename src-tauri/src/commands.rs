use crate::config::models::{
    AppSettings, BrowsingSecuritySettings, DnsServerPreset, DnsSettings, FilterCategory,
    FilterSubscription, ManagedApp, NetworkSettings, OutboundProxySettings, StealthSettings,
    UserRuleEntry, UserScriptItem,
};
use crate::dns::cache::DnsCacheStats;
use crate::dns::upstream::measure_server_latency;
use crate::engine::browsing_security::TempBypassEntry;
use crate::engine::filter_updater::{download_subscription, download_text_direct};
use crate::engine::userscripts::parse_userscript;
use crate::proxy::ca::CertStatus;
use crate::proxy::outbound::{
    active_internal_proxy_url, detect_running_local_proxy, test_upstream_uri, OutboundTarget,
};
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
    pub chained_upstream: Option<String>,
    pub extension_integration: crate::bridge::ExtensionIntegrationInfo,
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
    let chained_upstream =
        crate::proxy::outbound::resolve_active_target(&settings).map(|t| t.label);
    DashboardSnapshot {
        cert_status: state.ca.status(),
        active_system_proxy: win_proxy::get_active_proxy_server(),
        chained_upstream,
        extension_integration: state.extension_integration_info(),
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
    let need_proxy = saved.protection_enabled;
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

pub async fn toggle_protection_shared(
    app: &AppHandle,
    st: &AppState,
    enabled: bool,
) -> Result<AppSettings, String> {
    let mut cfg = st.snapshot_settings();
    if enabled {
        // Detect any running local proxy (system proxy OR common ports) BEFORE taking over Windows proxy
        if cfg.outbound_proxy.auto_chain && cfg.outbound_proxy.manual_proxy.trim().is_empty() {
            let detected = detect_running_local_proxy(
                &st.data_dir,
                &cfg.network.proxy_host,
                cfg.network.proxy_port,
            )
            .await;
            cfg.outbound_proxy.auto_detected_proxy = detected;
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

    if let Err(err) = sync_system_proxy_for_settings(st, &saved).await {
        if enabled {
            let mut rollback = saved;
            rollback.protection_enabled = false;
            let st_rb = st.clone();
            let _ = tokio::task::spawn_blocking(move || st_rb.save_light(rollback, false)).await;
        }
        return Err(err);
    }

    crate::update_tray_visual(app, saved.protection_enabled);
    let _ = app.emit("protection-changed", saved.protection_enabled);
    Ok(saved)
}

#[tauri::command]
pub async fn toggle_protection(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<DashboardSnapshot, String> {
    toggle_protection_shared(&app, state.inner(), enabled).await?;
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
    win_proxy::force_reset_system_proxy(&state.data_dir)?;
    let mut cfg = state.snapshot_settings();
    cfg.protection_enabled = false;
    let saved = state.save_and_sync(cfg)?;
    crate::update_tray_visual(&app, saved.protection_enabled);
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
    app: AppHandle,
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
    if prev.bridge_port != saved.network.bridge_port {
        state
            .bridge
            .ensure_started(saved.network.bridge_port, state.inner().clone(), Some(app))
            .await?;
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
    mut outbound_proxy: OutboundProxySettings,
) -> Result<DashboardSnapshot, String> {
    let mut cfg = state.snapshot_settings();
    let trimmed = outbound_proxy.manual_proxy.trim().to_string();
    if !trimmed.is_empty() {
        let target = OutboundTarget::parse_uri(&trimmed)?;
        if target.is_self_loop(&cfg.network.proxy_host, cfg.network.proxy_port) {
            return Err("不能将 AdGod 自身监听端口设为上游代理（会造成回环）".into());
        }
        outbound_proxy.manual_proxy = target.label;
    } else {
        outbound_proxy.manual_proxy.clear();
    }
    outbound_proxy.auto_detected_proxy = cfg.outbound_proxy.auto_detected_proxy.clone();
    cfg.outbound_proxy = outbound_proxy;
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn detect_local_proxy(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let mut cfg = state.snapshot_settings();
    let resolved = detect_running_local_proxy(
        &state.data_dir,
        &cfg.network.proxy_host,
        cfg.network.proxy_port,
    )
    .await;
    cfg.outbound_proxy.auto_detected_proxy = resolved.clone();
    state.save_and_sync(cfg)?;
    Ok(resolved)
}

#[tauri::command]
pub async fn test_upstream_proxy(
    state: State<'_, AppState>,
    uri: String,
) -> Result<u64, String> {
    let cfg = state.snapshot_settings();
    test_upstream_uri(&uri, &cfg.network.proxy_host, cfg.network.proxy_port).await
}

#[tauri::command]
pub fn open_local_path(path: String, select_file: bool) -> Result<(), String> {
    let target = std::path::Path::new(&path);
    if !target.exists() {
        return Err(format!("路径不存在：{path}"));
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("explorer.exe");
        if select_file {
            cmd.arg(format!("/select,{path}"));
        } else {
            cmd.arg(&path);
        }
        cmd.spawn()
            .map_err(|e| format!("无法打开资源管理器：{e}"))?;
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = select_file;
        Err("当前系统暂不支持直接打开路径".into())
    }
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
