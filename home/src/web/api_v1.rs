use crate::auth::{is_private_lan_ip, AuthIdentity};
use crate::config::models::{APP_NAME, APP_VERSION};
use crate::config::portable::{apply_portable_v1, export_portable_v1, PortableConfigV1};
use crate::web::{extract_peer_ip, AppState};
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsAddressesInfo {
    pub udp: String,
    pub tcp: String,
    pub doh: Option<String>,
    pub dot: Option<String>,
    pub doq: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct V1InfoResponse {
    pub name: &'static str,
    pub version: &'static str,
    pub initialized: bool,
    pub protection_enabled: bool,
    pub dns_addresses: DnsAddressesInfo,
    pub auth_required_for_stats: bool,
    pub doq_supported: bool,
}

fn try_auth(state: &AppState, headers: &HeaderMap) -> Option<AuthIdentity> {
    let cfg = state.config.snapshot();
    let cookie = headers.get("cookie").and_then(|v| v.to_str().ok());
    let auth = headers.get("authorization").and_then(|v| v.to_str().ok());
    state.auth.authenticate(&cfg.auth, cookie, auth)
}

fn preferred_host(headers: &HeaderMap, server_name: &str) -> String {
    if !server_name.trim().is_empty() {
        return server_name.trim().to_string();
    }
    if let Some(h) = headers.get("host").and_then(|v| v.to_str().ok()) {
        if let Some((host, _)) = h.rsplit_once(':') {
            if !host.is_empty() {
                return host.trim_start_matches('[').trim_end_matches(']').to_string();
            }
        } else if !h.trim().is_empty() {
            return h.trim().to_string();
        }
    }
    "127.0.0.1".to_string()
}

pub async fn get_info(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: axum::http::Extensions,
) -> impl IntoResponse {
    let cfg = state.config.snapshot();
    let peer_ip = extract_peer_ip(&peer);
    let authed = try_auth(&state, &headers).is_some();

    if !authed && !(cfg.auth.lan_info_public && is_private_lan_ip(peer_ip)) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        )
            .into_response();
    }

    let host = preferred_host(&headers, &cfg.tls.server_name);
    let dns_port = cfg.dns.port;
    let doh = if cfg.tls.enabled && cfg.tls.port_https > 0 {
        let port_suffix = if cfg.tls.port_https == 443 {
            String::new()
        } else {
            format!(":{}", cfg.tls.port_https)
        };
        Some(format!("https://{host}{port_suffix}/dns-query"))
    } else if cfg.tls.allow_unencrypted_doh {
        let http_port = cfg
            .http
            .address
            .rsplit_once(':')
            .and_then(|(_, p)| p.parse::<u16>().ok())
            .unwrap_or(3000);
        Some(format!("http://{host}:{http_port}/dns-query"))
    } else {
        None
    };

    let dot = if cfg.tls.enabled && cfg.tls.port_dns_over_tls > 0 {
        Some(format!("tls://{host}:{}", cfg.tls.port_dns_over_tls))
    } else {
        None
    };

    let doq = if cfg!(feature = "doq") && cfg.tls.enabled && cfg.tls.port_dns_over_quic > 0 {
        Some(format!("quic://{host}:{}", cfg.tls.port_dns_over_quic))
    } else {
        None
    };

    Json(V1InfoResponse {
        name: APP_NAME,
        version: APP_VERSION,
        initialized: cfg.initialized,
        protection_enabled: cfg.filtering.protection_enabled,
        dns_addresses: DnsAddressesInfo {
            udp: format!("udp://{host}:{dns_port}"),
            tcp: format!("tcp://{host}:{dns_port}"),
            doh,
            dot,
            doq,
        },
        auth_required_for_stats: !cfg.auth.lan_stats_public,
        doq_supported: cfg!(feature = "doq"),
    })
    .into_response()
}

pub async fn get_stats(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: axum::http::Extensions,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let cfg = state.config.snapshot();
    let peer_ip = extract_peer_ip(&peer);
    let authed = try_auth(&state, &headers).is_some();

    if !authed && !(cfg.auth.lan_stats_public && is_private_lan_ip(peer_ip)) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        )
            .into_response();
    }

    let range = params
        .get("range")
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "24h" | "7d" | "30d" | "all"))
        .unwrap_or_else(|| "24h".to_string());
    let bundle = state.pipeline.stats_db.query_bundle(&range);
    Json(bundle).into_response()
}

pub async fn export_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let Some(_id) = try_auth(&state, &headers) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        )
            .into_response();
    };
    let cfg = state.config.get();
    let portable = export_portable_v1(&cfg);
    Json(portable).into_response()
}

#[derive(Debug, Serialize)]
pub struct ImportConfigResponse {
    pub ok: bool,
    pub rules_count: usize,
}

pub async fn import_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(incoming): Json<PortableConfigV1>,
) -> impl IntoResponse {
    let Some(id) = try_auth(&state, &headers) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        )
            .into_response();
    };
    if !id.is_admin() {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Write permission required" })),
        )
            .into_response();
    }

    let mut parse_err = None;
    let updated = state
        .config
        .update(|cfg| {
            if let Err(e) = apply_portable_v1(cfg, &incoming) {
                parse_err = Some(e);
            }
        })
        .await;

    if let Some(err) = parse_err {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))).into_response();
    }
    match updated {
        Ok(saved) => {
            let (rules_count, _) = state
                .filter_store
                .compile_into(&saved.filtering, &state.pipeline.filter);
            state.pipeline.reload_from_config();
            state.mark_sync_dirty();
            Json(ImportConfigResponse {
                ok: true,
                rules_count,
            })
            .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e })),
        )
            .into_response(),
    }
}
