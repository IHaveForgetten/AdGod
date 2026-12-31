use crate::auth::AuthManager;
use crate::config::models::AuthUser;
use crate::web::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr, TcpListener as StdTcpListener, UdpSocket as StdUdpSocket};

#[derive(Debug, Serialize)]
pub struct InterfacesResponse {
    pub web_port: u16,
    pub dns_port: u16,
    pub interfaces: BTreeMap<String, InterfaceInfo>,
}

#[derive(Debug, Serialize)]
pub struct InterfaceInfo {
    pub name: String,
    pub hardware_address: String,
    pub ip_addresses: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct CheckConfigRequest {
    pub web: PortHostCheck,
    pub dns: PortHostCheck,
}

#[derive(Debug, Deserialize)]
pub struct PortHostCheck {
    pub ip: String,
    pub port: u16,
}

#[derive(Debug, Serialize)]
pub struct CheckResultItem {
    pub status: String,
    pub can_autofix: bool,
}

#[derive(Debug, Serialize)]
pub struct CheckConfigResponse {
    pub web: CheckResultItem,
    pub dns: CheckResultItem,
}

#[derive(Debug, Deserialize)]
pub struct ConfigureRequest {
    pub web: PortHostCheck,
    pub dns: PortHostCheck,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
}

pub async fn get_addresses(State(state): State<AppState>) -> impl IntoResponse {
    let cfg = state.config.snapshot();
    let web_port = cfg
        .http
        .address
        .rsplit_once(':')
        .and_then(|(_, p)| p.parse::<u16>().ok())
        .unwrap_or(3000);
    let mut interfaces: BTreeMap<String, InterfaceInfo> = BTreeMap::new();
    if let Ok(addrs) = if_addrs::get_if_addrs() {
        for iface in addrs {
            let entry = interfaces.entry(iface.name.clone()).or_insert_with(|| InterfaceInfo {
                name: iface.name.clone(),
                hardware_address: String::new(),
                ip_addresses: Vec::new(),
            });
            let ip_s = iface.ip().to_string();
            if !entry.ip_addresses.contains(&ip_s) {
                entry.ip_addresses.push(ip_s);
            }
        }
    }
    Json(InterfacesResponse {
        web_port,
        dns_port: cfg.dns.port,
        interfaces,
    })
}

fn probe_tcp(ip: &str, port: u16, current_web_port: Option<u16>) -> CheckResultItem {
    if port == 0 {
        return CheckResultItem {
            status: "Port must be between 1 and 65535".to_string(),
            can_autofix: false,
        };
    }
    if current_web_port == Some(port) {
        return CheckResultItem {
            status: "OK".to_string(),
            can_autofix: false,
        };
    }
    let Ok(parsed_ip) = ip.trim().parse::<IpAddr>() else {
        return CheckResultItem {
            status: format!("Invalid IP address: {ip}"),
            can_autofix: false,
        };
    };
    let addr = SocketAddr::new(parsed_ip, port);
    match StdTcpListener::bind(addr) {
        Ok(l) => {
            drop(l);
            CheckResultItem {
                status: "OK".to_string(),
                can_autofix: false,
            }
        }
        Err(e) => CheckResultItem {
            status: format!("Cannot bind TCP {addr}: {e}"),
            can_autofix: false,
        },
    }
}

fn probe_dns(ip: &str, port: u16) -> CheckResultItem {
    if port == 0 {
        return CheckResultItem {
            status: "Port must be between 1 and 65535".to_string(),
            can_autofix: false,
        };
    }
    let Ok(parsed_ip) = ip.trim().parse::<IpAddr>() else {
        return CheckResultItem {
            status: format!("Invalid IP address: {ip}"),
            can_autofix: false,
        };
    };
    let addr = SocketAddr::new(parsed_ip, port);
    if let Err(e) = StdUdpSocket::bind(addr) {
        return CheckResultItem {
            status: format!("Cannot bind UDP {addr}: {e}"),
            can_autofix: port == 53,
        };
    }
    if let Err(e) = StdTcpListener::bind(addr) {
        return CheckResultItem {
            status: format!("Cannot bind TCP {addr}: {e}"),
            can_autofix: port == 53,
        };
    }
    CheckResultItem {
        status: "OK".to_string(),
        can_autofix: false,
    }
}

pub async fn check_config(
    State(state): State<AppState>,
    Json(req): Json<CheckConfigRequest>,
) -> impl IntoResponse {
    let cfg = state.config.snapshot();
    if cfg.initialized {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Already initialized" })),
        )
            .into_response();
    }
    let cur_web_port = cfg
        .http
        .address
        .rsplit_once(':')
        .and_then(|(_, p)| p.parse::<u16>().ok());
    let web = probe_tcp(&req.web.ip, req.web.port, cur_web_port);
    let dns = probe_dns(&req.dns.ip, req.dns.port);
    Json(CheckConfigResponse { web, dns }).into_response()
}

pub async fn configure(
    State(state): State<AppState>,
    Json(req): Json<ConfigureRequest>,
) -> impl IntoResponse {
    if state.config.snapshot().initialized {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Server is already initialized" })),
        )
            .into_response();
    }
    let username = req.username.trim().to_string();
    if username.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Username cannot be empty" })),
        )
            .into_response();
    }
    if req.password.len() < 6 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Password must be at least 6 characters" })),
        )
            .into_response();
    }
    if req.dns.ip.trim().parse::<IpAddr>().is_err() || req.web.ip.trim().parse::<IpAddr>().is_err() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Invalid bind IP address" })),
        )
            .into_response();
    }
    if req.web.port == 0 || req.dns.port == 0 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Invalid port" })),
        )
            .into_response();
    }

    let hash = match AuthManager::hash_secret(&req.password) {
        Ok(h) => h,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e })),
            )
                .into_response()
        }
    };

    let new_web_addr = if req.web.ip.contains(':') {
        format!("[{}]:{}", req.web.ip.trim(), req.web.port)
    } else {
        format!("{}:{}", req.web.ip.trim(), req.web.port)
    };
    let old_web_addr = state.config.snapshot().http.address.clone();

    let saved = match state
        .config
        .update(|cfg| {
            cfg.initialized = true;
            cfg.http.address = new_web_addr.clone();
            cfg.dns.bind_hosts = vec![req.dns.ip.trim().to_string()];
            cfg.dns.port = req.dns.port;
            cfg.auth.users = vec![AuthUser {
                name: username.clone(),
                password_hash: hash,
            }];
            if let Some(lang) = req.language.clone() {
                if !lang.trim().is_empty() {
                    cfg.ui.language = lang;
                }
            }
            if let Some(theme) = req.theme.clone() {
                if !theme.trim().is_empty() {
                    cfg.ui.theme = theme;
                }
            }
        })
        .await
    {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e })),
            )
                .into_response()
        }
    };

    state.filter_store.compile_into(&saved.filtering, &state.pipeline.filter);
    state.pipeline.reload_from_config();

    if let Err(e) = state.dns_server.restart().await {
        // Roll back initialized flag if DNS bind failed so user can pick another port
        let _ = state
            .config
            .update(|cfg| {
                cfg.initialized = false;
                cfg.http.address = old_web_addr.clone();
            })
            .await;
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": format!("DNS listener start failed: {e}") })),
        )
            .into_response();
    }

    if new_web_addr != old_web_addr {
        state.notify_web_reload();
    }

    let session_tok = state
        .auth
        .create_session(&username, saved.http.session_ttl_hours);
    let cookie = format!(
        "{}={session_tok}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}",
        crate::auth::SESSION_COOKIE_NAME,
        saved.http.session_ttl_hours * 3600
    );

    let mut resp = Json(serde_json::json!({
        "ok": true,
        "webAddress": new_web_addr,
        "dnsPort": saved.dns.port,
        "username": username,
    }))
    .into_response();
    if let Ok(val) = cookie.parse() {
        resp.headers_mut().insert(axum::http::header::SET_COOKIE, val);
    }
    resp
}
