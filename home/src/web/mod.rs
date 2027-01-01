pub mod api_control;
pub mod api_setup;
pub mod api_v1;
pub mod client_import;

use crate::auth::AuthManager;
use crate::config::ConfigStore;
use crate::dns::listener::DnsServerManager;
use crate::dns::pipeline::DnsPipeline;
use crate::storage::filter_store::FilterStore;
use crate::tls::TlsManager;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{header, Extensions, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::Router;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as AutoConnBuilder;
use hyper_util::service::TowerToHyperService;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;
use tower_http::compression::CompressionLayer;

include!(concat!(env!("OUT_DIR"), "/embedded_web.rs"));

#[derive(Clone, Copy)]
pub struct PeerSocketAddr(pub SocketAddr);

pub fn extract_peer_ip(ext: &Extensions) -> IpAddr {
    ext.get::<PeerSocketAddr>()
        .map(|p| p.0.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

#[derive(Clone)]
pub struct AppState {
    pub config: ConfigStore,
    pub pipeline: DnsPipeline,
    pub dns_server: DnsServerManager,
    pub filter_store: Arc<FilterStore>,
    pub tls: TlsManager,
    pub auth: AuthManager,
    pub web_reload: Arc<Notify>,
    pub webdav_lock: Arc<tokio::sync::Mutex<()>>,
    pub sync_dirty_ms: Arc<std::sync::atomic::AtomicU64>,
}

impl AppState {
    pub fn notify_web_reload(&self) {
        let n = self.web_reload.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            n.notify_one();
        });
    }

    pub fn mark_sync_dirty(&self) {
        let cfg = self.config.snapshot();
        if cfg.initialized && cfg.webdav.enabled && cfg.webdav.sync_enabled {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(1);
            self.sync_dirty_ms
                .store(now_ms, std::sync::atomic::Ordering::Release);
        }
    }
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        // RFC 8484 DoH endpoints (GET & POST, optional client_id path)
        .route("/dns-query", get(doh_get).post(doh_post))
        .route("/dns-query/{client_id}", get(doh_get_client).post(doh_post_client))
        // Cross-app API v1
        .route("/api/v1/info", get(api_v1::get_info))
        .route("/api/v1/stats", get(api_v1::get_stats))
        .route("/api/v1/config/export", get(api_v1::export_config))
        .route("/api/v1/config/import", post(api_v1::import_config))
        // First-run Setup Wizard
        .route("/control/install/get_addresses", get(api_setup::get_addresses))
        .route("/control/install/check_config", post(api_setup::check_config))
        .route("/control/install/configure", post(api_setup::configure))
        // Auth
        .route("/control/login", post(api_control::login))
        .route("/control/logout", post(api_control::logout))
        .route("/control/auth/me", get(api_control::auth_me))
        // Status & Dashboard
        .route("/control/status", get(api_control::get_status))
        .route("/control/protection", post(api_control::set_protection))
        .route("/control/stats", get(api_control::get_stats))
        .route("/control/stats_reset", post(api_control::reset_stats))
        // Query log
        .route("/control/querylog", get(api_control::get_querylog))
        .route("/control/querylog_clear", post(api_control::clear_querylog))
        // DNS settings & cache
        .route("/control/dns_info", get(api_control::get_dns_info))
        .route("/control/dns_config", post(api_control::set_dns_config))
        .route("/control/test_upstream_dns", post(api_control::test_upstreams))
        .route("/control/cache_clear", post(api_control::cache_clear))
        // Filtering, rules, rewrites, services
        .route("/control/filtering/status", get(api_control::get_filtering_status))
        .route("/control/filtering/config", post(api_control::set_filtering_config))
        .route("/control/filtering/add_url", post(api_control::add_filter_url))
        .route("/control/filtering/set_url", post(api_control::toggle_filter_url))
        .route("/control/filtering/remove_url", post(api_control::remove_filter_url))
        .route("/control/filtering/refresh", post(api_control::refresh_filters))
        .route("/control/filtering/set_rules", post(api_control::set_rules))
        .route("/control/filtering/quick_rule", post(api_control::toggle_quick_rule))
        .route("/control/filtering/check_host", get(api_control::check_host))
        .route("/control/rewrite/list", get(api_control::rewrite_list))
        .route("/control/rewrite/add", post(api_control::rewrite_add))
        .route("/control/rewrite/delete", post(api_control::rewrite_delete))
        // Clients & Access Control
        .route("/control/clients", get(api_control::clients_list))
        .route("/control/clients/add", post(api_control::clients_add))
        .route("/control/clients/delete", post(api_control::clients_delete))
        .route("/control/access/set", post(api_control::set_access_list))
        // TLS / Encryption
        .route("/control/tls/status", get(api_control::tls_status))
        .route("/control/tls/validate", post(api_control::tls_validate))
        .route("/control/tls/configure", post(api_control::tls_configure))
        .route("/control/tls/generate_self_signed", post(api_control::tls_generate_self_signed))
        // Settings, Tokens, Backup & Client Import
        .route("/control/settings", get(api_control::get_general_settings).post(api_control::set_general_settings))
        .route("/control/password", post(api_control::change_password))
        .route("/control/tokens", get(api_control::list_tokens).post(api_control::create_token))
        .route("/control/tokens/{id}", delete(api_control::delete_token))
        .route("/control/client-import-profile", post(api_control::client_import_profile))
        .route("/control/backup/export", get(api_control::export_full_backup))
        .route("/control/backup/restore", post(api_control::restore_full_backup))
        // WebDAV Cloud Backup & Restore (PROTOCOL.md §10.5)
        .route("/control/webdav/config", get(api_control::webdav_get_config).post(api_control::webdav_set_config))
        .route("/control/webdav/test", post(api_control::webdav_test))
        .route("/control/webdav/backup", post(api_control::webdav_backup))
        .route("/control/webdav/list", get(api_control::webdav_list))
        .route("/control/webdav/restore", post(api_control::webdav_restore))
        .route("/control/webdav/delete", post(api_control::webdav_delete))
        .route("/control/webdav/sync", post(api_control::webdav_sync_now))
        .route("/control/webdav/sync/reset", post(api_control::webdav_sync_reset))
        // Embedded Web UI fallback
        .fallback(serve_static)
        .layer(CompressionLayer::new())
        .with_state(state)
}

async fn doh_get(
    State(state): State<AppState>,
    ext: Extensions,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    handle_doh_get(state, ext, params, None).await
}

async fn doh_get_client(
    State(state): State<AppState>,
    ext: Extensions,
    Path(client_id): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    handle_doh_get(state, ext, params, Some(client_id)).await
}

async fn handle_doh_get(
    state: AppState,
    ext: Extensions,
    params: HashMap<String, String>,
    client_id: Option<String>,
) -> Response {
    if !state.config.snapshot().tls.allow_unencrypted_doh && !state.config.snapshot().tls.enabled {
        return (StatusCode::FORBIDDEN, "DoH disabled").into_response();
    }
    let Some(dns_b64) = params.get("dns") else {
        return (StatusCode::BAD_REQUEST, "Missing dns query param").into_response();
    };
    let Ok(wire) = URL_SAFE_NO_PAD.decode(dns_b64.trim_end_matches('=')) else {
        return (StatusCode::BAD_REQUEST, "Invalid base64url dns payload").into_response();
    };
    finish_doh(state, ext, &wire, client_id.as_deref()).await
}

async fn doh_post(State(state): State<AppState>, ext: Extensions, body: Bytes) -> Response {
    finish_doh(state, ext, &body, None).await
}

async fn doh_post_client(
    State(state): State<AppState>,
    ext: Extensions,
    Path(client_id): Path<String>,
    body: Bytes,
) -> Response {
    finish_doh(state, ext, &body, Some(&client_id)).await
}

async fn finish_doh(
    state: AppState,
    ext: Extensions,
    wire: &[u8],
    client_id: Option<&str>,
) -> Response {
    let peer_ip = extract_peer_ip(&ext);
    match state
        .pipeline
        .handle_query(wire, peer_ip, client_id, "DoH")
        .await
    {
        Some(resp) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "application/dns-message"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            resp,
        )
            .into_response(),
        None => (StatusCode::BAD_REQUEST, "Malformed DNS message").into_response(),
    }
}

async fn serve_static(uri: Uri) -> impl IntoResponse {
    let path = uri.path();
    if let Some((bytes, mime)) = get_embedded_asset(path) {
        return (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, if path.ends_with(".html") || path == "/" { "no-cache" } else { "public, max-age=3600" }),
            ],
            bytes,
        )
            .into_response();
    }
    // SPA fallback for client routes
    if !path.starts_with("/control/") && !path.starts_with("/api/") {
        if let Some((bytes, mime)) = get_embedded_asset("/") {
            return (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "no-cache"),
                ],
                bytes,
            )
                .into_response();
        }
    }
    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

pub async fn run_web_servers_until_cancelled(
    state: AppState,
    cancel: CancellationToken,
) {
    loop {
        let round_cancel = cancel.child_token();
        let cfg = state.config.snapshot();
        let http_addr: SocketAddr = cfg
            .http
            .address
            .parse()
            .unwrap_or_else(|_| "0.0.0.0:3000".parse().unwrap());
        let app = build_router(state.clone());

        let mut handles = Vec::new();

        // Plain HTTP listener (Admin UI + Setup Wizard + optional unencrypted DoH + API)
        match TcpListener::bind(http_addr).await {
            Ok(listener) => {
                tracing::info!("AdGod Home Web UI listening on http://{http_addr}");
                let app_h = app.clone();
                let tok_h = round_cancel.clone();
                handles.push(tokio::spawn(async move {
                    serve_http_listener(listener, app_h, tok_h).await;
                }));
            }
            Err(e) => {
                tracing::error!("Failed to bind Web HTTP on {http_addr}: {e}");
            }
        }

        // Optional HTTPS listener (Admin UI + DoH)
        if cfg.tls.enabled && cfg.tls.port_https > 0 {
            if let Some(bundle) = state.tls.current_bundle() {
                let bind_ip = http_addr.ip();
                let https_addr = SocketAddr::new(bind_ip, cfg.tls.port_https);
                match TcpListener::bind(https_addr).await {
                    Ok(listener) => {
                        tracing::info!("AdGod Home HTTPS / DoH listening on https://{https_addr}");
                        let acceptor = TlsAcceptor::from(bundle.https_server_config.clone());
                        let app_s = app.clone();
                        let tok_s = round_cancel.clone();
                        handles.push(tokio::spawn(async move {
                            serve_https_listener(listener, acceptor, app_s, tok_s).await;
                        }));
                    }
                    Err(e) => {
                        tracing::warn!("Failed to bind HTTPS/DoH on {https_addr}: {e}");
                    }
                }
            }
        }

        tokio::select! {
            _ = cancel.cancelled() => {
                round_cancel.cancel();
                for h in handles {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), h).await;
                }
                break;
            }
            _ = state.web_reload.notified() => {
                tracing::info!("Reloading Web HTTP/HTTPS listeners...");
                round_cancel.cancel();
                for h in handles {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), h).await;
                }
            }
        }
    }
}

async fn serve_http_listener(listener: TcpListener, router: Router, cancel: CancellationToken) {
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            res = listener.accept() => {
                if let Ok((stream, peer)) = res {
                    let r = router.clone();
                    tokio::spawn(async move {
                        let io = TokioIo::new(stream);
                        let svc = tower::service_fn(move |mut req: axum::http::Request<hyper::body::Incoming>| {
                            req.extensions_mut().insert(PeerSocketAddr(peer));
                            r.clone().oneshot(req)
                        });
                        let _ = AutoConnBuilder::new(TokioExecutor::new())
                            .serve_connection(io, TowerToHyperService::new(svc))
                            .await;
                    });
                }
            }
        }
    }
}

async fn serve_https_listener(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    router: Router,
    cancel: CancellationToken,
) {
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            res = listener.accept() => {
                if let Ok((tcp, peer)) = res {
                    let acc = acceptor.clone();
                    let r = router.clone();
                    tokio::spawn(async move {
                        if let Ok(Ok(tls)) = tokio::time::timeout(
                            std::time::Duration::from_secs(5),
                            acc.accept(tcp),
                        ).await {
                            let io = TokioIo::new(tls);
                            let svc = tower::service_fn(move |mut req: axum::http::Request<hyper::body::Incoming>| {
                                req.extensions_mut().insert(PeerSocketAddr(peer));
                                r.clone().oneshot(req)
                            });
                            let _ = AutoConnBuilder::new(TokioExecutor::new())
                                .serve_connection(io, TowerToHyperService::new(svc))
                                .await;
                        }
                    });
                }
            }
        }
    }
}
