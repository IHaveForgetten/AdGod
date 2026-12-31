use crate::config::models::{AppSettings, ManagedApp};
use crate::dns::server::DnsService;
use crate::engine::adblock_engine::AdblockManager;
use crate::engine::browsing_security::BrowsingSecurityEngine;
use crate::engine::company_db::lookup_company_owned;
use crate::engine::html_injector::{build_dom_shield_script, inject_into_html, is_html_response};
use crate::engine::resources::decode_redirect_data_uri;
use crate::engine::stealth::{apply_request_stealth, apply_response_stealth, webrtc_blocker_script};
use crate::engine::userscripts::matching_scripts;
use crate::proxy::outbound::{connect_tcp_for_host, resolve_active_target, should_use_proxy};
use crate::proxy::process_lookup::ProcessInfo;
use crate::telemetry::log_bus::{FilterLogEvent, LogBus, LogStatus};
use crate::telemetry::sqlite::{StatKind, StatsDb};
use arc_swap::ArcSwap;
use bytes::Bytes;
use chrono::Utc;
use http_body_util::{BodyExt, Empty, Full};
use hyper::body::{Body, Frame, Incoming};
use hyper::header::{HeaderMap, HeaderValue, CONTENT_LENGTH, CONTENT_TYPE, COOKIE, HOST, LOCATION, REFERER};
use hyper::{Method, Request, Response, StatusCode};
use std::collections::HashSet;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, RwLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use url::Url;

pub type BoxBody = http_body_util::combinators::BoxBody<Bytes, io::Error>;

const MAX_HTML_BUFFER_BYTES: usize = 8 * 1024 * 1024;
const MAX_BUFFERED_REQ_BYTES: u64 = 2 * 1024 * 1024;
const MAX_LOG_HEADERS: usize = 64;
const MAX_LOG_HEADER_VALUE_CHARS: usize = 512;

pub fn full_body(data: impl Into<Bytes>) -> BoxBody {
    Full::new(data.into())
        .map_err(|never| match never {})
        .boxed()
}

pub fn empty_body() -> BoxBody {
    Empty::<Bytes>::new()
        .map_err(|never| match never {})
        .boxed()
}

pub struct ChannelBody {
    rx: mpsc::Receiver<Result<Frame<Bytes>, io::Error>>,
}

impl ChannelBody {
    pub fn from_receiver(rx: mpsc::Receiver<Result<Frame<Bytes>, io::Error>>) -> BoxBody {
        Self { rx }.boxed()
    }
}

impl Body for ChannelBody {
    type Data = Bytes;
    type Error = io::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        self.rx.poll_recv(cx)
    }
}

struct MpscByteStream(mpsc::Receiver<Result<Bytes, io::Error>>);

impl futures_core::Stream for MpscByteStream {
    type Item = Result<Bytes, io::Error>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.0.poll_recv(cx)
    }
}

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
    "gemini.google.com",
    "aistudio.google.com",
    "generativelanguage.googleapis.com",
    "*.deepseek.com",
    "*.perplexity.ai",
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

pub fn is_http2_protocol_error(err_chain: &str) -> bool {
    let lower = err_chain.to_ascii_lowercase();
    lower.contains("http2")
        || lower.contains("protocol error")
        || lower.contains("stream error")
        || lower.contains("goaway")
        || lower.contains("refused_stream")
}

pub fn snapshot_headers(headers: &HeaderMap) -> Vec<(String, String)> {
    let mut out = Vec::with_capacity(headers.len().min(MAX_LOG_HEADERS));
    for (name, val) in headers.iter().take(MAX_LOG_HEADERS) {
        let raw_val = val.to_str().unwrap_or("<binary>");
        let truncated = if raw_val.chars().count() > MAX_LOG_HEADER_VALUE_CHARS {
            let cut: String = raw_val.chars().take(MAX_LOG_HEADER_VALUE_CHARS).collect();
            format!("{cut}…")
        } else {
            raw_val.to_string()
        };
        out.push((name.as_str().to_string(), truncated));
    }
    out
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
    pub upstream_direct_h1: reqwest::Client,
    pub upstream_proxied: Arc<ArcSwap<Option<(String, reqwest::Client, reqwest::Client)>>>,
    pub pinned_bypass_hosts: Arc<dashmap::DashSet<String>>,
    pub tls_fail_counts: Arc<dashmap::DashMap<String, u32>>,
    pub auto_bypass_https_apps: Arc<dashmap::DashSet<String>>,
    pub discovered_apps: Arc<dashmap::DashMap<String, ManagedApp>>,
}

struct AdGodResolver(DnsService);

impl reqwest::dns::Resolve for AdGodResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let dns = self.0.clone();
        let host = name.as_str().to_string();
        Box::pin(async move {
            let ips = dns.resolve_ip(&host).await.map_err(|e| {
                Box::new(io::Error::new(io::ErrorKind::Other, e))
                    as Box<dyn std::error::Error + Send + Sync>
            })?;
            let addrs: Vec<SocketAddr> = ips.into_iter().map(|ip| SocketAddr::new(ip, 0)).collect();
            let iter: reqwest::dns::Addrs = Box::new(addrs.into_iter());
            Ok(iter)
        })
    }
}

impl ProxyContext {
    pub fn build_direct_client(dns: DnsService) -> reqwest::Client {
        reqwest::Client::builder()
            .no_proxy()
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .dns_resolver(Arc::new(AdGodResolver(dns)))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(90))
            .danger_accept_invalid_certs(false)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    }

    pub fn build_direct_client_h1(dns: DnsService) -> reqwest::Client {
        reqwest::Client::builder()
            .no_proxy()
            .http1_only()
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .dns_resolver(Arc::new(AdGodResolver(dns)))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(90))
            .danger_accept_invalid_certs(false)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    }

    pub fn build_proxied_client(
        settings: &AppSettings,
    ) -> Option<(String, reqwest::Client, reqwest::Client)> {
        let target = resolve_active_target(settings)?;
        let url = target.to_reqwest_url();
        let proxy_h2 = reqwest::Proxy::all(&url).ok()?;
        let proxy_h1 = reqwest::Proxy::all(&url).ok()?;
        let client_h2 = reqwest::Client::builder()
            .proxy(proxy_h2)
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(90))
            .danger_accept_invalid_certs(false)
            .build()
            .ok()?;
        let client_h1 = reqwest::Client::builder()
            .proxy(proxy_h1)
            .http1_only()
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(90))
            .danger_accept_invalid_certs(false)
            .build()
            .ok()?;
        Some((target.label, client_h2, client_h1))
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

fn is_websocket_upgrade(headers: &HeaderMap) -> bool {
    let upgrade_ws = headers
        .get(hyper::header::UPGRADE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.eq_ignore_ascii_case("websocket"))
        .unwrap_or(false);
    let conn_upgrade = headers
        .get(hyper::header::CONNECTION)
        .and_then(|v| v.to_str().ok())
        .map(|s| {
            s.split(',')
                .any(|p| p.trim().eq_ignore_ascii_case("upgrade"))
        })
        .unwrap_or(false);
    upgrade_ws && conn_upgrade
}

fn infer_request_type(url: &str, headers: &HeaderMap, method: &Method) -> &'static str {
    if is_websocket_upgrade(headers) {
        return "websocket";
    }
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
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, content_type)
        .header("x-adgod-blocked", "1")
        .header("cache-control", "no-store")
        .body(full_body(body))
        .unwrap()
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
        "http2-settings",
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

fn collapse_cookie_headers(headers: &mut HeaderMap) {
    let cookies: Vec<String> = headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    if cookies.len() > 1 {
        let joined = cookies.join("; ");
        if let Ok(hv) = HeaderValue::from_str(&joined) {
            headers.insert(COOKIE, hv);
        }
    }
}

fn method_is_bodyless(method: &Method) -> bool {
    matches!(
        *method,
        Method::GET | Method::HEAD | Method::OPTIONS | Method::DELETE | Method::TRACE
    )
}

fn is_sse_response(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|ct| ct.to_ascii_lowercase().contains("text/event-stream"))
        .unwrap_or(false)
}

enum UpstreamStream {
    Plain(TcpStream),
    Tls(tokio_rustls::client::TlsStream<TcpStream>),
}

impl AsyncRead for UpstreamStream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            UpstreamStream::Plain(s) => Pin::new(s).poll_read(cx, buf),
            UpstreamStream::Tls(s) => Pin::new(s).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for UpstreamStream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            UpstreamStream::Plain(s) => Pin::new(s).poll_write(cx, buf),
            UpstreamStream::Tls(s) => Pin::new(s).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            UpstreamStream::Plain(s) => Pin::new(s).poll_flush(cx),
            UpstreamStream::Tls(s) => Pin::new(s).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            UpstreamStream::Plain(s) => Pin::new(s).poll_shutdown(cx),
            UpstreamStream::Tls(s) => Pin::new(s).poll_shutdown(cx),
        }
    }
}

fn build_upstream_tls_connector() -> tokio_rustls::TlsConnector {
    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut cfg = rustls::ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    tokio_rustls::TlsConnector::from(Arc::new(cfg))
}

#[allow(clippy::too_many_arguments)]
async fn handle_websocket_upgrade(
    ctx: ProxyContext,
    req: Request<Incoming>,
    scheme: &str,
    full_url: &str,
    req_host: &str,
    proc_info: ProcessInfo,
    cfg_snapshot: &AppSettings,
    company: &str,
    category: &str,
    mut stealth_actions: Vec<String>,
    start: Instant,
) -> Response<BoxBody> {
    let parsed = match Url::parse(full_url) {
        Ok(u) => u,
        Err(e) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(full_body(format!("Invalid WS URL: {e}")))
                .unwrap();
        }
    };
    let is_tls = scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("wss");
    let default_port = if is_tls { 443 } else { 80 };
    let port = parsed.port().unwrap_or(default_port);
    let path_q = if let Some(q) = parsed.query() {
        format!("{}?{q}", parsed.path())
    } else {
        parsed.path().to_string()
    };
    let proto_label = if is_tls { "WSS" } else { "WS" };
    let req_hdrs_snap = snapshot_headers(req.headers());

    let (tcp, used_proxy) = match connect_tcp_for_host(req_host, port, cfg_snapshot).await {
        Ok(pair) => pair,
        Err(e) => {
            ctx.log_bus.push(
                FilterLogEvent::new(
                    proto_label,
                    "GET",
                    full_url,
                    req_host,
                    "websocket",
                    LogStatus::Bypassed,
                    Some(502),
                    &proc_info.exe_name,
                    company,
                    category,
                    Some(format!("WS upstream connect failed: {e}")),
                    None,
                    stealth_actions,
                    0,
                    start.elapsed().as_millis() as u64,
                )
                .with_headers(req_hdrs_snap, vec![]),
            );
            return Response::builder()
                .status(StatusCode::BAD_GATEWAY)
                .body(full_body(format!("AdGod WS upstream error: {e}")))
                .unwrap();
        }
    };
    if used_proxy {
        stealth_actions.push("Via Proxy (WebSocket)".into());
    }

    let mut upstream = if is_tls {
        let connector = build_upstream_tls_connector();
        let Ok(server_name) = rustls::pki_types::ServerName::try_from(req_host.to_string()) else {
            return Response::builder()
                .status(StatusCode::BAD_GATEWAY)
                .body(full_body("Invalid TLS ServerName for WebSocket"))
                .unwrap();
        };
        match tokio::time::timeout(Duration::from_secs(10), connector.connect(server_name, tcp))
            .await
        {
            Ok(Ok(tls_stream)) => UpstreamStream::Tls(tls_stream),
            Ok(Err(e)) => {
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .body(full_body(format!("AdGod WSS TLS error: {e}")))
                    .unwrap();
            }
            Err(_) => {
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .body(full_body("AdGod WSS TLS timeout"))
                    .unwrap();
            }
        }
    } else {
        UpstreamStream::Plain(tcp)
    };

    // Build raw HTTP/1.1 Upgrade request
    let mut raw_req = format!("GET {path_q} HTTP/1.1\r\n");
    let has_host = req.headers().contains_key(HOST);
    if !has_host {
        let host_hdr = if port == default_port {
            req_host.to_string()
        } else {
            format!("{req_host}:{port}")
        };
        raw_req.push_str(&format!("Host: {host_hdr}\r\n"));
    }
    for (k, v) in req.headers().iter() {
        let kl = k.as_str().to_ascii_lowercase();
        if kl.starts_with("proxy-") || kl == "keep-alive" {
            continue;
        }
        if let Ok(vs) = v.to_str() {
            raw_req.push_str(&format!("{}: {}\r\n", k.as_str(), vs));
        }
    }
    raw_req.push_str("\r\n");

    if let Err(e) = upstream.write_all(raw_req.as_bytes()).await {
        return Response::builder()
            .status(StatusCode::BAD_GATEWAY)
            .body(full_body(format!("AdGod WS write error: {e}")))
            .unwrap();
    }

    // Read upstream response headers up to \r\n\r\n
    let mut resp_buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 2048];
    let header_end = loop {
        match tokio::time::timeout(Duration::from_secs(15), upstream.read(&mut tmp)).await {
            Ok(Ok(0)) => {
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .body(full_body("AdGod WS upstream closed prematurely"))
                    .unwrap();
            }
            Ok(Ok(n)) => {
                resp_buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = resp_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
                if resp_buf.len() > 32 * 1024 {
                    return Response::builder()
                        .status(StatusCode::BAD_GATEWAY)
                        .body(full_body("AdGod WS response headers too large"))
                        .unwrap();
                }
            }
            Ok(Err(e)) => {
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .body(full_body(format!("AdGod WS read error: {e}")))
                    .unwrap();
            }
            Err(_) => {
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .body(full_body("AdGod WS handshake timeout"))
                    .unwrap();
            }
        }
    };

    let head_str = String::from_utf8_lossy(&resp_buf[..header_end]);
    let leftover = resp_buf[header_end..].to_vec();
    let mut lines = head_str.split("\r\n").filter(|l| !l.is_empty());
    let status_line = lines.next().unwrap_or("");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse::<u16>().ok())
        .and_then(|c| StatusCode::from_u16(c).ok())
        .unwrap_or(StatusCode::BAD_GATEWAY);

    let mut resp_builder = Response::builder().status(status_code);
    let mut resp_headers_map = HeaderMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let kn = k.trim();
            let vt = v.trim();
            if let (Ok(hn), Ok(hv)) = (
                hyper::header::HeaderName::from_bytes(kn.as_bytes()),
                HeaderValue::from_str(vt),
            ) {
                resp_headers_map.append(hn.clone(), hv.clone());
                resp_builder = resp_builder.header(hn, hv);
            }
        }
    }

    let resp_hdrs_snap = snapshot_headers(&resp_headers_map);
    ctx.record_app_seen(&proc_info, false);
    ctx.log_bus.push(
        FilterLogEvent::new(
            proto_label,
            "GET",
            full_url,
            req_host,
            "websocket",
            if status_code == StatusCode::SWITCHING_PROTOCOLS {
                LogStatus::Allowed
            } else {
                LogStatus::Bypassed
            },
            Some(status_code.as_u16()),
            &proc_info.exe_name,
            company,
            category,
            None,
            Some("WebSocket 透传".into()),
            stealth_actions,
            0,
            start.elapsed().as_millis() as u64,
        )
        .with_headers(req_hdrs_snap, resp_hdrs_snap),
    );
    ctx.stats_db.record(
        StatKind::Allowed,
        company,
        category,
        &proc_info.exe_name,
        &proc_info.exe_path,
        req_host,
        0,
    );

    if status_code == StatusCode::SWITCHING_PROTOCOLS {
        tokio::spawn(async move {
            let upgraded = match hyper::upgrade::on(req).await {
                Ok(u) => u,
                Err(e) => {
                    tracing::debug!("WS upgrade failed: {e}");
                    return;
                }
            };
            let mut client_io = hyper_util::rt::TokioIo::new(upgraded);
            if !leftover.is_empty() {
                if client_io.write_all(&leftover).await.is_err() {
                    return;
                }
            }
            let _ = tokio::io::copy_bidirectional(&mut client_io, &mut upstream).await;
        });
        return resp_builder.body(empty_body()).unwrap();
    }

    resp_builder.body(full_body(leftover)).unwrap()
}

pub async fn handle_http_request(
    ctx: ProxyContext,
    req: Request<Incoming>,
    scheme: &str,
    default_host: Option<&str>,
    proc_info: ProcessInfo,
) -> Response<BoxBody> {
    handle_http_request_inner(ctx, req, scheme, default_host, false, proc_info).await
}

pub async fn handle_http_request_transparent(
    ctx: ProxyContext,
    req: Request<Incoming>,
    scheme: &str,
    fallback_ip: Option<&str>,
    proc_info: ProcessInfo,
) -> Response<BoxBody> {
    handle_http_request_inner(ctx, req, scheme, fallback_ip, true, proc_info).await
}

async fn handle_http_request_inner(
    ctx: ProxyContext,
    req: Request<Incoming>,
    scheme: &str,
    default_host: Option<&str>,
    prefer_host_header: bool,
    proc_info: ProcessInfo,
) -> Response<BoxBody> {
    let start = Instant::now();
    let method = req.method().clone();
    let mut headers = req.headers().clone();
    let uri = req.uri().clone();

    // Construct full URL (transparent mode prefers the HTTP Host: header over raw destination IP)
    let mut full_url = if uri.scheme().is_some() {
        uri.to_string()
    } else {
        let host = if prefer_host_header {
            headers
                .get(HOST)
                .and_then(|v| v.to_str().ok())
                .filter(|s| !s.trim().is_empty())
                .map(String::from)
                .or_else(|| default_host.map(String::from))
                .unwrap_or_default()
        } else {
            default_host
                .map(String::from)
                .or_else(|| {
                    headers
                        .get(HOST)
                        .and_then(|v| v.to_str().ok())
                        .map(String::from)
                })
                .unwrap_or_default()
        };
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
                        .body(full_body("Redirecting..."))
                        .unwrap();
                }
            }
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(full_body("Invalid or expired bypass token"))
                .unwrap();
        }
    }

    let req_host = Url::parse(&full_url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    let (source_url, source_host) = extract_source_info(&headers);
    let is_ws = is_websocket_upgrade(&headers);
    let request_type = infer_request_type(&full_url, &headers, &method);
    let (company, category) = lookup_company_owned(&req_host);
    let proto_label = scheme.to_ascii_uppercase();
    let req_hdrs_snap = snapshot_headers(&headers);

    let (filter_traffic, _) = ctx.app_filtering_flags(&proc_info);
    let cfg_snapshot = ctx.settings.read().map(|g| g.clone()).unwrap_or_default();
    let active = cfg_snapshot.protection_enabled && filter_traffic;

    // 1. Browsing Security check
    if active && cfg_snapshot.browsing_security.enabled && ctx.browsing_security.is_threat(&req_host)
    {
        let dur = start.elapsed().as_millis() as u64;
        ctx.record_app_seen(&proc_info, true);
        let html = ctx.browsing_security.render_warning_html(&req_host, &full_url);
        let resp = Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, "text/html; charset=utf-8")
            .header("x-adgod-threat-blocked", "1")
            .body(full_body(html))
            .unwrap();
        ctx.log_bus.push(
            FilterLogEvent::new(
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
            )
            .with_headers(req_hdrs_snap, snapshot_headers(resp.headers())),
        );
        ctx.stats_db.record(
            StatKind::ThreatBlocked,
            &company,
            "Malware / Phishing",
            &proc_info.exe_name,
            &proc_info.exe_path,
            &req_host,
            4_096,
        );
        return resp;
    }

    // 2. Adblock & Stealth tracker check (incl. $redirect stubs & $removeparam)
    let mut stealth_actions = Vec::new();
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
                let (resp, actions) = if let Some(ref uri_str) = decision.redirect_data_uri {
                    if let Some((mime, bytes)) = decode_redirect_data_uri(uri_str) {
                        let r = Response::builder()
                            .status(StatusCode::OK)
                            .header(CONTENT_TYPE, mime)
                            .header("x-adgod-blocked", "1")
                            .header("x-adgod-redirected", "1")
                            .header("cache-control", "no-store")
                            .body(full_body(bytes))
                            .unwrap();
                        (r, vec!["Redirected to stub".to_string()])
                    } else {
                        (build_blocked_response(request_type, &rule_str), vec![])
                    }
                } else {
                    (build_blocked_response(request_type, &rule_str), vec![])
                };
                ctx.log_bus.push(
                    FilterLogEvent::new(
                        &proto_label,
                        method.as_str(),
                        &full_url,
                        &req_host,
                        request_type,
                        LogStatus::Blocked,
                        Some(resp.status().as_u16()),
                        &proc_info.exe_name,
                        &company,
                        &category,
                        decision.rule,
                        decision.filter_list,
                        actions,
                        saved,
                        dur,
                    )
                    .with_headers(req_hdrs_snap, snapshot_headers(resp.headers())),
                );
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
                return resp;
            }
        } else if let Some(new_url) = decision.rewritten_url {
            if new_url != full_url {
                full_url = new_url;
                stealth_actions.push("Applied $removeparam".into());
            }
        }
    }

    // 2.5 WebSocket upgrade pass-through (ws:// and MITM wss://)
    if is_ws {
        return handle_websocket_upgrade(
            ctx,
            req,
            scheme,
            &full_url,
            &req_host,
            proc_info,
            &cfg_snapshot,
            &company,
            &category,
            stealth_actions,
            start,
        )
        .await;
    }

    // 3. Apply Stealth Mode mutations to outgoing request
    let allowlisted = ctx.adblock.is_domain_allowlisted(&source_host, &req_host);
    if active && !allowlisted {
        let mut s_actions = apply_request_stealth(
            &mut full_url,
            &mut headers,
            &req_host,
            &source_host,
            &cfg_snapshot.stealth,
        );
        stealth_actions.append(&mut s_actions);
    }

    // Determine whether to buffer request body (<= 2 MiB allows HTTP/2->1 retry & proxy fallback)
    // or stream large uploads directly.
    let req_content_len = headers
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok());
    let stream_upload = req_content_len
        .map(|n| n > MAX_BUFFERED_REQ_BYTES)
        .unwrap_or(false)
        && !method_is_bodyless(&method);

    strip_hop_by_hop(&mut headers);
    collapse_cookie_headers(&mut headers);
    headers.remove(HOST);
    if !stream_upload {
        headers.remove(CONTENT_LENGTH);
    }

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

    let final_req_hdrs_snap = snapshot_headers(&headers);

    // 4. Forward upstream via chained proxy (with HTTP/2 -> HTTP/1.1 retry on same proxy) or direct
    let use_proxy = should_use_proxy(&req_host, &cfg_snapshot);
    let proxied_entry = if use_proxy {
        ctx.upstream_proxied.load().as_ref().clone()
    } else {
        None
    };

    let up_resp = if stream_upload {
        let (tx_req, rx_req) = mpsc::channel::<Result<Bytes, io::Error>>(16);
        let mut incoming_body = req.into_body();
        tokio::spawn(async move {
            while let Some(frame_res) = incoming_body.frame().await {
                match frame_res {
                    Ok(frame) => {
                        if let Ok(data) = frame.into_data() {
                            if !data.is_empty() && tx_req.send(Ok(data)).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx_req.send(Err(io::Error::new(io::ErrorKind::Other, e))).await;
                        break;
                    }
                }
            }
        });
        let req_body = reqwest::Body::wrap_stream(MpscByteStream(rx_req));
        let client = if let Some((ref label, ref h2, _)) = proxied_entry {
            stealth_actions.push(format!("Via Proxy: {label} (stream upload)"));
            h2
        } else {
            &ctx.upstream_direct
        };
        let mut rb = client.request(method.clone(), &full_url).body(req_body);
        for (k, v) in headers.iter() {
            rb = rb.header(k, v);
        }
        match rb.send().await {
            Ok(r) => r,
            Err(e) => {
                let err_chain = format_error_chain(&e);
                let msg = format!("AdGod upstream stream upload error: {err_chain}");
                let dur = start.elapsed().as_millis() as u64;
                ctx.log_bus.push(
                    FilterLogEvent::new(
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
                    )
                    .with_headers(final_req_hdrs_snap, vec![]),
                );
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                    .body(full_body(msg))
                    .unwrap();
            }
        }
    } else {
        let body_bytes = if method_is_bodyless(&method) {
            // Drain quickly and ignore empty body on GET/HEAD/etc.
            Bytes::new()
        } else {
            match req.into_body().collect().await {
                Ok(c) => c.to_bytes(),
                Err(e) => {
                    return Response::builder()
                        .status(StatusCode::BAD_REQUEST)
                        .body(full_body(format!("Read body error: {e}")))
                        .unwrap();
                }
            }
        };

        let send_once = |client: &reqwest::Client| {
            let mut r = client.request(method.clone(), &full_url);
            // CRITICAL: NEVER attach .body(Bytes::new()) on bodyless methods (GET/HEAD/etc.)
            // because Google Frontend / Gemini rejects HTTP/2 content-length:0 / non-END_STREAM frames with PROTOCOL_ERROR.
            if !body_bytes.is_empty() && !method_is_bodyless(&method) {
                r = r.body(body_bytes.clone());
            }
            for (k, v) in headers.iter() {
                r = r.header(k, v);
            }
            r.send()
        };

        if let Some((proxy_label, proxied_h2, proxied_h1)) = proxied_entry {
            match send_once(&proxied_h2).await {
                Ok(r) => {
                    stealth_actions.push(format!("Via Proxy: {proxy_label}"));
                    r
                }
                Err(e) => {
                    let proxy_err = format_error_chain(&e);
                    // Retry over HTTP/1.1 through the SAME proxy before giving up / falling back to direct
                    let retry_h1 = if is_http2_protocol_error(&proxy_err) {
                        tracing::info!(
                            "HTTP/2 protocol error via {proxy_label} for {req_host}: {proxy_err}; retrying HTTP/1.1 on same proxy"
                        );
                        Some(send_once(&proxied_h1).await)
                    } else {
                        None
                    };

                    match retry_h1 {
                        Some(Ok(r)) => {
                            stealth_actions.push(format!("Via Proxy: {proxy_label}"));
                            stealth_actions.push("HTTP/2 → HTTP/1.1 retry".into());
                            r
                        }
                        other => {
                            let effective_proxy_err = match other {
                                Some(Err(e_h1)) => format!(
                                    "{proxy_err}; h1_retry: {}",
                                    format_error_chain(&e_h1)
                                ),
                                _ => proxy_err,
                            };
                            if cfg_snapshot.outbound_proxy.fallback_to_direct {
                                tracing::warn!(
                                    "Upstream proxy {proxy_label} error for {req_host}: {effective_proxy_err}; falling back to direct"
                                );
                                match send_once(&ctx.upstream_direct).await {
                                    Ok(r) => {
                                        stealth_actions.push("Proxy failed → Direct fallback".into());
                                        r
                                    }
                                    Err(e2) => {
                                        let direct_err = format_error_chain(&e2);
                                        let msg = format!(
                                            "AdGod upstream error (proxy {proxy_label}: {effective_proxy_err}; direct: {direct_err})"
                                        );
                                        let dur = start.elapsed().as_millis() as u64;
                                        ctx.log_bus.push(
                                            FilterLogEvent::new(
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
                                            )
                                            .with_headers(final_req_hdrs_snap, vec![]),
                                        );
                                        return Response::builder()
                                            .status(StatusCode::BAD_GATEWAY)
                                            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                                            .body(full_body(msg))
                                            .unwrap();
                                    }
                                }
                            } else {
                                let msg = format!(
                                    "AdGod upstream proxy error ({proxy_label}): {effective_proxy_err}"
                                );
                                let dur = start.elapsed().as_millis() as u64;
                                ctx.log_bus.push(
                                    FilterLogEvent::new(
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
                                    )
                                    .with_headers(final_req_hdrs_snap, vec![]),
                                );
                                return Response::builder()
                                    .status(StatusCode::BAD_GATEWAY)
                                    .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                                    .body(full_body(msg))
                                    .unwrap();
                            }
                        }
                    }
                }
            }
        } else {
            match send_once(&ctx.upstream_direct).await {
                Ok(r) => r,
                Err(e) => {
                    let direct_err = format_error_chain(&e);
                    if is_http2_protocol_error(&direct_err) {
                        match send_once(&ctx.upstream_direct_h1).await {
                            Ok(r) => {
                                stealth_actions.push("HTTP/2 → HTTP/1.1 retry".into());
                                r
                            }
                            Err(e_h1) => {
                                let msg = format!(
                                    "AdGod upstream error: {direct_err}; h1_retry: {}",
                                    format_error_chain(&e_h1)
                                );
                                let dur = start.elapsed().as_millis() as u64;
                                ctx.log_bus.push(
                                    FilterLogEvent::new(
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
                                    )
                                    .with_headers(final_req_hdrs_snap, vec![]),
                                );
                                return Response::builder()
                                    .status(StatusCode::BAD_GATEWAY)
                                    .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                                    .body(full_body(msg))
                                    .unwrap();
                            }
                        }
                    } else {
                        let msg = format!("AdGod upstream error: {direct_err}");
                        let dur = start.elapsed().as_millis() as u64;
                        ctx.log_bus.push(
                            FilterLogEvent::new(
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
                            )
                            .with_headers(final_req_hdrs_snap, vec![]),
                        );
                        return Response::builder()
                            .status(StatusCode::BAD_GATEWAY)
                            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                            .body(full_body(msg))
                            .unwrap();
                    }
                }
            }
        }
    };

    let status = up_resp.status();
    let mut resp_headers = HeaderMap::new();
    for (k, v) in up_resp.headers().iter() {
        resp_headers.append(k, v.clone());
    }
    strip_hop_by_hop(&mut resp_headers);

    // 5. Response stealth mode (3rd-party cookies)
    if active && !allowlisted {
        let mut resp_stealth =
            apply_response_stealth(&mut resp_headers, &req_host, &source_host, &cfg_snapshot.stealth);
        stealth_actions.append(&mut resp_stealth);
    }

    let content_len_hint = resp_headers
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<usize>().ok());

    let needs_html = active
        && !allowlisted
        && status == StatusCode::OK
        && is_html_response(&resp_headers)
        && !is_sse_response(&resp_headers)
        && content_len_hint
            .map(|n| n <= MAX_HTML_BUFFER_BYTES)
            .unwrap_or(true);

    // 6A. True streaming path for non-HTML / SSE / large downloads (zero body buffering!)
    if !needs_html {
        let final_status = if !stealth_actions.is_empty() {
            LogStatus::Modified
        } else {
            LogStatus::Allowed
        };
        let dur = start.elapsed().as_millis() as u64;
        ctx.record_app_seen(&proc_info, false);
        ctx.log_bus.push(
            FilterLogEvent::new(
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
            )
            .with_headers(final_req_hdrs_snap, snapshot_headers(&resp_headers)),
        );
        ctx.stats_db.record(
            StatKind::Allowed,
            &company,
            &category,
            &proc_info.exe_name,
            &proc_info.exe_path,
            &req_host,
            0,
        );

        let (tx, rx) = mpsc::channel::<Result<Frame<Bytes>, io::Error>>(16);
        let mut streaming_resp = up_resp;
        tokio::spawn(async move {
            loop {
                match streaming_resp.chunk().await {
                    Ok(Some(chunk)) => {
                        if tx.send(Ok(Frame::data(chunk))).await.is_err() {
                            break;
                        }
                    }
                    Ok(None) => break,
                    Err(e) => {
                        let _ = tx.send(Err(io::Error::new(io::ErrorKind::Other, e))).await;
                        break;
                    }
                }
            }
        });

        let mut out_resp = Response::new(ChannelBody::from_receiver(rx));
        *out_resp.status_mut() = status;
        *out_resp.headers_mut() = resp_headers;
        return out_resp;
    }

    // 6B. HTML path: read incrementally up to MAX_HTML_BUFFER_BYTES; spill to streaming if exceeded
    let mut up_resp = up_resp;
    let mut buf = Vec::with_capacity(content_len_hint.unwrap_or(16_384).min(256 * 1024));
    loop {
        match up_resp.chunk().await {
            Ok(Some(chunk)) => {
                if buf.len() + chunk.len() > MAX_HTML_BUFFER_BYTES {
                    let prefix = Bytes::from(buf);
                    let (tx, rx) = mpsc::channel::<Result<Frame<Bytes>, io::Error>>(16);
                    let mut rest_resp = up_resp;
                    tokio::spawn(async move {
                        if !prefix.is_empty() && tx.send(Ok(Frame::data(prefix))).await.is_err() {
                            return;
                        }
                        if tx.send(Ok(Frame::data(chunk))).await.is_err() {
                            return;
                        }
                        loop {
                            match rest_resp.chunk().await {
                                Ok(Some(c)) => {
                                    if tx.send(Ok(Frame::data(c))).await.is_err() {
                                        break;
                                    }
                                }
                                Ok(None) => break,
                                Err(e) => {
                                    let _ =
                                        tx.send(Err(io::Error::new(io::ErrorKind::Other, e))).await;
                                    break;
                                }
                            }
                        }
                    });
                    let dur = start.elapsed().as_millis() as u64;
                    ctx.record_app_seen(&proc_info, false);
                    ctx.log_bus.push(
                        FilterLogEvent::new(
                            &proto_label,
                            method.as_str(),
                            &full_url,
                            &req_host,
                            request_type,
                            if !stealth_actions.is_empty() {
                                LogStatus::Modified
                            } else {
                                LogStatus::Allowed
                            },
                            Some(status.as_u16()),
                            &proc_info.exe_name,
                            &company,
                            &category,
                            None,
                            None,
                            stealth_actions,
                            0,
                            dur,
                        )
                        .with_headers(final_req_hdrs_snap, snapshot_headers(&resp_headers)),
                    );
                    ctx.stats_db.record(
                        StatKind::Allowed,
                        &company,
                        &category,
                        &proc_info.exe_name,
                        &proc_info.exe_path,
                        &req_host,
                        0,
                    );
                    let mut out_resp = Response::new(ChannelBody::from_receiver(rx));
                    *out_resp.status_mut() = status;
                    *out_resp.headers_mut() = resp_headers;
                    return out_resp;
                }
                buf.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(e) => {
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .body(full_body(format!("Upstream read err: {e}")))
                    .unwrap();
            }
        }
    }

    // 7. HTML Filtering ($$) + Cosmetic CSS + Scriptlets + DOM Shield + WebRTC + Userscripts
    let cosmetics = if cfg_snapshot.ad_blocker.enabled {
        ctx.adblock.get_page_cosmetics(&full_url, &req_host)
    } else {
        Default::default()
    };

    let mut head_scripts: Vec<(String, String)> = Vec::new();
    if cfg_snapshot.ad_blocker.enabled && !cosmetics.injected_scriptlets.trim().is_empty() {
        head_scripts.push(("AdGod Scriptlets".into(), cosmetics.injected_scriptlets.clone()));
    }

    let mut scripts: Vec<(String, String)> = Vec::new();
    if cfg_snapshot.ad_blocker.enabled {
        let domain_selectors = ctx.adblock.get_domain_cosmetic_selectors(&req_host);
        scripts.push((
            "AdGod DOM Shield".into(),
            build_dom_shield_script(&domain_selectors, &cosmetics.procedural_actions),
        ));
    }
    if cfg_snapshot.stealth.enabled && cfg_snapshot.stealth.block_webrtc {
        scripts.push(("AdGod WebRTC Guard".into(), webrtc_blocker_script().into()));
    }
    for s in matching_scripts(&cfg_snapshot.extensions, &full_url) {
        scripts.push((s.name.clone(), s.code.clone()));
    }

    let head_script_refs: Vec<(&str, &str)> = head_scripts
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();
    let script_refs: Vec<(&str, &str)> = scripts
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();

    let (final_body, did_inject, html_removed) = inject_into_html(
        &mut resp_headers,
        buf,
        &cosmetics.hide_selectors,
        &cosmetics.extra_css,
        &head_script_refs,
        &script_refs,
        &cosmetics.html_rules,
    );
    if html_removed > 0 {
        stealth_actions.push(format!("Removed {html_removed} HTML element(s) ($$)"));
    }
    if !head_script_refs.is_empty() {
        stealth_actions.push("Injected scriptlet(s)".into());
    }
    if did_inject {
        stealth_actions.push(format!(
            "Injected {} CSS selector(s), {} script(s)",
            cosmetics.hide_selectors.len(),
            script_refs.len()
        ));
    }

    resp_headers.insert(
        CONTENT_LENGTH,
        HeaderValue::from_str(&final_body.len().to_string())
            .unwrap_or_else(|_| HeaderValue::from_static("0")),
    );

    let final_status = if !stealth_actions.is_empty() {
        LogStatus::Modified
    } else {
        LogStatus::Allowed
    };
    let dur = start.elapsed().as_millis() as u64;
    ctx.record_app_seen(&proc_info, false);
    ctx.log_bus.push(
        FilterLogEvent::new(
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
        )
        .with_headers(final_req_hdrs_snap, snapshot_headers(&resp_headers)),
    );
    ctx.stats_db.record(
        StatKind::Allowed,
        &company,
        &category,
        &proc_info.exe_name,
        &proc_info.exe_path,
        &req_host,
        0,
    );

    let mut out_resp = Response::new(full_body(final_body));
    *out_resp.status_mut() = status;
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
            upstream_direct: ProxyContext::build_direct_client(dns.clone()),
            upstream_direct_h1: ProxyContext::build_direct_client_h1(dns),
            upstream_proxied: Arc::new(ArcSwap::from_pointee(None)),
            pinned_bypass_hosts: Arc::new(dashmap::DashSet::new()),
            tls_fail_counts: Arc::new(dashmap::DashMap::new()),
            auto_bypass_https_apps: Arc::new(dashmap::DashSet::new()),
            discovered_apps: Arc::new(dashmap::DashMap::new()),
        };

        assert_eq!(
            ctx.app_filtering_flags(&ProcessInfo {
                exe_name: "chrome.exe".into(),
                exe_path: String::new(),
            }),
            (true, true)
        );
        assert_eq!(
            ctx.app_filtering_flags(&ProcessInfo {
                exe_name: "WeChat.exe".into(),
                exe_path: String::new(),
            }),
            (true, false)
        );
        assert!(ctx.should_exclude_https("192.168.1.1"));
        assert!(ctx.should_exclude_https("localhost"));
        assert!(ctx.should_exclude_https("render.alipay.com"));
        assert!(ctx.should_exclude_https("gemini.google.com"));
        assert!(ctx.should_exclude_https("chatgpt.com"));
        assert!(ctx.should_exclude_https("api.openai.com"));
        assert!(ctx.should_exclude_https("claude.ai"));
        assert!(!ctx.should_exclude_https("news.example.com"));

        assert!(!ctx.record_app_tls_failure("chrome.exe"));
        assert!(ctx.record_app_tls_failure("chrome.exe"));
        assert_eq!(
            ctx.app_filtering_flags(&ProcessInfo {
                exe_name: "chrome.exe".into(),
                exe_path: String::new(),
            }),
            (true, false)
        );

        ctx.record_pinned_host("pinned.example.com");
        assert!(tmp.join("pinned_bypass.json").exists());
        assert!(ctx.should_exclude_https("pinned.example.com"));

        let mut pcfg = AppSettings::default();
        pcfg.outbound_proxy.auto_chain = true;
        pcfg.outbound_proxy.auto_detected_proxy = Some("http://127.0.0.1:7890".into());
        let built = ProxyContext::build_proxied_client(&pcfg);
        assert!(built.is_some());
        assert_eq!(built.unwrap().0, "http://127.0.0.1:7890");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn detects_http2_errors_and_truncates_headers() {
        assert!(is_http2_protocol_error("http2 error -> stream error detected: unspecific protocol error detected"));
        assert!(is_http2_protocol_error("GOAWAY received"));
        assert!(!is_http2_protocol_error("tcp connect error -> connection refused"));

        let mut h = HeaderMap::new();
        let big = "中".repeat(600);
        h.insert("x-test", HeaderValue::from_static("ok"));
        h.insert(
            "x-long",
            HeaderValue::from_str(&"a".repeat(700)).unwrap(),
        );
        let snap = snapshot_headers(&h);
        assert_eq!(snap.len(), 2);
        assert!(snap.iter().any(|(k, v)| k == "x-test" && v == "ok"));
        assert!(snap
            .iter()
            .any(|(k, v)| k == "x-long" && v.ends_with('…') && v.chars().count() == MAX_LOG_HEADER_VALUE_CHARS + 1));
        let _ = big;
    }

    #[tokio::test]
    #[ignore]
    async fn live_proxy_smoke_test_google_chatgpt_and_gemini() {
        let proxy_uri = std::env::var("ADGOD_SMOKE_PROXY")
            .unwrap_or_else(|_| "http://127.0.0.1:7890".into());
        let mut cfg = AppSettings::default();
        cfg.outbound_proxy.auto_chain = true;
        cfg.outbound_proxy.manual_proxy = proxy_uri.clone();

        let (label, client_h2, client_h1) =
            ProxyContext::build_proxied_client(&cfg).expect("proxied client");
        println!("Testing chained upstream via {label}");

        let r1 = client_h2
            .get("https://www.google.com/generate_204")
            .send()
            .await
            .map_err(|e| format_error_chain(&e))
            .expect("google generate_204");
        println!("google status: {}", r1.status());
        assert_eq!(r1.status(), StatusCode::NO_CONTENT);

        let r2 = client_h2
            .get("https://chatgpt.com/")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .send()
            .await
            .map_err(|e| format_error_chain(&e))
            .expect("chatgpt.com");
        println!("chatgpt status: {}", r2.status());
        assert!(r2.status().as_u16() < 500);

        let r3 = match client_h2
            .get("https://gemini.google.com/app")
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
            )
            .send()
            .await
        {
            Ok(r) => {
                println!("gemini h2 status: {}", r.status());
                r
            }
            Err(e) => {
                let err_s = format_error_chain(&e);
                println!("gemini h2 failed ({err_s}), retrying h1 over same proxy...");
                assert!(is_http2_protocol_error(&err_s), "Unexpected non-H2 error: {err_s}");
                let r_h1 = client_h1
                    .get("https://gemini.google.com/app")
                    .header(
                        "User-Agent",
                        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                    )
                    .send()
                    .await
                    .map_err(|e2| format_error_chain(&e2))
                    .expect("gemini h1 retry");
                println!("gemini h1 status: {}", r_h1.status());
                r_h1
            }
        };
        assert!(
            r3.status().is_success() || r3.status().is_redirection(),
            "Unexpected gemini status: {}",
            r3.status()
        );

        let (_stream, used_proxy) =
            crate::proxy::outbound::connect_tcp_for_host("chatgpt.com", 443, &cfg)
                .await
                .expect("CONNECT tunnel to chatgpt.com:443");
        assert!(used_proxy, "Expected tunnel to use proxy");
        println!("CONNECT tunnel used_proxy={used_proxy} OK");
    }
}
