use crate::config::models::{AppSettings, ManagedApp};
use crate::dns::server::DnsService;
use crate::engine::adblock_engine::AdblockManager;
use crate::engine::browsing_security::BrowsingSecurityEngine;
use crate::engine::company_db::lookup_company_owned;
use crate::engine::html_injector::{build_dom_shield_script, inject_into_html};
use crate::engine::stealth::{apply_request_stealth, apply_response_stealth, webrtc_blocker_script};
use crate::engine::userscripts::matching_scripts;
use crate::proxy::outbound::{resolve_active_target, should_use_proxy};
use crate::proxy::process_lookup::ProcessInfo;
use crate::telemetry::log_bus::{FilterLogEvent, LogBus, LogStatus};
use crate::telemetry::sqlite::{StatKind, StatsDb};
use arc_swap::ArcSwap;
use bytes::Bytes;
use chrono::Utc;
use http_body_util::{BodyExt, Full};
use hyper::body::{Body, Incoming};
use hyper::header::{HeaderMap, HeaderValue, CONTENT_TYPE, HOST, LOCATION, REFERER};
use hyper::{Method, Request, Response, StatusCode};
use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use url::Url;

pub type BoxBody = Full<Bytes>;

pub const BUILTIN_HTTPS_EXCLUSIONS: &[&str] = &[
    // Financial & payment gateways
    "*.alipay.com",
    "*.tenpay.com",
    "*.unionpay.com",
    "*.icbc.com.cn",
    "*.ccb.com",
    "*.boc.cn",
    "*.abchina.com",
    "*.cmbchina.com",
    "*.bankcomm.com",
    "*.psbc.com",
    "*.paypal.com",
    "*.stripe.com",
    "*.chase.com",
    "*.bankofamerica.com",
    "*.wellsfargo.com",
    "*.hsbc.*",
    "*.citibank.*",
    "*.wise.com",
    // Auth, OS, CA revocation & pinned desktop services
    "*.apple.com",
    "*.icloud.com",
    "*.microsoft.com",
    "*.windows.com",
    "*.windowsupdate.com",
    "*.live.com",
    "*.office.com",
    "*.office365.com",
    "*.msftconnecttest.com",
    "accounts.google.com",
    "*.googleapis.com",
    "*.digicert.com",
    "*.letsencrypt.org",
    "*.globalsign.com",
    "*.sectigo.com",
    "*.verisign.com",
    "ocsp.*",
    "crl.*",
    "*.steampowered.com",
    "*.steamcommunity.com",
    "*.discord.com",
    "*.discordapp.com",
    "*.telegram.org",
    "*.wechat.com",
    "*.weixin.qq.com",
    "*.pay.qq.com",
    "*.ptlogin2.qq.com",
    "*.github.com",
    "*.githubusercontent.com",
    "*.docker.io",
    "*.npmjs.org",
    "*.pypi.org",
    "*.crates.io",
    "*.mozilla.org",
    "*.mozilla.com",
    "*.mozilla.net",
    // AI streaming / strict Cloudflare TLS & SSE sites (bypass MITM body buffering while still routing via proxy)
    "*.chatgpt.com",
    "*.openai.com",
    "*.oaistatic.com",
    "*.oaiusercontent.com",
    "*.claude.ai",
    "*.anthropic.com",
];

pub fn format_error_chain(err: &(dyn std::error::Error + 'static)) -> String {
    let mut parts = vec![err.to_string()];
    let mut cur = err.source();
    while let Some(src) = cur {
        let s = src.to_string();
        if !s.is_empty() && parts.last().map(|p| p != &s).unwrap_or(true) {
            parts.push(s);
        }
        cur = src.source();
    }
    parts.join(" -> ")
}

pub fn is_known_trusted_browser(exe_name: &str) -> bool {
    let lower = exe_name.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "chrome.exe"
            | "msedge.exe"
            | "brave.exe"
            | "opera.exe"
            | "vivaldi.exe"
            | "arc.exe"
            | "360chrome.exe"
            | "360se.exe"
            | "qqbrowser.exe"
            | "sogouexplorer.exe"
            | "quark.exe"
            | "centbrowser.exe"
            | "thorium.exe"
            | "yandex.exe"
            | "msedgewebview2.exe"
            | "chromium.exe"
    ) {
        return true;
    }
    if matches!(
        lower.as_str(),
        "firefox.exe" | "waterfox.exe" | "librewolf.exe" | "zen.exe" | "floorp.exe"
    ) {
        return crate::system::win_cert::is_firefox_enterprise_roots_enabled();
    }
    false
}

const TRANSPARENT_GIF: &[u8] = &[
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00,
    0x00, 0xff, 0xff, 0xff, 0x21, 0xf9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00, 0x3b,
];

#[derive(Clone)]
pub struct ProxyContext {
    pub data_dir: PathBuf,
    pub settings: Arc<RwLock<AppSettings>>,
    pub adblock: AdblockManager,
    pub browsing_security: BrowsingSecurityEngine,
    pub dns: DnsService,
    pub log_bus: LogBus,
    pub stats_db: StatsDb,
    pub upstream_direct: reqwest::Client,
    pub upstream_proxied: Arc<ArcSwap<Option<(String, reqwest::Client)>>>,
    pub pinned_bypass_hosts: Arc<dashmap::DashSet<String>>,
    pub tls_fail_counts: Arc<dashmap::DashMap<String, u32>>,
    pub auto_bypass_https_apps: Arc<dashmap::DashSet<String>>,
    pub discovered_apps: Arc<dashmap::DashMap<String, ManagedApp>>,
}

impl ProxyContext {
    pub fn build_direct_client(dns: DnsService) -> reqwest::Client {
        struct AdGodResolver(DnsService);
        impl reqwest::dns::Resolve for AdGodResolver {
            fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
                let dns = self.0.clone();
                let host = name.as_str().to_string();
                Box::pin(async move {
                    let ips = dns
                        .resolve_ip(&host)
                        .await
                        .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e)) as Box<dyn std::error::Error + Send + Sync>)?;
                    let addrs: Vec<SocketAddr> = ips.into_iter().map(|ip| SocketAddr::new(ip, 0)).collect();
                    let iter: reqwest::dns::Addrs = Box::new(addrs.into_iter());
                    Ok(iter)
                })
            }
        }

        // CRITICAL: .no_proxy() prevents routing direct requests back into system proxy,
        // and disabling automatic decompression keeps Content-Encoding consistent with raw bytes.
        reqwest::Client::builder()
            .no_proxy()
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .dns_resolver(Arc::new(AdGodResolver(dns)))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .danger_accept_invalid_certs(false)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    }

    pub fn build_proxied_client(settings: &AppSettings) -> Option<(String, reqwest::Client)> {
        let target = resolve_active_target(settings)?;
        let url = target.to_reqwest_url();
        let proxy = reqwest::Proxy::all(&url).ok()?;
        let client = reqwest::Client::builder()
            .proxy(proxy)
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .danger_accept_invalid_certs(false)
            .build()
            .ok()?;
        Some((target.label, client))
    }

    pub fn rebuild_upstream_proxy(&self, settings: &AppSettings) {
        let next = Self::build_proxied_client(settings);
        self.upstream_proxied.store(Arc::new(next));
    }

    pub fn record_pinned_host(&self, host: &str) {
        let lower = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if lower.is_empty() {
            return;
        }
        if self.pinned_bypass_hosts.insert(lower) {
            let mut list: Vec<String> = self
                .pinned_bypass_hosts
                .iter()
                .map(|h| h.key().clone())
                .collect();
            list.sort();
            if let Ok(json) = serde_json::to_string_pretty(&list) {
                let _ = std::fs::write(self.data_dir.join("pinned_bypass.json"), json);
            }
        }
    }

    pub fn record_app_tls_failure(&self, exe_name: &str) -> bool {
        let lower = exe_name.trim().to_ascii_lowercase();
        if lower.is_empty() || lower == "unknown app" {
            return false;
        }
        if self.auto_bypass_https_apps.contains(&lower) {
            return false;
        }
        let mut entry = self.tls_fail_counts.entry(lower.clone()).or_insert(0);
        *entry += 1;
        if *entry >= 2 {
            self.auto_bypass_https_apps.insert(lower);
            return true;
        }
        false
    }

    pub fn app_filtering_flags(&self, proc_info: &ProcessInfo) -> (bool, bool) {
        let cfg = match self.settings.read() {
            Ok(g) => g,
            Err(_) => return (true, false),
        };
        if let Some(app) = cfg
            .apps
            .iter()
            .find(|a| a.exe_name.eq_ignore_ascii_case(&proc_info.exe_name))
        {
            return (app.filter_traffic, app.filter_https);
        }
        let lower = proc_info.exe_name.trim().to_ascii_lowercase();
        if !lower.is_empty() && self.auto_bypass_https_apps.contains(&lower) {
            return (true, false);
        }
        if cfg.network.https_browsers_only {
            return (true, is_known_trusted_browser(&proc_info.exe_name));
        }
        (true, true)
    }

    pub fn record_app_seen(&self, proc_info: &ProcessInfo, blocked: bool) {
        if proc_info.exe_name.is_empty() || proc_info.exe_name == "Unknown App" {
            return;
        }
        let key = proc_info.exe_name.to_ascii_lowercase();
        let now = Utc::now().timestamp_millis();
        self.discovered_apps
            .entry(key)
            .and_modify(|a| {
                a.last_seen_ms = now;
                a.requests_count += 1;
                if blocked {
                    a.blocked_count += 1;
                }
            })
            .or_insert_with(|| ManagedApp {
                exe_name: proc_info.exe_name.clone(),
                exe_path: proc_info.exe_path.clone(),
                display_name: proc_info
                    .exe_name
                    .strip_suffix(".exe")
                    .or_else(|| proc_info.exe_name.strip_suffix(".EXE"))
                    .unwrap_or(&proc_info.exe_name)
                    .to_string(),
                filter_traffic: true,
                filter_https: true,
                last_seen_ms: now,
                requests_count: 1,
                blocked_count: if blocked { 1 } else { 0 },
            });
    }

    pub fn should_exclude_https(&self, host: &str) -> bool {
        let lower = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if crate::proxy::outbound::is_lan_or_loopback(&lower) {
            return true;
        }
        if self.pinned_bypass_hosts.contains(&lower) {
            return true;
        }
        let cfg = match self.settings.read() {
            Ok(g) => g,
            Err(_) => return false,
        };
        if !cfg.network.https_filtering {
            return true;
        }
        if cfg.network.use_builtin_https_exclusions {
            for pat in BUILTIN_HTTPS_EXCLUSIONS {
                if wildcard_match(pat, &lower) {
                    return true;
                }
            }
        }
        for pat in &cfg.network.https_exclusions {
            let p = pat.trim().to_ascii_lowercase();
            if p.is_empty() {
                continue;
            }
            if wildcard_match(&p, &lower) {
                return true;
            }
        }
        false
    }
}

pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    if let Some(suffix) = pattern.strip_prefix("*.") {
        return text == suffix || text.ends_with(&format!(".{suffix}"));
    }
    if let Some(prefix) = pattern.strip_suffix(".*") {
        return text.starts_with(&format!("{prefix}."));
    }
    text == pattern
}

fn infer_request_type(url: &str, headers: &HeaderMap, method: &Method) -> &'static str {
    if let Some(dest) = headers.get("sec-fetch-dest").and_then(|v| v.to_str().ok()) {
        return match dest {
            "document" | "iframe" | "frame" => "document",
            "script" => "script",
            "image" => "image",
            "style" => "stylesheet",
            "font" => "font",
            "media" | "audio" | "video" => "media",
            "empty" => "xmlhttprequest",
            _ => "other",
        };
    }
    let path = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    if path.ends_with(".js") || path.ends_with(".mjs") {
        return "script";
    }
    if path.ends_with(".css") {
        return "stylesheet";
    }
    if path.ends_with(".png")
        || path.ends_with(".jpg")
        || path.ends_with(".jpeg")
        || path.ends_with(".gif")
        || path.ends_with(".webp")
        || path.ends_with(".svg")
        || path.ends_with(".ico")
    {
        return "image";
    }
    if path.ends_with(".woff") || path.ends_with(".woff2") || path.ends_with(".ttf") {
        return "font";
    }
    if let Some(accept) = headers.get("accept").and_then(|v| v.to_str().ok()) {
        if accept.contains("text/html") && method == Method::GET {
            return "document";
        }
        if accept.contains("text/css") {
            return "stylesheet";
        }
        if accept.contains("image/") {
            return "image";
        }
    }
    "xmlhttprequest"
}

fn extract_source_info(headers: &HeaderMap) -> (String, String) {
    let source_url = headers
        .get(REFERER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let source_host = Url::parse(&source_url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    (source_url, source_host)
}

fn build_blocked_response(request_type: &str, rule: &str) -> Response<BoxBody> {
    let (status, content_type, body): (StatusCode, &str, Vec<u8>) = match request_type {
        "image" => (StatusCode::OK, "image/gif", TRANSPARENT_GIF.to_vec()),
        "script" => (
            StatusCode::OK,
            "application/javascript; charset=utf-8",
            b"/* Blocked by AdGod */".to_vec(),
        ),
        "stylesheet" => (
            StatusCode::OK,
            "text/css; charset=utf-8",
            b"/* Blocked by AdGod */".to_vec(),
        ),
        _ => (
            StatusCode::FORBIDDEN,
            "text/plain; charset=utf-8",
            format!("Blocked by AdGod ({rule})").into_bytes(),
        ),
    };
    let mut resp = Response::builder()
        .status(status)
        .header(CONTENT_TYPE, content_type)
        .header("x-adgod-blocked", "1")
        .header("cache-control", "no-store")
        .body(Full::new(Bytes::from(body)))
        .unwrap();
    let _ = resp.headers_mut();
    resp
}

fn estimate_saved_bytes(request_type: &str) -> u64 {
    match request_type {
        "script" => 38_000,
        "image" => 52_000,
        "media" => 180_000,
        "document" => 24_000,
        "stylesheet" => 12_000,
        _ => 4_500,
    }
}

fn strip_hop_by_hop(headers: &mut HeaderMap) {
    let mut to_remove: HashSet<String> = [
        "connection",
        "keep-alive",
        "proxy-authenticate",
        "proxy-authorization",
        "proxy-connection",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    if let Some(conn) = headers.get("connection").and_then(|v| v.to_str().ok()) {
        for part in conn.split(',') {
            let name = part.trim().to_ascii_lowercase();
            if !name.is_empty() {
                to_remove.insert(name);
            }
        }
    }
    for name in to_remove {
        headers.remove(name.as_str());
    }
}

pub async fn handle_http_request(
    ctx: ProxyContext,
    req: Request<Incoming>,
    scheme: &str,
    default_host: Option<&str>,
    proc_info: ProcessInfo,
) -> Response<BoxBody> {
    let start = Instant::now();
    let method = req.method().clone();
    let mut headers = req.headers().clone();
    let uri = req.uri().clone();

    // Construct full URL
    let mut full_url = if uri.scheme().is_some() {
        uri.to_string()
    } else {
        let host = default_host
            .map(String::from)
            .or_else(|| {
                headers
                    .get(HOST)
                    .and_then(|v| v.to_str().ok())
                    .map(String::from)
            })
            .unwrap_or_default();
        let path_q = uri.path_and_query().map(|p| p.as_str()).unwrap_or("/");
        format!("{scheme}://{host}{path_q}")
    };

    // Handle Browsing Security temporary bypass redirect endpoint
    if let Ok(parsed) = Url::parse(&full_url) {
        if parsed.path() == "/__adgod_bypass" {
            let mut token = None;
            let mut target = None;
            for (k, v) in parsed.query_pairs() {
                if k == "token" {
                    token = Some(v.into_owned());
                } else if k == "target" {
                    target = Some(v.into_owned());
                }
            }
            if let Some(tok) = token {
                if ctx.browsing_security.redeem_bypass_token(&tok).is_some() {
                    let loc = target.unwrap_or_else(|| "/".to_string());
                    return Response::builder()
                        .status(StatusCode::FOUND)
                        .header(LOCATION, loc)
                        .body(Full::new(Bytes::from_static(b"Redirecting...")))
                        .unwrap();
                }
            }
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Full::new(Bytes::from_static(b"Invalid or expired bypass token")))
                .unwrap();
        }
    }

    let req_host = Url::parse(&full_url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    let (source_url, source_host) = extract_source_info(&headers);
    let request_type = infer_request_type(&full_url, &headers, &method);
    let (company, category) = lookup_company_owned(&req_host);
    let proto_label = scheme.to_ascii_uppercase();

    let (filter_traffic, _) = ctx.app_filtering_flags(&proc_info);
    let cfg_snapshot = ctx.settings.read().map(|g| g.clone()).unwrap_or_default();
    let active = cfg_snapshot.protection_enabled && filter_traffic;

    // 1. Browsing Security check
    if active && cfg_snapshot.browsing_security.enabled && ctx.browsing_security.is_threat(&req_host) {
        let dur = start.elapsed().as_millis() as u64;
        ctx.record_app_seen(&proc_info, true);
        ctx.log_bus.push(FilterLogEvent::new(
            &proto_label,
            method.as_str(),
            &full_url,
            &req_host,
            request_type,
            LogStatus::Threat,
            Some(200),
            &proc_info.exe_name,
            &company,
            "Malware / Phishing",
            Some(format!("||{}^ (Threat DB)", req_host)),
            Some("浏览安全威胁库".to_string()),
            vec![],
            4_096,
            dur,
        ));
        ctx.stats_db.record(
            StatKind::ThreatBlocked,
            &company,
            "Malware / Phishing",
            &proc_info.exe_name,
            &proc_info.exe_path,
            &req_host,
            4_096,
        );
        let html = ctx.browsing_security.render_warning_html(&req_host, &full_url);
        return Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, "text/html; charset=utf-8")
            .header("x-adgod-threat-blocked", "1")
            .body(Full::new(Bytes::from(html)))
            .unwrap();
    }

    // 2. Adblock & Stealth tracker check
    if active && (cfg_snapshot.ad_blocker.enabled || cfg_snapshot.stealth.block_trackers) {
        let decision = ctx.adblock.check_request(
            &full_url,
            &source_url,
            request_type,
            method.as_str(),
            &source_host,
            &req_host,
        );
        if decision.blocked {
            let should_block = if decision.is_tracker {
                cfg_snapshot.stealth.block_trackers || cfg_snapshot.ad_blocker.enabled
            } else {
                cfg_snapshot.ad_blocker.enabled
            };
            if should_block {
                let saved = estimate_saved_bytes(request_type);
                let rule_str = decision.rule.clone().unwrap_or_else(|| "matched".into());
                let dur = start.elapsed().as_millis() as u64;
                ctx.record_app_seen(&proc_info, true);
                ctx.log_bus.push(FilterLogEvent::new(
                    &proto_label,
                    method.as_str(),
                    &full_url,
                    &req_host,
                    request_type,
                    LogStatus::Blocked,
                    Some(403),
                    &proc_info.exe_name,
                    &company,
                    &category,
                    decision.rule,
                    decision.filter_list,
                    vec![],
                    saved,
                    dur,
                ));
                ctx.stats_db.record(
                    if decision.is_tracker {
                        StatKind::TrackerBlocked
                    } else {
                        StatKind::AdBlocked
                    },
                    &company,
                    &category,
                    &proc_info.exe_name,
                    &proc_info.exe_path,
                    &req_host,
                    saved,
                );
                return build_blocked_response(request_type, &rule_str);
            }
        }
    }

    // 3. Apply Stealth Mode mutations to outgoing request
    let mut stealth_actions = Vec::new();
    let allowlisted = ctx.adblock.is_domain_allowlisted(&source_host, &req_host);
    if active && !allowlisted {
        stealth_actions = apply_request_stealth(
            &mut full_url,
            &mut headers,
            &req_host,
            &source_host,
            &cfg_snapshot.stealth,
        );
    }

    // Collect request body
    let body_bytes = match req.into_body().collect().await {
        Ok(c) => c.to_bytes(),
        Err(e) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Full::new(Bytes::from(format!("Read body error: {e}"))))
                .unwrap();
        }
    };

    strip_hop_by_hop(&mut headers);
    headers.remove(HOST);
    headers.remove(hyper::header::CONTENT_LENGTH);

    // Ensure HTML documents negotiate encodings supported by html_injector (avoid zstd)
    if request_type == "document" {
        if let Some(ae) = headers
            .get(hyper::header::ACCEPT_ENCODING)
            .and_then(|v| v.to_str().ok())
        {
            if ae.to_ascii_lowercase().contains("zstd") {
                headers.insert(
                    hyper::header::ACCEPT_ENCODING,
                    HeaderValue::from_static("gzip, deflate, br"),
                );
            }
        }
    }

    // 4. Forward upstream via routed outbound proxy (if matched) or direct (.no_proxy() + DoH/DoT DNS)
    let use_proxy = should_use_proxy(&req_host, &cfg_snapshot);
    let proxied_entry = if use_proxy {
        ctx.upstream_proxied.load().as_ref().clone()
    } else {
        None
    };

    let send_once = |client: &reqwest::Client| {
        let mut r = client
            .request(method.clone(), &full_url)
            .body(body_bytes.clone());
        for (k, v) in headers.iter() {
            r = r.header(k, v);
        }
        r.send()
    };

    let up_resp = if let Some((proxy_label, proxied_client)) = proxied_entry {
        match send_once(&proxied_client).await {
            Ok(r) => {
                stealth_actions.push(format!("Via Proxy: {proxy_label}"));
                r
            }
            Err(e) if cfg_snapshot.outbound_proxy.fallback_to_direct => {
                let proxy_err = format_error_chain(&e);
                tracing::warn!("Upstream proxy {proxy_label} error for {req_host}: {proxy_err}; falling back to direct");
                match send_once(&ctx.upstream_direct).await {
                    Ok(r) => {
                        stealth_actions.push("Proxy failed → Direct fallback".into());
                        r
                    }
                    Err(e2) => {
                        let direct_err = format_error_chain(&e2);
                        let msg = format!(
                            "AdGod upstream error (proxy {proxy_label}: {proxy_err}; direct: {direct_err})"
                        );
                        let dur = start.elapsed().as_millis() as u64;
                        ctx.log_bus.push(FilterLogEvent::new(
                            &proto_label,
                            method.as_str(),
                            &full_url,
                            &req_host,
                            request_type,
                            LogStatus::Bypassed,
                            Some(502),
                            &proc_info.exe_name,
                            &company,
                            &category,
                            Some(msg.clone()),
                            None,
                            stealth_actions,
                            0,
                            dur,
                        ));
                        return Response::builder()
                            .status(StatusCode::BAD_GATEWAY)
                            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                            .body(Full::new(Bytes::from(msg)))
                            .unwrap();
                    }
                }
            }
            Err(e) => {
                let proxy_err = format_error_chain(&e);
                let msg = format!("AdGod upstream proxy error ({proxy_label}): {proxy_err}");
                let dur = start.elapsed().as_millis() as u64;
                ctx.log_bus.push(FilterLogEvent::new(
                    &proto_label,
                    method.as_str(),
                    &full_url,
                    &req_host,
                    request_type,
                    LogStatus::Bypassed,
                    Some(502),
                    &proc_info.exe_name,
                    &company,
                    &category,
                    Some(msg.clone()),
                    None,
                    stealth_actions,
                    0,
                    dur,
                ));
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                    .body(Full::new(Bytes::from(msg)))
                    .unwrap();
            }
        }
    } else {
        match send_once(&ctx.upstream_direct).await {
            Ok(r) => r,
            Err(e) => {
                let direct_err = format_error_chain(&e);
                let msg = format!("AdGod upstream error: {direct_err}");
                let dur = start.elapsed().as_millis() as u64;
                ctx.log_bus.push(FilterLogEvent::new(
                    &proto_label,
                    method.as_str(),
                    &full_url,
                    &req_host,
                    request_type,
                    LogStatus::Bypassed,
                    Some(502),
                    &proc_info.exe_name,
                    &company,
                    &category,
                    Some(msg.clone()),
                    None,
                    stealth_actions,
                    0,
                    dur,
                ));
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                    .body(Full::new(Bytes::from(msg)))
                    .unwrap();
            }
        }
    };

    let status = up_resp.status();
    let mut resp_headers = HeaderMap::new();
    for (k, v) in up_resp.headers().iter() {
        resp_headers.append(k, v.clone());
    }
    let raw_body = match up_resp.bytes().await {
        Ok(b) => b.to_vec(),
        Err(e) => {
            return Response::builder()
                .status(StatusCode::BAD_GATEWAY)
                .body(Full::new(Bytes::from(format!("Upstream read err: {e}"))))
                .unwrap();
        }
    };

    strip_hop_by_hop(&mut resp_headers);

    // 5. Response stealth mode (3rd-party cookies)
    if active && !allowlisted {
        let mut resp_stealth =
            apply_response_stealth(&mut resp_headers, &req_host, &source_host, &cfg_snapshot.stealth);
        stealth_actions.append(&mut resp_stealth);
    }

    // 6. HTML Cosmetic CSS + WebRTC blocker + Userscripts injection
    let mut final_body = raw_body;
    if active && !allowlisted && status == StatusCode::OK {
        let (selectors, adblock_css) = if cfg_snapshot.ad_blocker.enabled {
            ctx.adblock.get_cosmetic_css(&full_url)
        } else {
            (vec![], String::new())
        };
        let mut scripts: Vec<(String, String)> = Vec::new();
        if cfg_snapshot.ad_blocker.enabled {
            let domain_selectors = ctx.adblock.get_domain_cosmetic_selectors(&req_host);
            scripts.push((
                "AdGod DOM Shield".into(),
                build_dom_shield_script(&domain_selectors),
            ));
        }
        if cfg_snapshot.stealth.enabled && cfg_snapshot.stealth.block_webrtc {
            scripts.push(("AdGod WebRTC Guard".into(), webrtc_blocker_script().into()));
        }
        for s in matching_scripts(&cfg_snapshot.extensions, &full_url) {
            scripts.push((s.name.clone(), s.code.clone()));
        }
        let script_refs: Vec<(&str, &str)> = scripts
            .iter()
            .map(|(n, c)| (n.as_str(), c.as_str()))
            .collect();
        let (maybe_body, did_inject) =
            inject_into_html(&mut resp_headers, final_body, &selectors, &adblock_css, &script_refs);
        final_body = maybe_body;
        if did_inject {
            stealth_actions.push(format!(
                "Injected {} CSS selector(s), {} script(s)",
                selectors.len(),
                script_refs.len()
            ));
        }
    }

    let final_status = if !stealth_actions.is_empty() {
        LogStatus::Modified
    } else {
        LogStatus::Allowed
    };
    let dur = start.elapsed().as_millis() as u64;
    ctx.record_app_seen(&proc_info, false);
    ctx.log_bus.push(FilterLogEvent::new(
        &proto_label,
        method.as_str(),
        &full_url,
        &req_host,
        request_type,
        final_status,
        Some(status.as_u16()),
        &proc_info.exe_name,
        &company,
        &category,
        None,
        None,
        stealth_actions,
        0,
        dur,
    ));
    ctx.stats_db.record(
        StatKind::Allowed,
        &company,
        &category,
        &proc_info.exe_name,
        &proc_info.exe_path,
        &req_host,
        0,
    );

    let mut out_resp = Response::new(Full::new(Bytes::from(final_body)));
    *out_resp.status_mut() = status;
    // Remove stale Content-Length if injection didn't touch it? Match exact body length!
    resp_headers.insert(
        hyper::header::CONTENT_LENGTH,
        HeaderValue::from_str(&out_resp.body().size_hint().exact().unwrap_or(0).to_string())
            .unwrap_or_else(|_| HeaderValue::from_static("0")),
    );
    *out_resp.headers_mut() = resp_headers;
    out_resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::log_bus::LogBus;
    use crate::telemetry::sqlite::StatsDb;
    use uuid::Uuid;

    #[test]
    fn browser_only_https_skips_desktop_apps_and_excludes_lan_and_banks() {
        let tmp = std::env::temp_dir().join(format!("adgod_https_policy_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let settings = AppSettings::default();
        let adblock = AdblockManager::new(&settings, &tmp);
        let bs = BrowsingSecurityEngine::new(&tmp);
        let log_bus = LogBus::new();
        let stats_db = StatsDb::open(&tmp.join("stats.db")).unwrap();
        let dns = DnsService::new(&settings, &tmp, log_bus.clone(), stats_db.clone());
        let ctx = ProxyContext {
            data_dir: tmp.clone(),
            settings: Arc::new(RwLock::new(settings.clone())),
            adblock,
            browsing_security: bs,
            dns: dns.clone(),
            log_bus,
            stats_db,
            upstream_direct: ProxyContext::build_direct_client(dns),
            upstream_proxied: Arc::new(ArcSwap::from_pointee(None)),
            pinned_bypass_hosts: Arc::new(dashmap::DashSet::new()),
            tls_fail_counts: Arc::new(dashmap::DashMap::new()),
            auto_bypass_https_apps: Arc::new(dashmap::DashSet::new()),
            discovered_apps: Arc::new(dashmap::DashMap::new()),
        };

        // Mainstream Windows-CA browsers are filtered
        assert_eq!(
            ctx.app_filtering_flags(&ProcessInfo {
                exe_name: "chrome.exe".into(),
                exe_path: String::new(),
            }),
            (true, true)
        );
        assert_eq!(
            ctx.app_filtering_flags(&ProcessInfo {
                exe_name: "msedge.exe".into(),
                exe_path: String::new(),
            }),
            (true, true)
        );
        // Desktop apps are passed through without HTTPS MITM
        assert_eq!(
            ctx.app_filtering_flags(&ProcessInfo {
                exe_name: "WeChat.exe".into(),
                exe_path: String::new(),
            }),
            (true, false)
        );
        assert_eq!(
            ctx.app_filtering_flags(&ProcessInfo {
                exe_name: "steam.exe".into(),
                exe_path: String::new(),
            }),
            (true, false)
        );
        assert_eq!(
            ctx.app_filtering_flags(&ProcessInfo {
                exe_name: "python.exe".into(),
                exe_path: String::new(),
            }),
            (true, false)
        );

        // LAN, routers, banks, payment & system domains excluded
        assert!(ctx.should_exclude_https("192.168.1.1"));
        assert!(ctx.should_exclude_https("localhost"));
        assert!(ctx.should_exclude_https("nas.local"));
        assert!(ctx.should_exclude_https("render.alipay.com"));
        assert!(ctx.should_exclude_https("accounts.google.com"));
        assert!(ctx.should_exclude_https("api.github.com"));
        assert!(!ctx.should_exclude_https("news.example.com"));

        // Auto-learning app bypass triggers on 2nd failure
        assert!(!ctx.record_app_tls_failure("chrome.exe"));
        assert!(ctx.record_app_tls_failure("chrome.exe"));
        assert_eq!(
            ctx.app_filtering_flags(&ProcessInfo {
                exe_name: "chrome.exe".into(),
                exe_path: String::new(),
            }),
            (true, false)
        );

        // Persistent pinned host saves to pinned_bypass.json
        ctx.record_pinned_host("pinned.example.com");
        assert!(tmp.join("pinned_bypass.json").exists());
        assert!(ctx.should_exclude_https("pinned.example.com"));

        // AI streaming & Cloudflare-strict domains bypass MITM body buffering
        assert!(ctx.should_exclude_https("chatgpt.com"));
        assert!(ctx.should_exclude_https("ws.chatgpt.com"));
        assert!(ctx.should_exclude_https("api.openai.com"));
        assert!(ctx.should_exclude_https("claude.ai"));

        // build_proxied_client returns chained client for auto-detected & manual upstream
        let mut pcfg = AppSettings::default();
        pcfg.outbound_proxy.auto_chain = true;
        pcfg.outbound_proxy.auto_detected_proxy = Some("http://127.0.0.1:7890".into());
        let built = ProxyContext::build_proxied_client(&pcfg);
        assert!(built.is_some());
        assert_eq!(built.unwrap().0, "http://127.0.0.1:7890");

        pcfg.outbound_proxy.manual_proxy = "http://127.0.0.1:7897".into();
        let built2 = ProxyContext::build_proxied_client(&pcfg);
        assert_eq!(built2.unwrap().0, "http://127.0.0.1:7897");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn format_error_chain_includes_nested_sources() {
        #[derive(Debug)]
        struct Inner(&'static str);
        impl std::fmt::Display for Inner {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.0)
            }
        }
        impl std::error::Error for Inner {}

        #[derive(Debug)]
        struct Outer(Inner);
        impl std::fmt::Display for Outer {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("outer failure")
            }
        }
        impl std::error::Error for Outer {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }

        let err = Outer(Inner("root cause refused"));
        let msg = format_error_chain(&err);
        assert!(msg.contains("outer failure"));
        assert!(msg.contains("root cause refused"));
    }

    #[tokio::test]
    #[ignore]
    async fn live_proxy_smoke_test_google_and_chatgpt() {
        let proxy_uri = std::env::var("ADGOD_SMOKE_PROXY")
            .unwrap_or_else(|_| "http://127.0.0.1:7890".into());
        let mut cfg = AppSettings::default();
        cfg.outbound_proxy.auto_chain = true;
        cfg.outbound_proxy.manual_proxy = proxy_uri.clone();

        let (label, client) = ProxyContext::build_proxied_client(&cfg).expect("proxied client");
        println!("Testing chained upstream via {label}");

        let r1 = client
            .get("https://www.google.com/generate_204")
            .send()
            .await
            .map_err(|e| format_error_chain(&e))
            .expect("google generate_204");
        println!("google status: {}", r1.status());
        assert_eq!(r1.status(), StatusCode::NO_CONTENT);

        let r2 = client
            .get("https://chatgpt.com/")
            .header("User-Agent", "Mozilla/5.0")
            .send()
            .await
            .map_err(|e| format_error_chain(&e))
            .expect("chatgpt.com");
        println!("chatgpt status: {}", r2.status());
        assert!(r2.status().as_u16() < 500);

        let (_stream, used_proxy) =
            crate::proxy::outbound::connect_tcp_for_host("chatgpt.com", 443, &cfg)
                .await
                .expect("CONNECT tunnel to chatgpt.com:443");
        assert!(used_proxy, "Expected tunnel to use proxy");
        println!("CONNECT tunnel used_proxy={used_proxy} OK");
    }
}
