use crate::auth::{AuthIdentity, AuthManager, SESSION_COOKIE_NAME};
use crate::config::models::{
    BlockingMode, DnsRewrite, FilterListEntry, HomeConfig, PersistentClient, SafeSearchConfig,
    UpstreamMode, APP_NAME, APP_VERSION,
};
use crate::dns::client::ClientIdentity;
use crate::dns::filter::FilterDecision;
use crate::dns::protection::BLOCKED_SERVICES_CATALOG;
use crate::tls::{generate_self_signed_cert, validate_pem_material};
use crate::web::{extract_peer_ip, AppState};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use serde::Deserialize;
use std::collections::HashMap;
use uuid::Uuid;

fn require_auth(state: &AppState, headers: &HeaderMap) -> Result<AuthIdentity, Response> {
    let cfg = state.config.snapshot();
    if !cfg.initialized {
        return Err((
            StatusCode::PRECONDITION_FAILED,
            Json(serde_json::json!({ "error": "Not initialized", "needsSetup": true })),
        )
            .into_response());
    }
    let cookie = headers.get("cookie").and_then(|v| v.to_str().ok());
    let auth = headers.get("authorization").and_then(|v| v.to_str().ok());
    state
        .auth
        .authenticate(&cfg.auth, cookie, auth)
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": "Authentication required" })),
            )
                .into_response()
        })
}

fn require_admin(state: &AppState, headers: &HeaderMap) -> Result<AuthIdentity, Response> {
    let id = require_auth(state, headers)?;
    if !id.is_admin() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Admin permission required" })),
        )
            .into_response());
    }
    Ok(id)
}

fn err_resp(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({ "ok": false, "error": msg.into() }))).into_response()
}

// ── Auth ────────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct LoginRequest {
    pub name: String,
    pub password: String,
}

pub async fn login(
    State(state): State<AppState>,
    peer: axum::http::Extensions,
    Json(req): Json<LoginRequest>,
) -> impl IntoResponse {
    let peer_ip = extract_peer_ip(&peer);
    if !state.auth.check_login_allowed(peer_ip) {
        return err_resp(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many failed attempts; try again later",
        );
    }
    let cfg = state.config.snapshot();
    if !state.auth.verify_user(&cfg.auth, req.name.trim(), &req.password) {
        state.auth.record_login_failure(peer_ip);
        return err_resp(StatusCode::UNAUTHORIZED, "Invalid username or password");
    }
    state.auth.clear_login_failures(peer_ip);
    let token = state
        .auth
        .create_session(req.name.trim(), cfg.http.session_ttl_hours);
    let cookie = format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}",
        cfg.http.session_ttl_hours * 3600
    );
    let mut resp = Json(serde_json::json!({ "ok": true, "name": req.name.trim() })).into_response();
    if let Ok(val) = cookie.parse() {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    resp
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Some(cookies) = headers.get("cookie").and_then(|v| v.to_str().ok()) {
        for part in cookies.split(';') {
            let mut it = part.trim().splitn(2, '=');
            if it.next() == Some(SESSION_COOKIE_NAME) {
                if let Some(tok) = it.next() {
                    state.auth.delete_session(tok.trim());
                }
            }
        }
    }
    let clear = format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0");
    let mut resp = Json(serde_json::json!({ "ok": true })).into_response();
    if let Ok(val) = clear.parse() {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    resp
}

pub async fn auth_me(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let cfg = state.config.snapshot();
    if !cfg.initialized {
        return Json(serde_json::json!({
            "initialized": false,
            "authenticated": false,
            "language": cfg.ui.language,
            "theme": cfg.ui.theme,
            "version": APP_VERSION,
            "name": APP_NAME,
        }))
        .into_response();
    }
    let cookie = headers.get("cookie").and_then(|v| v.to_str().ok());
    let auth = headers.get("authorization").and_then(|v| v.to_str().ok());
    match state.auth.authenticate(&cfg.auth, cookie, auth) {
        Some(id) => Json(serde_json::json!({
            "initialized": true,
            "authenticated": true,
            "name": id.name(),
            "isAdmin": id.is_admin(),
            "language": cfg.ui.language,
            "theme": cfg.ui.theme,
            "version": APP_VERSION,
            "appName": APP_NAME,
        }))
        .into_response(),
        None => Json(serde_json::json!({
            "initialized": true,
            "authenticated": false,
            "language": cfg.ui.language,
            "theme": cfg.ui.theme,
            "version": APP_VERSION,
            "appName": APP_NAME,
        }))
        .into_response(),
    }
}

// ── Status & Protection ─────────────────────────────────────────────────────

pub async fn get_status(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    let cfg = state.config.snapshot();
    let cache = state.pipeline.cache.stats();
    let local_ips: Vec<String> = if_addrs::get_if_addrs()
        .map(|list| {
            list.into_iter()
                .filter(|i| !i.is_loopback())
                .map(|i| i.ip().to_string())
                .collect()
        })
        .unwrap_or_default();
    Json(serde_json::json!({
        "name": APP_NAME,
        "version": APP_VERSION,
        "running": cfg.initialized,
        "protectionEnabled": cfg.filtering.protection_enabled,
        "filteringEnabled": cfg.filtering.filtering_enabled,
        "safeBrowsingEnabled": cfg.filtering.safe_browsing_enabled,
        "parentalEnabled": cfg.filtering.parental_enabled,
        "safeSearchEnabled": cfg.filtering.safe_search.enabled,
        "dnsAddresses": cfg.dns.bind_hosts,
        "dnsPort": cfg.dns.port,
        "httpAddress": cfg.http.address,
        "localIps": local_ips,
        "language": cfg.ui.language,
        "theme": cfg.ui.theme,
        "rulesCount": state.pipeline.filter.rule_count(),
        "cache": cache,
        "tlsEnabled": cfg.tls.enabled,
        "tlsServerName": cfg.tls.server_name,
        "tlsSelfSigned": crate::web::client_import::is_tls_self_signed(&cfg, &state.tls),
        "doqSupported": cfg!(feature = "doq"),
    }))
    .into_response()
}

#[derive(Deserialize)]
pub struct ProtectionToggle {
    pub enabled: bool,
}

pub async fn set_protection(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ProtectionToggle>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match state
        .config
        .update(|c| c.filtering.protection_enabled = req.enabled)
        .await
    {
        Ok(_) => Json(serde_json::json!({ "ok": true, "protectionEnabled": req.enabled })).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

// ── Stats & Query Log ───────────────────────────────────────────────────────

pub async fn get_stats(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    let range = params
        .get("range")
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "24h" | "7d" | "30d" | "all"))
        .unwrap_or_else(|| "24h".to_string());
    let bundle = state.pipeline.stats_db.query_bundle(&range);
    Json(bundle).into_response()
}

pub async fn reset_stats(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    state.pipeline.stats_db.clear();
    Json(serde_json::json!({ "ok": true })).into_response()
}

pub async fn get_querylog(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    let limit = params
        .get("limit")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(100);
    let offset = params
        .get("offset")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0);
    let search = params.get("search").map(|s| s.as_str());
    let status = params.get("response_status").map(|s| s.as_str());
    let client = params.get("client").map(|s| s.as_str());
    let resp = state.pipeline.querylog.query(search, status, client, limit, offset);
    Json(resp).into_response()
}

pub async fn clear_querylog(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    state.pipeline.querylog.clear();
    Json(serde_json::json!({ "ok": true })).into_response()
}

// ── DNS Config & Cache ──────────────────────────────────────────────────────

pub async fn get_dns_info(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    let cfg = state.config.snapshot();
    Json(serde_json::json!({
        "config": cfg.dns,
        "cache": state.pipeline.cache.stats(),
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsConfigUpdate {
    pub bind_hosts: Option<Vec<String>>,
    pub port: Option<u16>,
    pub ratelimit: Option<u32>,
    pub ratelimit_whitelist: Option<Vec<String>>,
    pub refuse_any: Option<bool>,
    pub enable_dnssec: Option<bool>,
    pub disable_ipv6: Option<bool>,
    pub blocking_mode: Option<BlockingMode>,
    pub blocking_ipv4: Option<String>,
    pub blocking_ipv6: Option<String>,
    pub blocked_response_ttl: Option<u32>,
    pub upstream_dns: Option<Vec<String>>,
    pub upstream_mode: Option<UpstreamMode>,
    pub bootstrap_dns: Option<Vec<String>>,
    pub fallback_dns: Option<Vec<String>>,
    pub upstream_proxy: Option<String>,
    pub upstream_timeout_secs: Option<u64>,
    pub cache_enabled: Option<bool>,
    pub cache_size: Option<usize>,
    pub cache_ttl_min: Option<u32>,
    pub cache_ttl_max: Option<u32>,
    pub cache_optimistic: Option<bool>,
    pub edns_client_subnet_enabled: Option<bool>,
    pub edns_client_subnet_custom_ip: Option<String>,
    pub use_private_ptr_resolvers: Option<bool>,
    pub local_ptr_upstreams: Option<Vec<String>>,
}

pub async fn set_dns_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DnsConfigUpdate>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let prev = state.config.snapshot();
    let req_had_upstream = req.upstream_dns.is_some();
    let mut need_restart = false;
    if let Some(p) = req.port {
        if p != prev.dns.port {
            need_restart = true;
        }
    }
    if let Some(ref bh) = req.bind_hosts {
        if *bh != prev.dns.bind_hosts {
            need_restart = true;
        }
    }

    let saved = match state
        .config
        .update(|c| {
            let d = &mut c.dns;
            if let Some(v) = req.bind_hosts { d.bind_hosts = v; }
            if let Some(v) = req.port { d.port = v; }
            if let Some(v) = req.ratelimit { d.ratelimit = v; }
            if let Some(v) = req.ratelimit_whitelist { d.ratelimit_whitelist = v; }
            if let Some(v) = req.refuse_any { d.refuse_any = v; }
            if let Some(v) = req.enable_dnssec { d.enable_dnssec = v; }
            if let Some(v) = req.disable_ipv6 { d.disable_ipv6 = v; }
            if let Some(v) = req.blocking_mode { d.blocking_mode = v; }
            if let Some(v) = req.blocking_ipv4 { d.blocking_ipv4 = v; }
            if let Some(v) = req.blocking_ipv6 { d.blocking_ipv6 = v; }
            if let Some(v) = req.blocked_response_ttl { d.blocked_response_ttl = v; }
            if let Some(v) = req.upstream_dns { d.upstream_dns = v; }
            if let Some(v) = req.upstream_mode { d.upstream_mode = v; }
            if let Some(v) = req.bootstrap_dns { d.bootstrap_dns = v; }
            if let Some(v) = req.fallback_dns { d.fallback_dns = v; }
            if let Some(v) = req.upstream_proxy { d.upstream_proxy = v; }
            if let Some(v) = req.upstream_timeout_secs { d.upstream_timeout_secs = v; }
            if let Some(v) = req.cache_enabled { d.cache_enabled = v; }
            if let Some(v) = req.cache_size { d.cache_size = v; }
            if let Some(v) = req.cache_ttl_min { d.cache_ttl_min = v; }
            if let Some(v) = req.cache_ttl_max { d.cache_ttl_max = v; }
            if let Some(v) = req.cache_optimistic { d.cache_optimistic = v; }
            if let Some(v) = req.edns_client_subnet_enabled { d.edns_client_subnet_enabled = v; }
            if let Some(v) = req.edns_client_subnet_custom_ip { d.edns_client_subnet_custom_ip = v; }
            if let Some(v) = req.use_private_ptr_resolvers { d.use_private_ptr_resolvers = v; }
            if let Some(v) = req.local_ptr_upstreams { d.local_ptr_upstreams = v; }
        })
        .await
    {
        Ok(s) => s,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    };

    state.pipeline.reload_from_config();
    if req_had_upstream && saved.webdav.sync_scope.dns_upstreams {
        state.mark_sync_dirty();
    }
    if need_restart {
        if let Err(e) = state.dns_server.restart().await {
            return err_resp(StatusCode::CONFLICT, format!("Saved, but DNS restart failed: {e}"));
        }
    }
    Json(serde_json::json!({ "ok": true, "config": saved.dns, "restarted": need_restart })).into_response()
}

#[derive(Deserialize)]
pub struct TestUpstreamsReq {
    pub upstream_dns: Vec<String>,
}

pub async fn test_upstreams(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<TestUpstreamsReq>,
) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    let results = state.pipeline.upstream.test_upstreams(&req.upstream_dns).await;
    Json(serde_json::json!({ "results": results })).into_response()
}

pub async fn cache_clear(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    state.pipeline.cache.clear();
    Json(serde_json::json!({ "ok": true })).into_response()
}

// ── Filtering, Rules, Rewrites, Services ────────────────────────────────────

pub async fn get_filtering_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    let cfg = state.config.snapshot();
    Json(serde_json::json!({
        "enabled": cfg.filtering.filtering_enabled,
        "intervalHours": cfg.filtering.filter_update_interval_hours,
        "filters": cfg.filtering.filters,
        "whitelistFilters": cfg.filtering.whitelist_filters,
        "userRules": cfg.filtering.user_rules,
        "rewrites": cfg.filtering.rewrites,
        "safeBrowsingEnabled": cfg.filtering.safe_browsing_enabled,
        "parentalEnabled": cfg.filtering.parental_enabled,
        "safeSearch": cfg.filtering.safe_search,
        "blockedServices": cfg.filtering.blocked_services,
        "servicesCatalog": BLOCKED_SERVICES_CATALOG,
        "totalRules": state.pipeline.filter.rule_count(),
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilteringConfigReq {
    pub enabled: Option<bool>,
    pub interval_hours: Option<u32>,
    pub safe_browsing_enabled: Option<bool>,
    pub parental_enabled: Option<bool>,
    pub safe_search: Option<SafeSearchConfig>,
    pub blocked_services: Option<Vec<String>>,
}

pub async fn set_filtering_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<FilteringConfigReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match state
        .config
        .update(|c| {
            if let Some(v) = req.enabled { c.filtering.filtering_enabled = v; }
            if let Some(v) = req.interval_hours { c.filtering.filter_update_interval_hours = v; }
            if let Some(v) = req.safe_browsing_enabled { c.filtering.safe_browsing_enabled = v; }
            if let Some(v) = req.parental_enabled { c.filtering.parental_enabled = v; }
            if let Some(v) = req.safe_search { c.filtering.safe_search = v; }
            if let Some(v) = req.blocked_services { c.filtering.blocked_services = v; }
        })
        .await
    {
        Ok(_) => Json(serde_json::json!({ "ok": true })).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct AddFilterUrlReq {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub whitelist: bool,
}

pub async fn add_filter_url(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AddFilterUrlReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let url = req.url.trim().to_string();
    if url.is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "URL is required");
    }
    let entry = FilterListEntry {
        id: Uuid::new_v4().to_string(),
        name: if req.name.trim().is_empty() { url.clone() } else { req.name.trim().to_string() },
        url,
        enabled: true,
        builtin: false,
        rules_count: 0,
        last_updated: None,
        last_error: None,
        etag: None,
    };
    let id = entry.id.clone();
    let res = state
        .config
        .update(|c| {
            if req.whitelist {
                c.filtering.whitelist_filters.push(entry);
            } else {
                c.filtering.filters.push(entry);
            }
        })
        .await;
    if let Err(e) = res {
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    let _ = state
        .filter_store
        .refresh_all(&state.config, &state.pipeline.filter, req.whitelist)
        .await;
    if !req.whitelist {
        state.mark_sync_dirty();
    }
    Json(serde_json::json!({ "ok": true, "id": id })).into_response()
}

#[derive(Deserialize)]
pub struct ToggleFilterReq {
    pub id: String,
    pub enabled: bool,
    #[serde(default)]
    pub whitelist: bool,
}

pub async fn toggle_filter_url(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ToggleFilterReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match state
        .config
        .update(|c| {
            let list = if req.whitelist {
                &mut c.filtering.whitelist_filters
            } else {
                &mut c.filtering.filters
            };
            if let Some(item) = list.iter_mut().find(|f| f.id == req.id) {
                item.enabled = req.enabled;
            }
        })
        .await
    {
        Ok(saved) => {
            let (total, _) = state
                .filter_store
                .compile_into(&saved.filtering, &state.pipeline.filter);
            if !req.whitelist {
                state.mark_sync_dirty();
            }
            Json(serde_json::json!({ "ok": true, "totalRules": total })).into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct RemoveFilterReq {
    pub id: String,
    #[serde(default)]
    pub whitelist: bool,
}

pub async fn remove_filter_url(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RemoveFilterReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    state.filter_store.remove_cached_file(&req.id, req.whitelist);
    match state
        .config
        .update(|c| {
            let list = if req.whitelist {
                &mut c.filtering.whitelist_filters
            } else {
                &mut c.filtering.filters
            };
            list.retain(|f| f.id != req.id || f.builtin);
        })
        .await
    {
        Ok(saved) => {
            let (total, _) = state
                .filter_store
                .compile_into(&saved.filtering, &state.pipeline.filter);
            if !req.whitelist {
                state.mark_sync_dirty();
            }
            Json(serde_json::json!({ "ok": true, "totalRules": total })).into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize, Default)]
pub struct RefreshReq {
    #[serde(default)]
    pub whitelist: bool,
}

pub async fn refresh_filters(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Option<Json<RefreshReq>>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let wl = body.map(|b| b.whitelist).unwrap_or(false);
    match state
        .filter_store
        .refresh_all(&state.config, &state.pipeline.filter, wl)
        .await
    {
        Ok((updated, total)) => Json(serde_json::json!({
            "ok": true,
            "updated": updated,
            "totalRules": total,
        }))
        .into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct SetRulesReq {
    pub rules: Vec<String>,
}

pub async fn set_rules(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SetRulesReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match state
        .config
        .update(|c| {
            c.filtering.user_rules = req
                .rules
                .into_iter()
                .map(|r| r.trim().to_string())
                .filter(|r| !r.is_empty())
                .collect();
        })
        .await
    {
        Ok(saved) => {
            let (total, _) = state
                .filter_store
                .compile_into(&saved.filtering, &state.pipeline.filter);
            state.mark_sync_dirty();
            Json(serde_json::json!({ "ok": true, "totalRules": total })).into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct QuickRuleReq {
    pub rule: String,
    #[serde(default)]
    pub remove: bool,
}

pub async fn toggle_quick_rule(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<QuickRuleReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let clean = req.rule.trim().to_string();
    if clean.is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "Empty rule");
    }
    match state
        .config
        .update(|c| {
            if req.remove {
                c.filtering.user_rules.retain(|r| r.trim() != clean);
            } else if !c.filtering.user_rules.iter().any(|r| r.trim() == clean) {
                c.filtering.user_rules.insert(0, clean.clone());
            }
        })
        .await
    {
        Ok(saved) => {
            let (total, _) = state
                .filter_store
                .compile_into(&saved.filtering, &state.pipeline.filter);
            state.mark_sync_dirty();
            Json(serde_json::json!({ "ok": true, "totalRules": total })).into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn check_host(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    let name = params
        .get("name")
        .map(|s| s.trim().trim_end_matches('.').to_ascii_lowercase())
        .unwrap_or_default();
    if name.is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "Domain name required");
    }
    let qtype = params.get("qtype").map(|s| s.as_str()).unwrap_or("A");
    let client_ip = params
        .get("client")
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| "127.0.0.1".parse().unwrap());
    let client_id = params.get("client_id").map(|s| s.as_str());
    let cfg = state.config.snapshot();
    let policy = state
        .pipeline
        .clients
        .resolve_policy(client_ip, client_id, &cfg.filtering);

    if let Some(m) = crate::dns::protection::check_safe_browsing(&name) {
        if policy.safe_browsing_enabled {
            return Json(serde_json::json!({
                "reason": "Safe browsing",
                "status": "blocked_safebrowsing",
                "rule": format!("||{m}^"),
                "listId": "safe-browsing",
            }))
            .into_response();
        }
    }
    if let Some(m) = crate::dns::protection::check_parental(&name) {
        if policy.parental_enabled {
            return Json(serde_json::json!({
                "reason": "Parental control",
                "status": "blocked_parental",
                "rule": format!("||{m}^"),
                "listId": "parental",
            }))
            .into_response();
        }
    }
    if let Some((svc, pat)) =
        crate::dns::protection::check_blocked_services(&name, &policy.blocked_services)
    {
        return Json(serde_json::json!({
            "reason": format!("Blocked service: {svc}"),
            "status": "blocked_service",
            "rule": format!("||{pat}^"),
            "listId": format!("service:{svc}"),
        }))
        .into_response();
    }
    if let Some((pat, answers)) = state.pipeline.rewrite.lookup(&name) {
        return Json(serde_json::json!({
            "reason": "DNS rewrite",
            "status": "rewritten",
            "rule": pat,
            "listId": "rewrite",
            "answers": format!("{answers:?}"),
        }))
        .into_response();
    }
    let id: ClientIdentity = policy.identity;
    match state.pipeline.filter.check_host(&name, qtype, &id) {
        Some(FilterDecision::Block { rule, list_id }) => Json(serde_json::json!({
            "reason": "Filtered by rule",
            "status": "filtered_blocklist",
            "rule": rule,
            "listId": list_id,
        }))
        .into_response(),
        Some(FilterDecision::Allow { rule, list_id }) => Json(serde_json::json!({
            "reason": "Allowlisted",
            "status": "allowed_whitelist",
            "rule": rule,
            "listId": list_id,
        }))
        .into_response(),
        Some(FilterDecision::Rewrite {
            rule,
            list_id,
            rewrite,
        }) => Json(serde_json::json!({
            "reason": "Filter $dnsrewrite",
            "status": "rewritten_rule",
            "rule": rule,
            "listId": list_id,
            "rewrite": rewrite,
        }))
        .into_response(),
        None => Json(serde_json::json!({
            "reason": "Not filtered",
            "status": "allowed",
            "rule": serde_json::Value::Null,
        }))
        .into_response(),
    }
}

// ── Rewrites CRUD ───────────────────────────────────────────────────────────

pub async fn rewrite_list(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    Json(state.config.snapshot().filtering.rewrites.clone()).into_response()
}

pub async fn rewrite_add(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(rw): Json<DnsRewrite>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    if rw.domain.trim().is_empty() || rw.answer.trim().is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "Domain and answer are required");
    }
    match state
        .config
        .update(|c| {
            c.filtering.rewrites.push(DnsRewrite {
                domain: rw.domain.trim().to_ascii_lowercase(),
                answer: rw.answer.trim().to_string(),
                enabled: rw.enabled,
            });
        })
        .await
    {
        Ok(saved) => {
            state.pipeline.rewrite.reload(&saved.filtering.rewrites);
            Json(serde_json::json!({ "ok": true, "rewrites": saved.filtering.rewrites }))
                .into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn rewrite_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(rw): Json<DnsRewrite>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let dom = rw.domain.trim().to_ascii_lowercase();
    let ans = rw.answer.trim();
    match state
        .config
        .update(|c| {
            c.filtering
                .rewrites
                .retain(|x| !(x.domain.eq_ignore_ascii_case(&dom) && x.answer == ans));
        })
        .await
    {
        Ok(saved) => {
            state.pipeline.rewrite.reload(&saved.filtering.rewrites);
            Json(serde_json::json!({ "ok": true, "rewrites": saved.filtering.rewrites }))
                .into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

// ── Clients CRUD ────────────────────────────────────────────────────────────

pub async fn clients_list(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    state.pipeline.clients.refresh_arp();
    let cfg = state.config.snapshot();
    let runtime = state.pipeline.clients.list_runtime_clients();
    Json(serde_json::json!({
        "clients": cfg.clients.persistent,
        "runtime": runtime,
        "allowedClients": cfg.clients.allowed_clients,
        "disallowedClients": cfg.clients.disallowed_clients,
    }))
    .into_response()
}

pub async fn clients_add(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(client): Json<PersistentClient>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    if client.name.trim().is_empty() || client.ids.is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "Client name and at least one ID are required");
    }
    match state
        .config
        .update(|c| {
            c.clients
                .persistent
                .retain(|x| !x.name.eq_ignore_ascii_case(client.name.trim()));
            c.clients.persistent.push(client);
        })
        .await
    {
        Ok(saved) => {
            state.pipeline.clients.reload(&saved.clients);
            Json(serde_json::json!({ "ok": true, "clients": saved.clients.persistent }))
                .into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct DeleteClientReq {
    pub name: String,
}

pub async fn clients_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DeleteClientReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match state
        .config
        .update(|c| {
            c.clients
                .persistent
                .retain(|x| !x.name.eq_ignore_ascii_case(req.name.trim()));
        })
        .await
    {
        Ok(saved) => {
            state.pipeline.clients.reload(&saved.clients);
            Json(serde_json::json!({ "ok": true, "clients": saved.clients.persistent }))
                .into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessListReq {
    pub allowed_clients: Vec<String>,
    pub disallowed_clients: Vec<String>,
}

pub async fn set_access_list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AccessListReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match state
        .config
        .update(|c| {
            c.clients.allowed_clients = req.allowed_clients;
            c.clients.disallowed_clients = req.disallowed_clients;
        })
        .await
    {
        Ok(saved) => {
            state.pipeline.clients.reload(&saved.clients);
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

// ── TLS / Encryption ────────────────────────────────────────────────────────

pub async fn tls_status(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    let cfg = state.config.snapshot();
    let info = state
        .tls
        .current_bundle()
        .map(|b| b.info)
        .unwrap_or_default();
    Json(serde_json::json!({
        "config": {
            "enabled": cfg.tls.enabled,
            "server_name": cfg.tls.server_name,
            "force_https": cfg.tls.force_https,
            "port_https": cfg.tls.port_https,
            "port_dns_over_tls": cfg.tls.port_dns_over_tls,
            "port_dns_over_quic": cfg.tls.port_dns_over_quic,
            "allow_unencrypted_doh": cfg.tls.allow_unencrypted_doh,
            "certificate_path": cfg.tls.certificate_path,
            "private_key_path": cfg.tls.private_key_path,
            "has_inline_cert": !cfg.tls.certificate_chain.trim().is_empty(),
            "has_inline_key": !cfg.tls.private_key.trim().is_empty(),
        },
        "validation": info,
        "doqSupported": cfg!(feature = "doq"),
    }))
    .into_response()
}

#[derive(Deserialize)]
pub struct TlsValidateReq {
    pub certificate_chain: String,
    pub private_key: String,
}

pub async fn tls_validate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<TlsValidateReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let info = validate_pem_material(&req.certificate_chain, &req.private_key);
    Json(info).into_response()
}

pub async fn tls_configure(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<crate::config::models::TlsConfig>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let prev = state.config.snapshot();
    let saved = match state
        .config
        .update(|c| {
            let mut next = req;
            if next.certificate_chain.trim().is_empty() && next.certificate_path.trim().is_empty() {
                next.certificate_chain = prev.tls.certificate_chain.clone();
                next.certificate_path = prev.tls.certificate_path.clone();
            }
            if next.private_key.trim().is_empty() && next.private_key_path.trim().is_empty() {
                next.private_key = prev.tls.private_key.clone();
                next.private_key_path = prev.tls.private_key_path.clone();
            }
            c.tls = next;
        })
        .await
    {
        Ok(s) => s,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let info = state.tls.reload_from_config(&saved.tls);
    let _ = state.dns_server.restart().await;
    state.notify_web_reload();
    Json(serde_json::json!({ "ok": true, "validation": info })).into_response()
}

#[derive(Deserialize)]
pub struct SelfSignedReq {
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub extra_ips: Vec<String>,
}

pub async fn tls_generate_self_signed(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SelfSignedReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let (cert_pem, key_pem) = match generate_self_signed_cert(&req.hostname, &req.extra_ips) {
        Ok(pair) => pair,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let saved = match state
        .config
        .update(|c| {
            c.tls.certificate_chain = cert_pem.clone();
            c.tls.private_key = key_pem.clone();
            c.tls.certificate_path.clear();
            c.tls.private_key_path.clear();
            if !req.hostname.trim().is_empty() {
                c.tls.server_name = req.hostname.trim().to_string();
            }
            c.tls.enabled = true;
        })
        .await
    {
        Ok(s) => s,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let info = state.tls.reload_from_config(&saved.tls);
    let _ = state.dns_server.restart().await;
    state.notify_web_reload();
    Json(serde_json::json!({ "ok": true, "validation": info })).into_response()
}

// ── General Settings, Tokens & Backup ───────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettingsReq {
    pub language: Option<String>,
    pub theme: Option<String>,
    pub querylog_enabled: Option<bool>,
    pub querylog_interval_hours: Option<u64>,
    pub querylog_anonymize_ip: Option<bool>,
    pub stats_enabled: Option<bool>,
    pub stats_interval_days: Option<u64>,
    pub lan_info_public: Option<bool>,
    pub lan_stats_public: Option<bool>,
}

pub async fn get_general_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(r) = require_auth(&state, &headers) {
        return r;
    }
    let cfg = state.config.snapshot();
    Json(serde_json::json!({
        "language": cfg.ui.language,
        "theme": cfg.ui.theme,
        "querylogEnabled": cfg.querylog.enabled,
        "querylogIntervalHours": cfg.querylog.interval_hours,
        "querylogAnonymizeIp": cfg.querylog.anonymize_client_ip,
        "statsEnabled": cfg.statistics.enabled,
        "statsIntervalDays": cfg.statistics.interval_days,
        "lanInfoPublic": cfg.auth.lan_info_public,
        "lanStatsPublic": cfg.auth.lan_stats_public,
        "httpAddress": cfg.http.address,
    }))
    .into_response()
}

pub async fn set_general_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<GeneralSettingsReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match state
        .config
        .update(|c| {
            if let Some(v) = req.language { c.ui.language = v; }
            if let Some(v) = req.theme { c.ui.theme = v; }
            if let Some(v) = req.querylog_enabled { c.querylog.enabled = v; }
            if let Some(v) = req.querylog_interval_hours { c.querylog.interval_hours = v; }
            if let Some(v) = req.querylog_anonymize_ip { c.querylog.anonymize_client_ip = v; }
            if let Some(v) = req.stats_enabled { c.statistics.enabled = v; }
            if let Some(v) = req.stats_interval_days { c.statistics.interval_days = v; }
            if let Some(v) = req.lan_info_public { c.auth.lan_info_public = v; }
            if let Some(v) = req.lan_stats_public { c.auth.lan_stats_public = v; }
        })
        .await
    {
        Ok(_) => Json(serde_json::json!({ "ok": true })).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct ChangePasswordReq {
    pub old_password: String,
    pub new_password: String,
}

pub async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordReq>,
) -> impl IntoResponse {
    let id = match require_admin(&state, &headers) {
        Ok(i) => i,
        Err(r) => return r,
    };
    if req.new_password.len() < 6 {
        return err_resp(StatusCode::BAD_REQUEST, "Password must be at least 6 characters");
    }
    let cfg = state.config.snapshot();
    if !state.auth.verify_user(&cfg.auth, id.name(), &req.old_password) {
        return err_resp(StatusCode::FORBIDDEN, "Current password is incorrect");
    }
    let new_hash = match AuthManager::hash_secret(&req.new_password) {
        Ok(h) => h,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    match state
        .config
        .update(|c| {
            if let Some(u) = c.auth.users.iter_mut().find(|u| u.name == id.name()) {
                u.password_hash = new_hash;
            }
        })
        .await
    {
        Ok(_) => Json(serde_json::json!({ "ok": true })).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn list_tokens(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let cfg = state.config.snapshot();
    let list: Vec<serde_json::Value> = cfg
        .auth
        .api_tokens
        .iter()
        .map(|t| {
            serde_json::json!({
                "id": t.id,
                "name": t.name,
                "prefix": t.prefix,
                "readOnly": t.read_only,
                "createdAt": t.created_at,
            })
        })
        .collect();
    Json(serde_json::json!({ "tokens": list })).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTokenReq {
    pub name: String,
    #[serde(default = "default_true")]
    pub read_only: bool,
}

fn default_true() -> bool {
    true
}

pub async fn create_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateTokenReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    if req.name.trim().is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "Token name required");
    }
    let (plain, entry) = match AuthManager::generate_api_token(&req.name, req.read_only) {
        Ok(x) => x,
        Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let id = entry.id.clone();
    let prefix = entry.prefix.clone();
    match state
        .config
        .update(|c| {
            c.auth.api_tokens.push(entry);
        })
        .await
    {
        Ok(_) => Json(serde_json::json!({
            "ok": true,
            "id": id,
            "token": plain,
            "prefix": prefix,
            "readOnly": req.read_only,
        }))
        .into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn delete_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match state
        .config
        .update(|c| {
            c.auth.api_tokens.retain(|t| t.id != id);
        })
        .await
    {
        Ok(_) => Json(serde_json::json!({ "ok": true })).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn client_import_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<crate::web::client_import::ClientImportProfileReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    crate::web::client_import::handle_client_import_profile(state, headers, req).await
}

pub async fn export_full_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let mut cfg = state.config.get();
    // Never write WebDAV credentials or syncDeviceId into any exported backup file (PROTOCOL.md §10.1 / §11.1)
    cfg.webdav.password.clear();
    cfg.webdav.encryption_password.clear();
    cfg.webdav.sync_device_id.clear();
    cfg.webdav.last_sync_etag = None;
    let yaml = serde_yaml::to_string(&cfg).unwrap_or_default();
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/x-yaml; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"AdGodHome.yaml\"",
            ),
        ],
        yaml,
    )
        .into_response()
}

#[derive(Deserialize)]
pub struct RestoreBackupReq {
    pub yaml: String,
}

pub async fn restore_full_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RestoreBackupReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let mut parsed: HomeConfig = match serde_yaml::from_str(&req.yaml) {
        Ok(c) => c,
        Err(e) => return err_resp(StatusCode::BAD_REQUEST, format!("Invalid YAML: {e}")),
    };
    let current = state.config.snapshot();
    // Preserve admin accounts, initialized flag & local WebDAV credentials
    if parsed.auth.users.is_empty() {
        parsed.auth.users = current.auth.users.clone();
    }
    parsed.webdav = current.webdav.clone();
    parsed.initialized = true;
    if let Err(e) = state.config.replace(parsed.clone()).await {
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    state.filter_store.compile_into(&parsed.filtering, &state.pipeline.filter);
    state.pipeline.reload_from_config();
    let _ = state.tls.reload_from_config(&parsed.tls);
    let _ = state.dns_server.restart().await;
    state.notify_web_reload();
    Json(serde_json::json!({ "ok": true })).into_response()
}

// ── WebDAV Cloud Backup & Restore (PROTOCOL.md §10.5) ───────────────────────

pub async fn webdav_get_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let cfg = state.config.snapshot();
    let view = crate::storage::webdav::WebDavConfigView::from(&cfg.webdav);
    Json(view).into_response()
}

pub async fn webdav_set_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<crate::storage::webdav::WebDavConfigUpdate>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let mut validation_err = None;
    let res = state
        .config
        .update(|c| {
            match crate::storage::webdav::merge_config_update(&c.webdav, &req, false) {
                Ok(next) => c.webdav = next,
                Err(e) => validation_err = Some(e),
            }
        })
        .await;
    if let Some(e) = validation_err {
        return err_resp(StatusCode::BAD_REQUEST, e);
    }
    match res {
        Ok(saved) => {
            let view = crate::storage::webdav::WebDavConfigView::from(&saved.webdav);
            Json(serde_json::json!({ "ok": true, "config": view })).into_response()
        }
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn webdav_test(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let snap = state.config.snapshot();
    let draft: crate::storage::webdav::WebDavConfigUpdate = if body.is_empty() {
        Default::default()
    } else {
        match serde_json::from_slice(&body) {
            Ok(d) => d,
            Err(e) => return err_resp(StatusCode::BAD_REQUEST, format!("Invalid JSON: {e}")),
        }
    };
    let effective = match crate::storage::webdav::merge_config_update(&snap.webdav, &draft, true) {
        Ok(c) => c,
        Err(e) => return err_resp(StatusCode::BAD_REQUEST, e),
    };
    match crate::storage::webdav::test_connection(&effective, &snap.dns.upstream_proxy).await {
        Ok(res) => Json(res).into_response(),
        Err(e) => err_resp(e.status_code(), e.message()),
    }
}

pub async fn webdav_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match crate::storage::webdav::run_backup_and_persist(&state).await {
        Ok(res) => {
            let cfg = state.config.snapshot();
            let view = crate::storage::webdav::WebDavConfigView::from(&cfg.webdav);
            Json(serde_json::json!({
                "ok": true,
                "fileName": res.file_name,
                "encrypted": res.encrypted,
                "sizeBytes": res.size_bytes,
                "prunedCount": res.pruned_count,
                "exportedAt": res.exported_at,
                "config": view,
            }))
            .into_response()
        }
        Err(e) => {
            let cfg = state.config.snapshot();
            let view = crate::storage::webdav::WebDavConfigView::from(&cfg.webdav);
            (
                e.status_code(),
                Json(serde_json::json!({
                    "ok": false,
                    "error": e.message(),
                    "config": view,
                })),
            )
                .into_response()
        }
    }
}

pub async fn webdav_list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let snap = state.config.snapshot();
    match crate::storage::webdav::list_backups(&snap.webdav, &snap.dns.upstream_proxy).await {
        Ok(entries) => Json(serde_json::json!({ "ok": true, "entries": entries })).into_response(),
        Err(e) => err_resp(e.status_code(), e.message()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavRestoreReq {
    pub file_name: String,
    #[serde(default)]
    pub encryption_password: Option<String>,
}

pub async fn webdav_restore(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<WebDavRestoreReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match crate::storage::webdav::download_and_restore(
        &state,
        req.file_name.trim(),
        req.encryption_password.as_deref(),
    )
    .await
    {
        Ok(res) => Json(serde_json::json!({
            "ok": true,
            "fileName": res.file_name,
            "sourceApp": res.source_app,
            "encrypted": res.encrypted,
            "rulesCount": res.rules_count,
        }))
        .into_response(),
        Err(e) => (
            e.status_code(),
            Json(serde_json::json!({
                "ok": false,
                "error": e.message(),
                "needsPassword": e.needs_password(),
            })),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavDeleteReq {
    pub file_name: String,
}

pub async fn webdav_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<WebDavDeleteReq>,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let snap = state.config.snapshot();
    match crate::storage::webdav::delete_remote_backup(
        &snap.webdav,
        &snap.dns.upstream_proxy,
        req.file_name.trim(),
    )
    .await
    {
        Ok(()) => Json(serde_json::json!({ "ok": true, "fileName": req.file_name.trim() }))
            .into_response(),
        Err(e) => err_resp(e.status_code(), e.message()),
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebDavSyncReq {
    #[serde(default)]
    pub encryption_password: Option<String>,
}

pub async fn webdav_sync_now(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    let req: WebDavSyncReq = if body.is_empty() {
        Default::default()
    } else {
        match serde_json::from_slice(&body) {
            Ok(d) => d,
            Err(e) => return err_resp(StatusCode::BAD_REQUEST, format!("Invalid JSON: {e}")),
        }
    };
    match crate::storage::webdav_sync::run_sync_and_persist(
        &state,
        req.encryption_password.as_deref(),
    )
    .await
    {
        Ok(res) => Json(res).into_response(),
        Err(e) => {
            let res = crate::storage::webdav_sync::WebDavSyncResult::err(
                e.message(),
                e.needs_password(),
                "",
            );
            (e.status_code(), Json(res)).into_response()
        }
    }
}

pub async fn webdav_sync_reset(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(r) = require_admin(&state, &headers) {
        return r;
    }
    match crate::storage::webdav_sync::reset_sync_baseline(&state).await {
        Ok(()) => {
            let cfg = state.config.snapshot();
            let view = crate::storage::webdav::WebDavConfigView::from(&cfg.webdav);
            Json(serde_json::json!({ "ok": true, "config": view })).into_response()
        }
        Err(e) => err_resp(e.status_code(), e.message()),
    }
}
