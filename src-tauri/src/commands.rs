use crate::config::models::{
    AppSettings, BrowsingSecuritySettings, CaptureMode, DnsServerPreset, DnsSettings,
    FilterCategory, FilterSubscription, ManagedApp, NetworkSettings, OutboundProxySettings,
    StealthSettings, UserRuleEntry, UserScriptItem, WebDavSettings,
};
use crate::dns::cache::DnsCacheStats;
use crate::dns::home_import::{
    apply_portable_config_v1, build_adgod_home_preset,
    export_portable_config_v1 as build_portable_config_v1, fetch_home_portable_config_v1,
    parse_home_import_payload as run_parse_home_import_payload,
    parse_portable_config_v1, ApplyHomeImportRequest, HomeImportProfile,
    PortableConfigImportSummary, PortableImportOptions, ADGOD_HOME_PRESET_ID,
};
use crate::dns::upstream::{measure_server_latency, probe_adgod_home as run_probe_adgod_home, AdGodHomeProbeResult};
use crate::engine::browsing_security::TempBypassEntry;
use crate::engine::filter_updater::{download_subscription, download_text_direct};
use crate::engine::userscripts::parse_userscript;
use crate::proxy::ca::CertStatus;
use crate::proxy::outbound::{
    active_internal_proxy_url, detect_running_local_proxy, test_upstream_uri, OutboundTarget,
};
use crate::proxy::windivert::WinDivertStatus;
#[cfg(target_os = "windows")]
use crate::proxy::windivert::{extract_windivert_zip_to, WINDIVERT_RELEASE_ZIP_URL};
use crate::state::AppState;
use crate::system::{webdav, webdav_sync, win_cert, win_dns, win_proxy, win_window};
use crate::telemetry::log_bus::FilterLogEvent;
use crate::telemetry::sqlite::StatisticsBundle;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSnapshot {
    pub platform: String,
    pub settings: AppSettings,
    pub cert_status: CertStatus,
    pub active_system_proxy: Option<String>,
    pub chained_upstream: Option<String>,
    pub extension_integration: crate::bridge::ExtensionIntegrationInfo,
    pub windivert_status: WinDivertStatus,
    pub engine_loading: bool,
    pub total_ad_rules: usize,
    pub total_dns_rules: usize,
    pub dns_cache: DnsCacheStats,
    pub stats_24h: StatisticsBundle,
    pub is_elevated: bool,
    pub autostart_elevated: bool,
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
    let platform = if cfg!(target_os = "macos") {
        "macos".to_string()
    } else if cfg!(target_os = "windows") {
        "windows".to_string()
    } else {
        std::env::consts::OS.to_string()
    };
    DashboardSnapshot {
        platform,
        cert_status: state.ca.status(),
        active_system_proxy: win_proxy::get_active_proxy_server(),
        chained_upstream,
        extension_integration: state.extension_integration_info(),
        windivert_status: state.windivert.status(&state.data_dir),
        engine_loading: state.is_engine_loading(),
        total_ad_rules: state.adblock.total_rules(),
        total_dns_rules: state.dns.rule_count(),
        dns_cache: state.dns.cache_stats(),
        stats_24h: state.stats_db.query_bundle("24h"),
        is_elevated: win_dns::is_elevated(),
        autostart_elevated: crate::system::win_autostart::get_autostart_status().elevated_task,
        data_dir: state.data_dir.to_string_lossy().to_string(),
        pinned_hosts,
        settings,
    }
}

pub async fn apply_capture_mode_for_settings(st: &AppState, saved: &AppSettings) -> Result<(), String> {
    if !saved.protection_enabled {
        st.windivert.stop();
        st.proxy.stop_transparent().await;
        if saved.network.manage_system_proxy {
            let data_dir = st.data_dir.clone();
            tokio::task::spawn_blocking(move || win_proxy::restore_system_proxy(&data_dir))
                .await
                .map_err(|e| format!("恢复系统代理任务失败: {e}"))??;
        }
        return Ok(());
    }

    match saved.network.capture_mode {
        CaptureMode::WinDivert => {
            #[cfg(not(target_os = "windows"))]
            {
                let _ = st;
                return Err("WinDivert 增强接管仅支持 Windows 平台，请在网络设置中切换为系统代理模式。".into());
            }
            #[cfg(target_os = "windows")]
            {
            // Release Windows system proxy before enabling WinDivert kernel reflection
            let data_dir = st.data_dir.clone();
            let _ = tokio::task::spawn_blocking(move || win_proxy::restore_system_proxy(&data_dir))
                .await;

            // Ensure regular local proxy listener is running as loopback NAT target (e.g. 127.0.0.1:18080)
            st.proxy
                .ensure_started(saved.network.proxy_host.clone(), saved.network.proxy_port)
                .await?;

            st.proxy
                .ensure_transparent_started(
                    saved.network.transparent_http_port,
                    saved.network.transparent_https_port,
                    st.windivert.flow_procs.clone(),
                )
                .await?;

            let wd = st.windivert.clone();
            let dd = st.data_dir.clone();
            let block_quic = saved.network.windivert_block_quic;
            let redirect_tcp = saved.network.windivert_redirect_tcp;
            let hp = saved.network.transparent_http_port;
            let hsp = saved.network.transparent_https_port;
            let local_proxy_port = saved.network.proxy_port;
            let upstream_proxy_port =
                crate::proxy::outbound::resolve_loopback_upstream_port(saved);
            let res = tokio::task::spawn_blocking(move || {
                wd.start(
                    &dd,
                    block_quic,
                    redirect_tcp,
                    hp,
                    hsp,
                    local_proxy_port,
                    upstream_proxy_port,
                )
            })
            .await
            .map_err(|e| format!("启动 WinDivert 任务失败: {e}"))?;

            if let Err(err) = res {
                st.proxy.stop_transparent().await;
                return Err(err);
            }
            Ok(())
            }
        }
        CaptureMode::SystemProxy => {
            st.windivert.stop();
            st.proxy.stop_transparent().await;
            if !saved.network.manage_system_proxy {
                return Ok(());
            }
            let data_dir = st.data_dir.clone();
            let host = saved.network.proxy_host.clone();
            let port = saved.network.proxy_port;
            tokio::task::spawn_blocking(move || win_proxy::enable_system_proxy(&data_dir, &host, port))
                .await
                .map_err(|e| format!("设置系统代理任务失败: {e}"))?
        }
    }
}

pub async fn update_due_filters_shared(
    st: &AppState,
    app: Option<&AppHandle>,
    force_all: bool,
) -> Result<usize, String> {
    if st
        .filters_updating
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(0);
    }

    let result = async {
        let mut cfg = st.snapshot_settings();
        let hours = cfg.general.auto_update_filters_hours;
        if !force_all && hours == 0 {
            return Ok(0usize);
        }
        let proxy_url = active_internal_proxy_url(&cfg);
        let now = Utc::now();
        let mut updated_count = 0usize;

        for sub in cfg.ad_blocker.subscriptions.iter_mut() {
            if !sub.enabled || sub.builtin || sub.url.starts_with("builtin://") {
                continue;
            }
            let is_due = if force_all {
                true
            } else {
                match sub.last_updated.as_deref() {
                    None => true,
                    Some("内置") => false,
                    Some(ts) => chrono::DateTime::parse_from_rfc3339(ts)
                        .map(|dt| (now - dt.with_timezone(&Utc)) >= chrono::Duration::hours(hours as i64))
                        .unwrap_or(true),
                }
            };
            if !is_due {
                continue;
            }
            if download_subscription(sub, &st.data_dir, proxy_url.as_deref())
                .await
                .is_ok()
            {
                updated_count += 1;
            }
        }

        if force_all || updated_count > 0 {
            let st_save = st.clone();
            tokio::task::spawn_blocking(move || {
                let _ = st_save.save_light(cfg, false);
                st_save.force_reload_adblock();
            })
            .await
            .map_err(|e| format!("重载规则失败: {e}"))?;
            if let Some(h) = app {
                let _ = h.emit("filters-updated", true);
            }
        }
        Ok(updated_count)
    }
    .await;

    st.filters_updating.store(false, Ordering::SeqCst);
    result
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

    if let Err(err) = apply_capture_mode_for_settings(st, &saved).await {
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
pub fn mark_frontend_ready(state: State<'_, AppState>) {
    state.mark_frontend_ready();
}

#[tauri::command]
pub async fn emergency_reset_proxy(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DashboardSnapshot, String> {
    state.windivert.stop();
    state.proxy.stop_transparent().await;
    win_proxy::force_reset_system_proxy(&state.data_dir)?;
    let mut cfg = state.snapshot_settings();
    cfg.protection_enabled = false;
    cfg.network.capture_mode = CaptureMode::SystemProxy;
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
pub async fn update_all_filters(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DashboardSnapshot, String> {
    update_due_filters_shared(state.inner(), Some(&app), true).await?;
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
    if let Some(pos) = cfg.dns.servers.iter().position(|s| s.id == item.id) {
        cfg.dns.servers[pos] = item;
    } else {
        cfg.dns.servers.push(item);
    }
    state.save_and_sync(cfg)?;
    Ok(get_dashboard_state(state))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyHomeImportResult {
    pub dashboard: DashboardSnapshot,
    pub synced_config: bool,
    pub sync_summary: Option<PortableConfigImportSummary>,
    pub sync_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableConfigImportResult {
    pub dashboard: DashboardSnapshot,
    pub summary: PortableConfigImportSummary,
}

#[tauri::command]
pub async fn probe_adgod_home(
    address: String,
    api_token: Option<String>,
    allow_insecure_tls: bool,
) -> Result<AdGodHomeProbeResult, String> {
    run_probe_adgod_home(&address, api_token.as_deref(), allow_insecure_tls).await
}

#[tauri::command]
pub fn get_pending_home_import(state: State<'_, AppState>) -> Option<String> {
    state.get_pending_home_import()
}

#[tauri::command]
pub fn clear_pending_home_import(state: State<'_, AppState>) {
    state.clear_pending_home_import();
}

#[tauri::command]
pub fn parse_home_import_payload(raw: String) -> Result<HomeImportProfile, String> {
    run_parse_home_import_payload(&raw)
}

#[tauri::command]
pub async fn apply_home_import_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ApplyHomeImportRequest,
) -> Result<ApplyHomeImportResult, String> {
    let preset = build_adgod_home_preset(&request)?;
    let mut synced_config = false;
    let mut fetched_portable = None;
    let mut sync_error = None;

    if request.sync_config {
        if let Some(api_url) = request
            .api_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            match fetch_home_portable_config_v1(
                api_url,
                request.api_token.as_deref(),
                request.allow_insecure_tls,
            )
            .await
            {
                Ok(portable) => {
                    fetched_portable = Some(portable);
                }
                Err(err) => {
                    sync_error = Some(err);
                }
            }
        } else {
            sync_error = Some("缺少 API 地址，已跳过过滤规则同步".into());
        }
    }

    let mut cfg = state.snapshot_settings();
    if let Some(pos) = cfg
        .dns
        .servers
        .iter()
        .position(|s| s.id == ADGOD_HOME_PRESET_ID)
    {
        cfg.dns.servers[pos] = preset;
    } else {
        cfg.dns.servers.push(preset);
    }
    cfg.dns.selected_server_id = ADGOD_HOME_PRESET_ID.to_string();
    cfg.dns.enabled = true;

    let mut sync_summary = None;
    if let Some(ref portable) = fetched_portable {
        let summary =
            apply_portable_config_v1(&mut cfg, portable, PortableImportOptions::for_home_sync());
        synced_config = true;
        sync_summary = Some(summary);
    }

    let st_save = state.inner().clone();
    let saved = tokio::task::spawn_blocking(move || st_save.save_and_sync(cfg))
        .await
        .map_err(|e| format!("保存 Home 配置任务失败: {e}"))??;

    state.dns.start_listener(saved.dns.listen_port).await;
    state.clear_pending_home_import();
    let _ = app.emit("settings-synced", true);

    Ok(ApplyHomeImportResult {
        dashboard: get_dashboard_state(state),
        synced_config,
        sync_summary,
        sync_error,
    })
}

#[tauri::command]
pub fn export_portable_config_v1(
    state: State<'_, AppState>,
    target_path: String,
) -> Result<String, String> {
    let cfg = state.snapshot_settings();
    let portable = build_portable_config_v1(&cfg);
    let pretty = serde_json::to_string_pretty(&portable).map_err(|e| e.to_string())?;
    fs::write(&target_path, pretty).map_err(|e| format!("导出跨端配置失败: {e}"))?;
    Ok(target_path)
}

#[tauri::command]
pub async fn import_portable_config_v1(
    app: AppHandle,
    state: State<'_, AppState>,
    raw_json: String,
) -> Result<PortableConfigImportResult, String> {
    let parsed = parse_portable_config_v1(&raw_json)?;
    let mut cfg = state.snapshot_settings();
    let summary = apply_portable_config_v1(&mut cfg, &parsed, PortableImportOptions::full_merge());
    let st_save = state.inner().clone();
    tokio::task::spawn_blocking(move || st_save.save_and_sync(cfg))
        .await
        .map_err(|e| format!("导入跨端配置任务失败: {e}"))??;
    let _ = app.emit("settings-synced", true);
    Ok(PortableConfigImportResult {
        dashboard: get_dashboard_state(state),
        summary,
    })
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
    }
    if prev.bridge_port != saved.network.bridge_port {
        state
            .bridge
            .ensure_started(saved.network.bridge_port, state.inner().clone(), Some(app))
            .await?;
    }
    let capture_changed = prev.capture_mode != saved.network.capture_mode
        || prev.windivert_block_quic != saved.network.windivert_block_quic
        || prev.windivert_redirect_tcp != saved.network.windivert_redirect_tcp
        || prev.transparent_http_port != saved.network.transparent_http_port
        || prev.transparent_https_port != saved.network.transparent_https_port
        || prev.proxy_port != saved.network.proxy_port
        || prev.proxy_host != saved.network.proxy_host;
    if saved.protection_enabled && capture_changed {
        apply_capture_mode_for_settings(state.inner(), &saved).await?;
    }
    if saved.general.autostart
        && saved.network.capture_mode == CaptureMode::WinDivert
        && win_dns::is_elevated()
    {
        let _ = tokio::task::spawn_blocking(|| {
            crate::system::win_autostart::sync_autostart_if_elevated(true, true);
        })
        .await;
    }
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn configure_autostart(
    state: State<'_, AppState>,
    enabled: bool,
    elevated: bool,
) -> Result<DashboardSnapshot, String> {
    let status = tokio::task::spawn_blocking(move || {
        crate::system::win_autostart::set_autostart(enabled, elevated)
    })
    .await
    .map_err(|e| format!("配置开机启动失败: {e}"))??;
    let mut cfg = state.snapshot_settings();
    cfg.general.autostart = status.enabled;
    let st_save = state.inner().clone();
    let _ = tokio::task::spawn_blocking(move || st_save.save_light(cfg, false)).await;
    Ok(get_dashboard_state(state))
}

#[tauri::command]
pub async fn download_windivert_driver(
    state: State<'_, AppState>,
) -> Result<WinDivertStatus, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = state;
        return Err("WinDivert 增强驱动仅支持 Windows 平台".into());
    }
    #[cfg(target_os = "windows")]
    {
    let cfg = state.snapshot_settings();
    let proxy_url = active_internal_proxy_url(&cfg);
    let mut bytes_opt: Option<Vec<u8>> = None;
    let mut last_err = String::new();

    for use_proxy in [proxy_url.as_deref(), None] {
        let mut builder = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(60))
            .user_agent("AdGod/1.0");
        if let Some(p) = use_proxy {
            if let Ok(pr) = reqwest::Proxy::all(p) {
                builder = builder.proxy(pr);
            } else {
                continue;
            }
        } else {
            builder = builder.no_proxy();
        }
        let Ok(client) = builder.build() else { continue };
        match client.get(WINDIVERT_RELEASE_ZIP_URL).send().await {
            Ok(resp) if resp.status().is_success() => match resp.bytes().await {
                Ok(b) if b.len() > 50_000 => {
                    bytes_opt = Some(b.to_vec());
                    break;
                }
                Ok(_) => last_err = "下载内容不完整".into(),
                Err(e) => last_err = e.to_string(),
            },
            Ok(resp) => last_err = format!("HTTP {}", resp.status()),
            Err(e) => last_err = e.to_string(),
        }
    }

    let zip_bytes = bytes_opt.ok_or_else(|| format!("下载 WinDivert 官方驱动失败: {last_err}"))?;
    let dest = state.data_dir.join("bin");
    tokio::task::spawn_blocking(move || extract_windivert_zip_to(&zip_bytes, &dest))
        .await
        .map_err(|e| format!("解压任务失败: {e}"))??;
    Ok(state.windivert.status(&state.data_dir))
    }
}

#[tauri::command]
pub fn relaunch_as_admin(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::{w, PCWSTR};
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let exe = std::env::current_exe().map_err(|e| format!("获取当前程序路径失败: {e}"))?;
        let exe_w: Vec<u16> = exe
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let _ = win_proxy::restore_system_proxy(&state.data_dir);
        state.windivert.stop();

        let res = unsafe {
            ShellExecuteW(
                None,
                w!("runas"),
                PCWSTR(exe_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res.0 as isize) <= 32 {
            return Err("未获得管理员权限或用户取消了 UAC 提示".into());
        }
        app.exit(0);
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, state);
        Err("仅支持 Windows 平台".into())
    }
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
    state.log_bus.subscribe(limit.unwrap_or(500))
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
pub async fn update_outbound_proxy(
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
    let saved = state.save_and_sync(cfg)?;
    if saved.protection_enabled
        && saved.network.capture_mode == CaptureMode::WinDivert
        && crate::proxy::outbound::resolve_loopback_upstream_port(&saved)
            != state.windivert.current_intercepted_proxy_port()
    {
        let _ = apply_capture_mode_for_settings(state.inner(), &saved).await;
    }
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
    let saved = state.save_and_sync(cfg)?;
    if saved.protection_enabled
        && saved.network.capture_mode == CaptureMode::WinDivert
        && crate::proxy::outbound::resolve_loopback_upstream_port(&saved)
            != state.windivert.current_intercepted_proxy_port()
    {
        let _ = apply_capture_mode_for_settings(state.inner(), &saved).await;
    }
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
    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("/usr/bin/open");
        if select_file {
            cmd.arg("-R");
        }
        cmd.arg(&path);
        cmd.spawn()
            .map_err(|e| format!("无法打开 Finder：{e}"))?;
        return Ok(());
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = select_file;
        Err("当前系统暂不支持直接打开路径".into())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavBackupResult {
    pub file_name: String,
    pub encrypted: bool,
    pub size_bytes: usize,
    pub deleted_old_count: usize,
    pub uploaded_at: String,
    pub retention_warning: Option<String>,
    pub dashboard: DashboardSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavRestoreResult {
    pub file_name: String,
    pub source_app: String,
    pub encrypted: bool,
    pub summary: PortableConfigImportSummary,
    pub desktop_section_applied: bool,
    pub dashboard: DashboardSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavDeleteResult {
    pub file_name: String,
    pub deleted: bool,
}

struct AtomicFlagGuard(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Drop for AtomicFlagGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub async fn run_webdav_backup_shared(
    st: &AppState,
    app: Option<&AppHandle>,
) -> Result<webdav::BackupUploadOutcome, String> {
    if st
        .webdav_backing_up
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("WEBDAV_BACKUP_BUSY: 正在执行 WebDAV 备份，请稍候".into());
    }
    let _guard = AtomicFlagGuard(st.webdav_backing_up.clone());

    let snapshot = st.snapshot_settings();
    let dav_cfg = snapshot.webdav.clone();
    let result = webdav::upload_backup(&snapshot, &dav_cfg).await;

    let mut latest = st.snapshot_settings();
    match &result {
        Ok(outcome) => {
            latest.webdav.last_backup_at = Some(outcome.uploaded_at.clone());
            latest.webdav.last_backup_status = Some("ok".to_string());
            latest.webdav.last_backup_error = outcome.retention_warning.clone();
        }
        Err(err) => {
            latest.webdav.last_backup_status = Some("error".to_string());
            latest.webdav.last_backup_error = Some(webdav::redact_secret(err, &dav_cfg));
        }
    }
    let st_save = st.clone();
    let _ = tokio::task::spawn_blocking(move || st_save.save_light(latest, false)).await;
    if let Some(h) = app {
        let _ = h.emit("settings-synced", true);
    }
    result.map_err(|e| webdav::redact_secret(&e, &dav_cfg))
}

#[tauri::command]
pub fn update_webdav_settings(
    state: State<'_, AppState>,
    webdav: WebDavSettings,
) -> Result<DashboardSnapshot, String> {
    let mut validated = webdav::validate_webdav_settings(&webdav, false)?;
    let mut cfg = state.snapshot_settings();
    let remote_changed = cfg.webdav.server_url != validated.server_url
        || cfg.webdav.remote_dir != validated.remote_dir;
    // Preserve backend-managed backup telemetry fields when saving form config
    validated.last_backup_at = cfg.webdav.last_backup_at.clone();
    validated.last_backup_status = cfg.webdav.last_backup_status.clone();
    validated.last_backup_error = cfg.webdav.last_backup_error.clone();
    // Preserve stable device ID and sync telemetry unless remote target changed
    if validated.sync_device_id.trim().is_empty() {
        validated.sync_device_id = cfg.webdav.sync_device_id.clone();
    }
    if remote_changed {
        validated.last_sync_at = None;
        validated.last_sync_status = None;
        validated.last_sync_error = None;
        validated.last_sync_revision = 0;
        validated.last_sync_etag = None;
        state.clear_webdav_sync_dirty();
    } else {
        validated.last_sync_at = cfg.webdav.last_sync_at.clone();
        validated.last_sync_status = cfg.webdav.last_sync_status.clone();
        validated.last_sync_error = cfg.webdav.last_sync_error.clone();
        validated.last_sync_revision = cfg.webdav.last_sync_revision;
        validated.last_sync_etag = cfg.webdav.last_sync_etag.clone();
    }
    cfg.webdav = validated;
    state.save_light(cfg, false)?;
    Ok(get_dashboard_state(state))
}

pub async fn run_webdav_sync_shared(
    st: &AppState,
    app: Option<&AppHandle>,
    password_override: Option<&str>,
) -> Result<webdav_sync::WebDavSyncResult, String> {
    if st
        .webdav_backing_up
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("WEBDAV_BACKUP_BUSY: 正在执行 WebDAV 同步或备份，请稍候".into());
    }
    let _guard = AtomicFlagGuard(st.webdav_backing_up.clone());

    let snapshot = st.snapshot_settings();
    let dav_cfg = snapshot.webdav.clone();
    let data_dir = st.data_dir.clone();
    let outcome_res =
        webdav_sync::run_sync(&data_dir, &snapshot, &dav_cfg, password_override).await;

    match outcome_res {
        Ok(outcome) => {
            let applied_local = outcome.result.applied_local;
            let result = outcome.result;
            let mut next = outcome
                .updated_settings
                .unwrap_or_else(|| st.snapshot_settings());
            // Keep latest local webdav config intact, updating only sync telemetry
            let mut latest_dav = st.snapshot_settings().webdav;
            latest_dav.sync_device_id = outcome.device_id;
            latest_dav.last_sync_at = Some(result.synced_at.clone());
            latest_dav.last_sync_status = Some("ok".to_string());
            latest_dav.last_sync_error = None;
            latest_dav.last_sync_revision = result.revision;
            latest_dav.last_sync_etag = outcome.etag;
            next.webdav = latest_dav;

            let st_save = st.clone();
            if applied_local {
                let _ = tokio::task::spawn_blocking(move || st_save.save_and_sync_without_dirty(next))
                    .await;
            } else {
                let _ = tokio::task::spawn_blocking(move || st_save.save_light(next, false)).await;
            }
            if let Some(h) = app {
                let _ = h.emit("settings-synced", true);
                if applied_local {
                    let _ = h.emit("settings-updated", true);
                }
            }
            Ok(result)
        }
        Err(err) => {
            let safe_err = webdav::redact_secret(&err, &dav_cfg);
            let mut latest = st.snapshot_settings();
            latest.webdav.last_sync_status = Some("error".to_string());
            latest.webdav.last_sync_error = Some(safe_err.clone());
            let st_save = st.clone();
            let _ = tokio::task::spawn_blocking(move || st_save.save_light(latest, false)).await;
            if let Some(h) = app {
                let _ = h.emit("settings-synced", true);
            }
            Err(safe_err)
        }
    }
}

#[tauri::command]
pub async fn webdav_sync_now(
    app: AppHandle,
    state: State<'_, AppState>,
    encryption_password: Option<String>,
) -> Result<webdav_sync::WebDavSyncResult, String> {
    state.clear_webdav_sync_dirty();
    run_webdav_sync_shared(
        state.inner(),
        Some(&app),
        encryption_password.as_deref(),
    )
    .await
}

#[tauri::command]
pub fn webdav_reset_sync_baseline(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    webdav_sync::delete_baseline(&state.data_dir)?;
    state.clear_webdav_sync_dirty();
    let mut cfg = state.snapshot_settings();
    cfg.webdav.last_sync_at = None;
    cfg.webdav.last_sync_status = None;
    cfg.webdav.last_sync_error = None;
    cfg.webdav.last_sync_revision = 0;
    cfg.webdav.last_sync_etag = None;
    state.save_light(cfg, false)?;
    let _ = app.emit("settings-synced", true);
    Ok(())
}

#[tauri::command]
pub async fn test_webdav_connection(
    state: State<'_, AppState>,
    webdav_cfg: Option<WebDavSettings>,
) -> Result<webdav::WebDavTestResponse, String> {
    let snapshot = state.snapshot_settings();
    let target = webdav_cfg.unwrap_or_else(|| snapshot.webdav.clone());
    let proxy_url = active_internal_proxy_url(&snapshot);
    webdav::test_connection(&target, proxy_url.as_deref()).await
}

#[tauri::command]
pub async fn webdav_backup_now(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<WebDavBackupResult, String> {
    let outcome = run_webdav_backup_shared(state.inner(), Some(&app)).await?;
    Ok(WebDavBackupResult {
        file_name: outcome.file_name,
        encrypted: outcome.encrypted,
        size_bytes: outcome.size_bytes,
        deleted_old_count: outcome.deleted_old_count,
        uploaded_at: outcome.uploaded_at,
        retention_warning: outcome.retention_warning,
        dashboard: get_dashboard_state(state),
    })
}

#[tauri::command]
pub async fn webdav_list_backups(
    state: State<'_, AppState>,
) -> Result<Vec<webdav::WebDavBackupEntry>, String> {
    let snapshot = state.snapshot_settings();
    let proxy_url = active_internal_proxy_url(&snapshot);
    webdav::list_remote_backups(&snapshot.webdav, proxy_url.as_deref()).await
}

#[tauri::command]
pub async fn webdav_restore_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    file_name: String,
    decryption_password: Option<String>,
) -> Result<WebDavRestoreResult, String> {
    let mut cfg = state.snapshot_settings();
    let prev_dns_enabled = cfg.dns.enabled;
    let dav_cfg = cfg.webdav.clone();
    let proxy_url = active_internal_proxy_url(&cfg);

    let outcome = webdav::download_and_apply_backup(
        &mut cfg,
        &dav_cfg,
        proxy_url.as_deref(),
        &file_name,
        decryption_password.as_deref(),
    )
    .await?;

    let st_save = state.inner().clone();
    let saved = tokio::task::spawn_blocking(move || st_save.save_and_sync(cfg))
        .await
        .map_err(|e| format!("保存恢复配置任务失败: {e}"))??;

    if prev_dns_enabled != saved.dns.enabled {
        if saved.dns.enabled {
            state.dns.start_listener(saved.dns.listen_port).await;
        } else {
            state.dns.stop_listener();
        }
    }
    let theme_str = match saved.general.theme {
        crate::config::models::ThemeMode::Dark => "dark",
        crate::config::models::ThemeMode::Light => "light",
        crate::config::models::ThemeMode::System => "system",
    };
    if let Some(win) = app.get_webview_window("main") {
        win_window::update_window_theme(&win, theme_str);
    }
    let _ = app.emit("settings-synced", true);

    Ok(WebDavRestoreResult {
        file_name: outcome.file_name,
        source_app: outcome.source_app,
        encrypted: outcome.encrypted,
        summary: outcome.summary,
        desktop_section_applied: outcome.desktop_section_applied,
        dashboard: get_dashboard_state(state),
    })
}

#[tauri::command]
pub async fn webdav_delete_backup(
    state: State<'_, AppState>,
    file_name: String,
) -> Result<WebDavDeleteResult, String> {
    let snapshot = state.snapshot_settings();
    let proxy_url = active_internal_proxy_url(&snapshot);
    let deleted_name =
        webdav::delete_remote_backup(&snapshot.webdav, proxy_url.as_deref(), &file_name).await?;
    Ok(WebDavDeleteResult {
        file_name: deleted_name,
        deleted: true,
    })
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
