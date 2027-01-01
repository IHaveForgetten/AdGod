use crate::auth::AuthManager;
use crate::config::models::{HomeConfig, PersistentClient, APP_NAME, APP_VERSION};
use crate::tls::TlsManager;
use crate::web::api_v1::DnsAddressesInfo;
use crate::web::AppState;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use url::form_urlencoded;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ClientImportProfileReq {
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub preferred_protocol: Option<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub register_client: bool,
    #[serde(default)]
    pub include_read_only_token: bool,
    #[serde(default)]
    pub allow_insecure_tls: Option<bool>,
    #[serde(default)]
    pub sync_config: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientConnectProfile {
    pub profile_version: u32,
    #[serde(rename = "type")]
    pub profile_type: String,
    pub exported_at: String,
    pub name: String,
    pub version: String,
    pub host: String,
    pub api_url: String,
    pub preferred_protocol: String,
    pub dns_addresses: DnsAddressesInfo,
    pub client_id: Option<String>,
    pub allow_insecure_tls: bool,
    pub api_token: Option<String>,
    pub sync_config: bool,
    pub deep_link: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedTokenSummary {
    pub id: String,
    pub name: String,
    pub prefix: String,
    pub read_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientImportProfileResp {
    pub ok: bool,
    pub deep_link: String,
    pub profile: ClientConnectProfile,
    pub token_created: Option<CreatedTokenSummary>,
    pub client_registered: bool,
}

fn bad_req(msg: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({ "ok": false, "error": msg.into() })),
    )
        .into_response()
}

pub fn validate_client_id(raw: &str) -> Result<String, String> {
    let cid = raw.trim();
    if cid.is_empty() {
        return Err("clientId cannot be empty".to_string());
    }
    if cid.len() > 64 {
        return Err("clientId must be at most 64 characters".to_string());
    }
    if !cid
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err("clientId may only contain ASCII letters, digits, '.', '_', or '-'".to_string());
    }
    Ok(cid.to_string())
}

pub fn validate_host(raw: &str) -> Result<String, String> {
    let mut host = raw.trim();
    if host.starts_with('[') && host.ends_with(']') && host.len() > 2 {
        host = &host[1..host.len() - 1];
    }
    if host.is_empty() {
        return Err("host cannot be empty".to_string());
    }
    if host.len() > 253 {
        return Err("host is too long".to_string());
    }
    let lower = host.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("file:")
        || lower.starts_with("data:")
        || lower.starts_with("http:")
        || lower.starts_with("https:")
        || host.contains("://")
        || host.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '/' | '?' | '#' | '@' | '\\')
        })
    {
        return Err(format!("Invalid host value: {raw}"));
    }
    Ok(host.to_string())
}

fn validate_target(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(t) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let lower = t.to_ascii_lowercase();
    match lower.as_str() {
        "desktop" | "macos" | "android" | "ios" => Ok(Some(lower)),
        _ => Err(format!(
            "Invalid target '{t}' (expected 'desktop', 'macos', 'android', or 'ios')"
        )),
    }
}

pub fn default_client_id_for_target(target: Option<&str>) -> Option<&'static str> {
    match target {
        Some("desktop") => Some("desktop-win"),
        Some("macos") => Some("macos-mac"),
        Some("android") => Some("android-phone"),
        Some("ios") => Some("ios-iphone"),
        _ => None,
    }
}

pub fn is_mobile_loopback_warning(target: Option<&str>, host: &str) -> bool {
    matches!(target, Some("android" | "ios")) && is_loopback_host(host)
}

pub fn format_url_host(host: &str) -> String {
    let clean = host.trim();
    if clean.contains(':') && !clean.starts_with('[') {
        format!("[{clean}]")
    } else {
        clean.to_string()
    }
}

fn is_loopback_host(host: &str) -> bool {
    let clean = host.trim().trim_start_matches('[').trim_end_matches(']');
    if clean.eq_ignore_ascii_case("localhost") {
        return true;
    }
    clean
        .parse::<IpAddr>()
        .map(|ip| ip.is_loopback() || ip.is_unspecified())
        .unwrap_or(false)
}

fn is_rfc1918_v4(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private(),
        IpAddr::V6(_) => false,
    }
}

pub fn select_default_host(
    cfg: &HomeConfig,
    request_host_hdr: Option<&str>,
    local_ips: &[IpAddr],
) -> String {
    let sn = cfg.tls.server_name.trim();
    if !sn.is_empty() && !is_loopback_host(sn) {
        return sn.to_string();
    }
    if let Some(ip) = local_ips.iter().find(|ip| is_rfc1918_v4(ip)) {
        return ip.to_string();
    }
    if let Some(ip) = local_ips
        .iter()
        .find(|ip| ip.is_ipv4() && !ip.is_loopback() && !ip.is_unspecified())
    {
        return ip.to_string();
    }
    if let Some(hdr) = request_host_hdr {
        let host_only = if hdr.starts_with('[') {
            hdr.find(']')
                .map(|i| &hdr[1..i])
                .unwrap_or(hdr)
        } else {
            hdr.rsplit_once(':').map(|(h, _)| h).unwrap_or(hdr)
        }
        .trim();
        if !host_only.is_empty() && !is_loopback_host(host_only) {
            return host_only.to_string();
        }
    }
    "127.0.0.1".to_string()
}

pub fn is_tls_self_signed(cfg: &HomeConfig, tls: &TlsManager) -> bool {
    if !cfg.tls.enabled {
        return false;
    }
    if let Some(bundle) = tls.current_bundle() {
        let info = &bundle.info;
        if info.valid_cert && !info.subject.is_empty() && info.subject == info.issuer {
            return true;
        }
    }
    !cfg.tls.certificate_chain.trim().is_empty() && cfg.tls.certificate_path.trim().is_empty()
}

pub fn build_endpoints(cfg: &HomeConfig, host: &str) -> (String, DnsAddressesInfo) {
    let url_host = format_url_host(host);
    let http_port = cfg
        .http
        .address
        .rsplit_once(':')
        .and_then(|(_, p)| p.parse::<u16>().ok())
        .unwrap_or(3000);
    let api_url = if cfg.tls.enabled && cfg.tls.port_https > 0 {
        if cfg.tls.port_https == 443 {
            format!("https://{url_host}")
        } else {
            format!("https://{url_host}:{}", cfg.tls.port_https)
        }
    } else if http_port == 80 {
        format!("http://{url_host}")
    } else {
        format!("http://{url_host}:{http_port}")
    };

    // Match /api/v1/info semantics strictly; NEVER pre-append /{clientId} to DoH base URL.
    let doh = if cfg.tls.enabled && cfg.tls.port_https > 0 {
        let suffix = if cfg.tls.port_https == 443 {
            String::new()
        } else {
            format!(":{}", cfg.tls.port_https)
        };
        Some(format!("https://{url_host}{suffix}/dns-query"))
    } else if cfg.tls.allow_unencrypted_doh {
        Some(format!("http://{url_host}:{http_port}/dns-query"))
    } else {
        None
    };

    let dot = if cfg.tls.enabled && cfg.tls.port_dns_over_tls > 0 {
        Some(format!("tls://{url_host}:{}", cfg.tls.port_dns_over_tls))
    } else {
        None
    };

    let doq = if cfg!(feature = "doq") && cfg.tls.enabled && cfg.tls.port_dns_over_quic > 0 {
        Some(format!("quic://{url_host}:{}", cfg.tls.port_dns_over_quic))
    } else {
        None
    };

    let dns_addresses = DnsAddressesInfo {
        udp: format!("udp://{url_host}:{}", cfg.dns.port),
        tcp: format!("tcp://{url_host}:{}", cfg.dns.port),
        doh,
        dot,
        doq,
    };

    (api_url, dns_addresses)
}

pub fn resolve_protocol(
    req_proto: Option<&str>,
    dns: &DnsAddressesInfo,
) -> Result<String, String> {
    if let Some(raw) = req_proto.map(str::trim).filter(|s| !s.is_empty()) {
        let lower = raw.to_ascii_lowercase();
        match lower.as_str() {
            "doh" => {
                if dns.doh.is_none() {
                    return Err("DoH is not enabled on this server".to_string());
                }
                Ok("doh".to_string())
            }
            "dot" => {
                if dns.dot.is_none() {
                    return Err("DoT is not enabled on this server (enable TLS first)".to_string());
                }
                Ok("dot".to_string())
            }
            "doq" => {
                if dns.doq.is_none() {
                    return Err(
                        "DoQ is not available on this server (enable TLS and build with 'doq' feature)"
                            .to_string(),
                    );
                }
                Ok("doq".to_string())
            }
            "udp" => Ok("udp".to_string()),
            _ => Err(format!(
                "Invalid preferredProtocol '{raw}' (expected doh, dot, doq, or udp)"
            )),
        }
    } else if dns.doh.is_some() {
        Ok("doh".to_string())
    } else if dns.dot.is_some() {
        Ok("dot".to_string())
    } else {
        Ok("udp".to_string())
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_deep_link(
    host: &str,
    api_url: &str,
    proto: &str,
    dns: &DnsAddressesInfo,
    dns_port: u16,
    client_id: Option<&str>,
    allow_insecure_tls: bool,
    api_token: Option<&str>,
    sync_config: bool,
    target: Option<&str>,
) -> String {
    let mut ser = form_urlencoded::Serializer::new(String::new());
    ser.append_pair("v", "1");
    ser.append_pair("host", host);
    ser.append_pair("api", api_url);
    ser.append_pair("proto", proto);
    if let Some(ref doh) = dns.doh {
        ser.append_pair("doh", doh);
    }
    if let Some(ref dot) = dns.dot {
        ser.append_pair("dot", dot);
    }
    if let Some(ref doq) = dns.doq {
        ser.append_pair("doq", doq);
    }
    ser.append_pair("udp", &format!("{}:{}", format_url_host(host), dns_port));
    if let Some(cid) = client_id {
        ser.append_pair("cid", cid);
    }
    ser.append_pair("name", APP_NAME);
    ser.append_pair("insecure", if allow_insecure_tls { "1" } else { "0" });
    if let Some(tok) = api_token {
        ser.append_pair("token", tok);
    }
    ser.append_pair("sync", if sync_config { "1" } else { "0" });
    if let Some(t) = target {
        ser.append_pair("target", t);
    }
    format!("adgod://home?{}", ser.finish())
}

pub async fn handle_client_import_profile(
    state: AppState,
    headers: HeaderMap,
    req: ClientImportProfileReq,
) -> Response {
    let target = match validate_target(req.target.as_deref()) {
        Ok(t) => t,
        Err(e) => return bad_req(e),
    };

    let client_id = match req.client_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match validate_client_id(raw) {
            Ok(cid) => Some(cid),
            Err(e) => return bad_req(e),
        },
        None => default_client_id_for_target(target.as_deref()).map(String::from),
    };

    if req.register_client && client_id.is_none() {
        return bad_req("clientId is required when registerClient is true");
    }

    let cfg_snap = state.config.snapshot();
    let local_ips: Vec<IpAddr> = if_addrs::get_if_addrs()
        .map(|list| list.into_iter().map(|i| i.ip()).collect())
        .unwrap_or_default();
    let req_host_hdr = headers.get("host").and_then(|v| v.to_str().ok());

    let host = match req.host.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match validate_host(raw) {
            Ok(h) => h,
            Err(e) => return bad_req(e),
        },
        None => select_default_host(&cfg_snap, req_host_hdr, &local_ips),
    };

    let (api_url, dns_addresses) = build_endpoints(&cfg_snap, &host);
    let preferred_protocol = match resolve_protocol(req.preferred_protocol.as_deref(), &dns_addresses) {
        Ok(p) => p,
        Err(e) => return bad_req(e),
    };

    let allow_insecure_tls = req
        .allow_insecure_tls
        .unwrap_or_else(|| is_tls_self_signed(&cfg_snap, &state.tls));

    let mut token_created: Option<CreatedTokenSummary> = None;
    let mut api_token_plain: Option<String> = None;
    let mut generated_token_entry = None;

    if req.include_read_only_token {
        let label = match (target.as_deref(), client_id.as_deref()) {
            (Some(t), Some(cid)) => format!("import-{t}-{cid}"),
            (Some(t), None) => format!("import-{t}"),
            (None, Some(cid)) => format!("import-{cid}"),
            (None, None) => "import-client".to_string(),
        };
        // Enforce minimal privilege: always read_only = true
        match AuthManager::generate_api_token(&label, true) {
            Ok((plain, entry)) => {
                token_created = Some(CreatedTokenSummary {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    prefix: entry.prefix.clone(),
                    read_only: entry.read_only,
                });
                api_token_plain = Some(plain);
                generated_token_entry = Some(entry);
            }
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "ok": false, "error": e })),
                )
                    .into_response();
            }
        }
    }

    let mut client_registered = false;
    let mut need_client_reload = false;
    if req.register_client || generated_token_entry.is_some() {
        let cid_for_reg = client_id.clone();
        let target_for_reg = target.clone();
        let token_to_push = generated_token_entry.clone();
        let update_res = state
            .config
            .update(|cfg| {
                if let Some(entry) = token_to_push {
                    cfg.auth.api_tokens.push(entry);
                }
                if req.register_client {
                    if let Some(ref cid) = cid_for_reg {
                        let exists = cfg.clients.persistent.iter().any(|c| {
                            c.ids.iter().any(|id| id.eq_ignore_ascii_case(cid))
                        });
                        if !exists {
                            let tag = match target_for_reg.as_deref() {
                                Some("android" | "ios") => "device_phone",
                                Some("desktop" | "macos") => "device_pc",
                                _ => "device_other",
                            };
                            let display = match target_for_reg.as_deref() {
                                Some("android") => format!("AdGod for Android ({cid})"),
                                Some("ios") => format!("AdGod for iOS ({cid})"),
                                Some("macos") => format!("AdGod for macOS ({cid})"),
                                Some("desktop") => format!("AdGod Desktop ({cid})"),
                                _ => cid.clone(),
                            };
                            cfg.clients.persistent.push(PersistentClient {
                                name: display,
                                ids: vec![cid.clone()],
                                tags: vec![tag.to_string()],
                                ..Default::default()
                            });
                            need_client_reload = true;
                        }
                        client_registered = true;
                    }
                }
            })
            .await;

        match update_res {
            Ok(saved) => {
                if need_client_reload {
                    state.pipeline.clients.reload(&saved.clients);
                }
            }
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "ok": false, "error": e })),
                )
                    .into_response();
            }
        }
    }

    let deep_link = build_deep_link(
        &host,
        &api_url,
        &preferred_protocol,
        &dns_addresses,
        cfg_snap.dns.port,
        client_id.as_deref(),
        allow_insecure_tls,
        api_token_plain.as_deref(),
        req.sync_config,
        target.as_deref(),
    );

    let profile = ClientConnectProfile {
        profile_version: 1,
        profile_type: "adgod-home-connect".to_string(),
        exported_at: Utc::now().to_rfc3339(),
        name: APP_NAME.to_string(),
        version: APP_VERSION.to_string(),
        host,
        api_url,
        preferred_protocol,
        dns_addresses,
        client_id,
        allow_insecure_tls,
        api_token: api_token_plain,
        sync_config: req.sync_config,
        deep_link: deep_link.clone(),
    };

    Json(ClientImportProfileResp {
        ok: true,
        deep_link,
        profile,
        token_created,
        client_registered,
    })
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigStore;
    use crate::create_app_state;
    use http_body_util::BodyExt;
    use std::net::Ipv4Addr;
    use uuid::Uuid;

    fn test_state() -> (AppState, std::path::PathBuf) {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let tmp = std::env::temp_dir().join(format!("adgod_import_test_{}", Uuid::new_v4()));
        let cfg_store = ConfigStore::load_or_default(tmp.join("AdGodHome.yaml")).unwrap();
        let state = create_app_state(cfg_store, &tmp.join("work")).unwrap();
        (state, tmp)
    }

    #[tokio::test]
    async fn deeplink_encoding_and_profile_fields_follow_protocol_6_3() {
        let (state, tmp) = test_state();
        state
            .config
            .update(|c| {
                c.http.address = "0.0.0.0:3000".into();
                c.dns.port = 5353;
                c.tls.allow_unencrypted_doh = true;
            })
            .await
            .unwrap();

        let resp = handle_client_import_profile(
            state,
            HeaderMap::new(),
            ClientImportProfileReq {
                target: Some("desktop".into()),
                host: Some("192.168.1.7".into()),
                preferred_protocol: Some("doh".into()),
                client_id: Some("desktop-win".into()),
                register_client: false,
                include_read_only_token: false,
                allow_insecure_tls: Some(false),
                sync_config: true,
            },
        )
        .await;
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();

        let link = body["deepLink"].as_str().unwrap();
        assert!(link.starts_with("adgod://home?"));
        let parsed = url::Url::parse(link).unwrap();
        let q: std::collections::HashMap<String, String> = parsed.query_pairs().into_owned().collect();

        assert_eq!(q.get("v").map(String::as_str), Some("1"));
        assert_eq!(q.get("host").map(String::as_str), Some("192.168.1.7"));
        assert_eq!(q.get("api").map(String::as_str), Some("http://192.168.1.7:3000"));
        assert_eq!(q.get("proto").map(String::as_str), Some("doh"));
        // DoH base URL must NOT pre-append clientId
        assert_eq!(
            q.get("doh").map(String::as_str),
            Some("http://192.168.1.7:3000/dns-query")
        );
        assert_eq!(q.get("udp").map(String::as_str), Some("192.168.1.7:5353"));
        assert_eq!(q.get("cid").map(String::as_str), Some("desktop-win"));
        assert_eq!(q.get("name").map(String::as_str), Some("AdGod Home"));
        assert_eq!(q.get("insecure").map(String::as_str), Some("0"));
        assert_eq!(q.get("sync").map(String::as_str), Some("1"));
        assert_eq!(q.get("target").map(String::as_str), Some("desktop"));
        assert!(!q.contains_key("token"));

        let prof = &body["profile"];
        assert_eq!(prof["profileVersion"], 1);
        assert_eq!(prof["type"], "adgod-home-connect");
        assert_eq!(prof["name"], "AdGod Home");
        assert_eq!(prof["version"], APP_VERSION);
        assert_eq!(prof["host"], "192.168.1.7");
        assert_eq!(prof["apiUrl"], "http://192.168.1.7:3000");
        assert_eq!(prof["preferredProtocol"], "doh");
        assert_eq!(prof["dnsAddresses"]["udp"], "udp://192.168.1.7:5353");
        assert_eq!(prof["dnsAddresses"]["tcp"], "tcp://192.168.1.7:5353");
        assert_eq!(
            prof["dnsAddresses"]["doh"],
            "http://192.168.1.7:3000/dns-query"
        );
        assert_eq!(prof["clientId"], "desktop-win");
        assert_eq!(prof["allowInsecureTls"], false);
        assert!(prof["apiToken"].is_null());
        assert_eq!(prof["syncConfig"], true);
        assert_eq!(prof["deepLink"], link);
        assert!(body["tokenCreated"].is_null());
        assert_eq!(body["clientRegistered"], false);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn mints_read_only_token_and_registers_client_idempotently() {
        let (state, tmp) = test_state();

        let req = ClientImportProfileReq {
            target: Some("android".into()),
            host: Some("192.168.2.10".into()),
            preferred_protocol: Some("udp".into()),
            client_id: Some("android-phone".into()),
            register_client: true,
            include_read_only_token: true,
            allow_insecure_tls: Some(false),
            sync_config: false,
        };

        let r1 = handle_client_import_profile(state.clone(), HeaderMap::new(), req.clone()).await;
        assert_eq!(r1.status(), StatusCode::OK);
        let j1: serde_json::Value =
            serde_json::from_slice(&r1.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(j1["tokenCreated"]["readOnly"], true);
        assert_eq!(j1["clientRegistered"], true);
        let tok = j1["profile"]["apiToken"].as_str().unwrap().to_string();
        assert!(tok.starts_with("agh_"));
        assert!(j1["deepLink"].as_str().unwrap().contains(&format!("token={tok}")));

        // Repeat with same clientId, without issuing a second token
        let mut req2 = req;
        req2.include_read_only_token = false;
        let r2 = handle_client_import_profile(state.clone(), HeaderMap::new(), req2).await;
        assert_eq!(r2.status(), StatusCode::OK);
        let j2: serde_json::Value =
            serde_json::from_slice(&r2.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(j2["clientRegistered"], true);

        let cfg = state.config.snapshot();
        let matching_clients = cfg
            .clients
            .persistent
            .iter()
            .filter(|c| c.ids.iter().any(|id| id.eq_ignore_ascii_case("android-phone")))
            .count();
        assert_eq!(matching_clients, 1);
        assert_eq!(cfg.auth.api_tokens.len(), 1);
        assert!(cfg.auth.api_tokens[0].read_only);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn host_selection_prefers_server_name_then_lan_ipv4() {
        let mut cfg = HomeConfig::default();
        let ips = vec![
            IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
            IpAddr::V4(Ipv4Addr::new(192, 168, 50, 8)),
        ];
        assert_eq!(
            select_default_host(&cfg, Some("127.0.0.1:3000"), &ips),
            "192.168.50.8"
        );
        cfg.tls.server_name = "dns.home.lan".into();
        assert_eq!(
            select_default_host(&cfg, Some("192.168.50.8:3000"), &ips),
            "dns.home.lan"
        );
    }

    #[tokio::test]
    async fn rejects_invalid_inputs_and_unavailable_protocols() {
        let (state, tmp) = test_state();

        let bad_cases = vec![
            ClientImportProfileReq {
                host: Some("javascript:alert(1)".into()),
                ..Default::default()
            },
            ClientImportProfileReq {
                client_id: Some("../bad".into()),
                ..Default::default()
            },
            ClientImportProfileReq {
                client_id: Some("a".repeat(65)),
                ..Default::default()
            },
            ClientImportProfileReq {
                preferred_protocol: Some("ftp".into()),
                ..Default::default()
            },
            ClientImportProfileReq {
                preferred_protocol: Some("dot".into()),
                ..Default::default()
            },
            ClientImportProfileReq {
                preferred_protocol: Some("doq".into()),
                ..Default::default()
            },
            ClientImportProfileReq {
                target: Some("linux".into()),
                ..Default::default()
            },
            ClientImportProfileReq {
                register_client: true,
                client_id: None,
                ..Default::default()
            },
        ];

        for case in bad_cases {
            let resp = handle_client_import_profile(state.clone(), HeaderMap::new(), case).await;
            assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn supports_macos_and_ios_targets_defaults_and_mobile_loopback_check() {
        let (state, tmp) = test_state();
        state
            .config
            .update(|c| {
                c.http.address = "0.0.0.0:3000".into();
                c.dns.port = 53;
                c.tls.allow_unencrypted_doh = true;
            })
            .await
            .unwrap();

        let mac_resp = handle_client_import_profile(
            state.clone(),
            HeaderMap::new(),
            ClientImportProfileReq {
                target: Some("macos".into()),
                host: Some("192.168.1.9".into()),
                register_client: true,
                ..Default::default()
            },
        )
        .await;
        assert_eq!(mac_resp.status(), StatusCode::OK);
        let mac_json: serde_json::Value =
            serde_json::from_slice(&mac_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert_eq!(mac_json["profile"]["clientId"], "macos-mac");
        assert!(mac_json["deepLink"].as_str().unwrap().contains("target=macos"));
        assert!(mac_json["deepLink"].as_str().unwrap().contains("cid=macos-mac"));

        let ios_resp = handle_client_import_profile(
            state.clone(),
            HeaderMap::new(),
            ClientImportProfileReq {
                target: Some("ios".into()),
                host: Some("192.168.1.9".into()),
                register_client: true,
                include_read_only_token: true,
                ..Default::default()
            },
        )
        .await;
        assert_eq!(ios_resp.status(), StatusCode::OK);
        let ios_json: serde_json::Value =
            serde_json::from_slice(&ios_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert_eq!(ios_json["profile"]["clientId"], "ios-iphone");
        assert_eq!(ios_json["tokenCreated"]["readOnly"], true);
        assert!(ios_json["deepLink"].as_str().unwrap().contains("target=ios"));
        assert!(ios_json["deepLink"].as_str().unwrap().contains("cid=ios-iphone"));

        let cfg = state.config.snapshot();
        assert!(cfg
            .clients
            .persistent
            .iter()
            .any(|c| c.name == "AdGod for macOS (macos-mac)"));
        assert!(cfg
            .clients
            .persistent
            .iter()
            .any(|c| c.name == "AdGod for iOS (ios-iphone)"));

        assert!(is_mobile_loopback_warning(Some("ios"), "127.0.0.1"));
        assert!(is_mobile_loopback_warning(Some("android"), "localhost"));
        assert!(!is_mobile_loopback_warning(Some("ios"), "192.168.1.9"));
        assert!(!is_mobile_loopback_warning(Some("macos"), "127.0.0.1"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
