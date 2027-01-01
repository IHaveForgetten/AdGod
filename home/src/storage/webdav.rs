use crate::auth::is_private_lan_ip;
use crate::config::models::{WebDavConfig, WebDavSyncScope, APP_VERSION};
use crate::config::portable::{apply_portable_v1, export_portable_v1, PortableConfigV1};
use crate::web::AppState;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::{DateTime, Utc};
use regex::Regex;
use reqwest::{header, Client, Method, StatusCode};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::net::IpAddr;
use std::num::NonZeroU32;
use std::sync::OnceLock;
use std::time::Duration;
use url::{Host, Url};

pub const SOURCE_APP: &str = "home";
pub const ENCRYPTED_FORMAT: &str = "adgod-encrypted-backup";
pub const ENCRYPTED_VERSION: u32 = 1;
pub const ENCRYPTED_KDF: &str = "PBKDF2-HMAC-SHA256";
pub const ENCRYPTED_CIPHER: &str = "AES-256-GCM";
pub const ENCRYPTED_AAD: &[u8] = b"adgod-backup-v1";
pub const DEFAULT_PBKDF2_ITERATIONS: u32 = 200_000;
pub const MIN_PBKDF2_ITERATIONS: u32 = 10_000;
pub const MAX_PBKDF2_ITERATIONS: u32 = 2_000_000;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
pub const MAX_BACKUP_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_REMOTE_BACKUPS_LIMIT: usize = 100;
pub const MAX_AUTO_BACKUP_INTERVAL_HOURS: u32 = 24 * 365;
pub const MIN_SYNC_INTERVAL_MINUTES: u32 = 5;
pub const MAX_SYNC_INTERVAL_MINUTES: u32 = 1440;

const PROPFIND_BODY: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<d:propfind xmlns:d="DAV:">
  <d:prop>
    <d:resourcetype/>
    <d:getcontentlength/>
    <d:getlastmodified/>
  </d:prop>
</d:propfind>"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavConfigView {
    pub enabled: bool,
    pub server_url: String,
    pub username: String,
    pub has_password: bool,
    pub remote_dir: String,
    pub allow_insecure_tls: bool,
    pub has_encryption_password: bool,
    pub auto_backup_enabled: bool,
    pub auto_backup_interval_hours: u32,
    pub max_remote_backups: usize,
    pub last_backup_at: Option<String>,
    pub last_backup_status: Option<String>,
    pub last_backup_error: Option<String>,
    pub sync_enabled: bool,
    pub sync_interval_minutes: u32,
    pub sync_device_id: String,
    pub sync_scope: WebDavSyncScope,
    pub last_sync_at: Option<String>,
    pub last_sync_status: Option<String>,
    pub last_sync_error: Option<String>,
    pub last_sync_revision: u64,
    pub last_sync_etag: Option<String>,
}

impl From<&WebDavConfig> for WebDavConfigView {
    fn from(c: &WebDavConfig) -> Self {
        Self {
            enabled: c.enabled,
            server_url: c.server_url.clone(),
            username: c.username.clone(),
            has_password: !c.password.is_empty(),
            remote_dir: c.remote_dir.clone(),
            allow_insecure_tls: c.allow_insecure_tls,
            has_encryption_password: !c.encryption_password.is_empty(),
            auto_backup_enabled: c.auto_backup_enabled,
            auto_backup_interval_hours: c.auto_backup_interval_hours,
            max_remote_backups: c.max_remote_backups,
            last_backup_at: c.last_backup_at.clone(),
            last_backup_status: c.last_backup_status.clone(),
            last_backup_error: c.last_backup_error.clone(),
            sync_enabled: c.sync_enabled,
            sync_interval_minutes: c.sync_interval_minutes,
            sync_device_id: c.sync_device_id.clone(),
            sync_scope: c.sync_scope.clone(),
            last_sync_at: c.last_sync_at.clone(),
            last_sync_status: c.last_sync_status.clone(),
            last_sync_error: c.last_sync_error.clone(),
            last_sync_revision: c.last_sync_revision,
            last_sync_etag: c.last_sync_etag.clone(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebDavConfigUpdate {
    pub enabled: Option<bool>,
    pub server_url: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub clear_password: Option<bool>,
    pub remote_dir: Option<String>,
    pub allow_insecure_tls: Option<bool>,
    pub encryption_password: Option<String>,
    pub clear_encryption_password: Option<bool>,
    pub auto_backup_enabled: Option<bool>,
    pub auto_backup_interval_hours: Option<u32>,
    pub max_remote_backups: Option<usize>,
    pub sync_enabled: Option<bool>,
    pub sync_interval_minutes: Option<u32>,
    pub sync_scope: Option<WebDavSyncScope>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebDavBackupEntry {
    pub file_name: String,
    pub source_app: String,
    pub encrypted: bool,
    pub size_bytes: u64,
    pub last_modified: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedBackupEnvelope {
    pub format: String,
    pub version: u32,
    pub source_app: String,
    pub exported_at: String,
    pub kdf: String,
    pub iterations: u32,
    pub cipher: String,
    pub salt: String,
    pub nonce: String,
    pub aad: String,
    pub ciphertext: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavTestResult {
    pub ok: bool,
    pub dir_exists: bool,
    pub status_code: u16,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavBackupResult {
    pub file_name: String,
    pub encrypted: bool,
    pub size_bytes: usize,
    pub pruned_count: usize,
    pub exported_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavRestoreResult {
    pub file_name: String,
    pub source_app: String,
    pub encrypted: bool,
    pub rules_count: usize,
}

#[derive(Debug, Clone)]
pub enum WebDavError {
    BadRequest(String),
    NeedsPassword(String),
    BadDecrypt(String),
    AuthFailed(String),
    NotFound(String),
    Conflict(String),
    Remote(String),
}

impl WebDavError {
    pub fn message(&self) -> &str {
        match self {
            WebDavError::BadRequest(s)
            | WebDavError::NeedsPassword(s)
            | WebDavError::BadDecrypt(s)
            | WebDavError::AuthFailed(s)
            | WebDavError::NotFound(s)
            | WebDavError::Conflict(s)
            | WebDavError::Remote(s) => s,
        }
    }

    pub fn status_code(&self) -> StatusCode {
        match self {
            WebDavError::BadRequest(_)
            | WebDavError::NeedsPassword(_)
            | WebDavError::BadDecrypt(_) => StatusCode::BAD_REQUEST,
            WebDavError::AuthFailed(_) => StatusCode::BAD_GATEWAY,
            WebDavError::NotFound(_) => StatusCode::NOT_FOUND,
            WebDavError::Conflict(_) => StatusCode::CONFLICT,
            WebDavError::Remote(_) => StatusCode::BAD_GATEWAY,
        }
    }

    pub fn needs_password(&self) -> bool {
        matches!(
            self,
            WebDavError::NeedsPassword(_) | WebDavError::BadDecrypt(_)
        )
    }
}

fn backup_filename_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^adgod-backup-(desktop|macos|android|ios|home)-([0-9]{8}-[0-9]{6})(\.adgod\.enc)?\.json$",
        )
        .expect("valid backup filename regex")
    })
}

pub fn validate_server_url(raw: &str) -> Result<Url, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("WebDAV serverUrl is required".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("WebDAV serverUrl must not contain whitespace or control characters".to_string());
    }
    let parsed = Url::parse(trimmed).map_err(|e| format!("Invalid WebDAV serverUrl: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        other => {
            return Err(format!(
                "Unsupported WebDAV scheme '{other}' (only http:// and https:// are allowed)"
            ))
        }
    }
    if parsed.host_str().is_none() {
        return Err("WebDAV serverUrl must include a host".to_string());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("WebDAV serverUrl must not contain query parameters or fragments".to_string());
    }
    Ok(parsed)
}

pub fn normalize_remote_dir(raw: &str) -> Result<String, String> {
    if raw.contains('\\') || raw.contains('\0') || raw.chars().any(|c| c.is_control()) {
        return Err("remoteDir must not contain backslashes or control characters".to_string());
    }
    let decoded_check = percent_decode_utf8(raw)?;
    if decoded_check.contains('\\') || decoded_check.contains('\0') {
        return Err("remoteDir must not contain encoded backslashes or NUL bytes".to_string());
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return Ok("/".to_string());
    }
    let mut segments = Vec::new();
    for seg in trimmed.split('/') {
        let s = seg.trim();
        if s.is_empty() || s == "." {
            continue;
        }
        let seg_dec = percent_decode_utf8(s)?;
        if s == ".." || seg_dec == ".." || seg_dec.contains('/') || seg_dec.contains('\\') {
            return Err("remoteDir must not contain path traversal ('..')".to_string());
        }
        segments.push(s.to_string());
    }
    if segments.is_empty() {
        Ok("/".to_string())
    } else {
        Ok(format!("/{}", segments.join("/")))
    }
}

pub fn validate_backup_filename(raw: &str) -> Result<(String, String, bool), String> {
    if raw.is_empty()
        || raw.contains('/')
        || raw.contains('\\')
        || raw.contains('\0')
        || raw.contains("..")
        || raw.chars().any(|c| c.is_control())
    {
        return Err("Invalid backup file name".to_string());
    }
    let caps = backup_filename_regex()
        .captures(raw)
        .ok_or_else(|| "File name does not match AdGod backup naming pattern".to_string())?;
    let source_app = caps.get(1).unwrap().as_str().to_string();
    let encrypted = caps.get(3).is_some();
    Ok((raw.to_string(), source_app, encrypted))
}

fn extract_timestamp_key(file_name: &str) -> &str {
    backup_filename_regex()
        .captures(file_name)
        .and_then(|c| c.get(2))
        .map(|m| m.as_str())
        .unwrap_or("")
}

pub fn build_backup_filename(source_app: &str, now: DateTime<Utc>, encrypted: bool) -> String {
    let ts = now.format("%Y%m%d-%H%M%S");
    if encrypted {
        format!("adgod-backup-{source_app}-{ts}.adgod.enc.json")
    } else {
        format!("adgod-backup-{source_app}-{ts}.json")
    }
}

pub fn merge_config_update(
    base: &WebDavConfig,
    req: &WebDavConfigUpdate,
    require_server_url: bool,
) -> Result<WebDavConfig, String> {
    let mut next = base.clone();
    if let Some(v) = req.enabled {
        next.enabled = v;
    }
    if let Some(ref v) = req.server_url {
        next.server_url = v.trim().to_string();
    }
    if let Some(ref v) = req.username {
        next.username = v.trim().to_string();
    }
    if req.clear_password == Some(true) {
        next.password.clear();
    } else if let Some(ref p) = req.password {
        if !p.is_empty() {
            next.password = p.clone();
        }
    }
    if let Some(ref v) = req.remote_dir {
        next.remote_dir = normalize_remote_dir(v)?;
    } else {
        next.remote_dir = normalize_remote_dir(&next.remote_dir)?;
    }
    if let Some(v) = req.allow_insecure_tls {
        next.allow_insecure_tls = v;
    }
    if req.clear_encryption_password == Some(true) {
        next.encryption_password.clear();
    } else if let Some(ref p) = req.encryption_password {
        if !p.is_empty() {
            next.encryption_password = p.clone();
        }
    }
    if let Some(v) = req.auto_backup_enabled {
        next.auto_backup_enabled = v;
    }
    if let Some(h) = req.auto_backup_interval_hours {
        if h > MAX_AUTO_BACKUP_INTERVAL_HOURS {
            return Err(format!(
                "autoBackupIntervalHours must be between 1 and {MAX_AUTO_BACKUP_INTERVAL_HOURS}"
            ));
        }
        next.auto_backup_interval_hours = h;
    }
    if next.auto_backup_enabled && next.auto_backup_interval_hours == 0 {
        return Err("autoBackupIntervalHours must be >= 1 when auto backup is enabled".to_string());
    }
    if let Some(m) = req.max_remote_backups {
        if m > MAX_REMOTE_BACKUPS_LIMIT {
            return Err(format!(
                "maxRemoteBackups must be between 0 and {MAX_REMOTE_BACKUPS_LIMIT}"
            ));
        }
        next.max_remote_backups = m;
    }
    if let Some(v) = req.sync_enabled {
        next.sync_enabled = v;
    }
    if let Some(mins) = req.sync_interval_minutes {
        if !(MIN_SYNC_INTERVAL_MINUTES..=MAX_SYNC_INTERVAL_MINUTES).contains(&mins) {
            return Err(format!(
                "syncIntervalMinutes must be between {MIN_SYNC_INTERVAL_MINUTES} and {MAX_SYNC_INTERVAL_MINUTES}"
            ));
        }
        next.sync_interval_minutes = mins;
    }
    if let Some(ref scope) = req.sync_scope {
        next.sync_scope = scope.clone();
    }

    if require_server_url || next.enabled || !next.server_url.is_empty() {
        let validated = validate_server_url(&next.server_url)?;
        next.server_url = validated.as_str().trim_end_matches('/').to_string();
    }
    Ok(next)
}

pub fn is_local_or_lan_url(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(v4)) => is_private_lan_ip(IpAddr::V4(v4)),
        Some(Host::Ipv6(v6)) => is_private_lan_ip(IpAddr::V6(v6)),
        Some(Host::Domain(dom)) => {
            let lower = dom.to_ascii_lowercase();
            if let Ok(ip) = lower.parse::<IpAddr>() {
                return is_private_lan_ip(ip);
            }
            lower == "localhost"
                || lower.ends_with(".localhost")
                || lower.ends_with(".local")
                || lower.ends_with(".lan")
                || lower.ends_with(".home.arpa")
                || !lower.contains('.')
        }
        None => false,
    }
}

pub(crate) fn build_http_client(
    server_url: &Url,
    allow_insecure_tls: bool,
    upstream_proxy: &str,
) -> Result<Client, WebDavError> {
    let mut builder = Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .user_agent(format!("AdGodHome/{APP_VERSION}"));

    if is_local_or_lan_url(server_url) {
        builder = builder.no_proxy();
    } else {
        let proxy = upstream_proxy.trim();
        if !proxy.is_empty() {
            let px = reqwest::Proxy::all(proxy)
                .map_err(|e| WebDavError::BadRequest(format!("Invalid upstream proxy: {e}")))?;
            builder = builder.proxy(px);
        }
    }

    if allow_insecure_tls {
        builder = builder.danger_accept_invalid_certs(true);
    }

    builder
        .build()
        .map_err(|e| WebDavError::Remote(format!("HTTP client initialization failed: {e}")))
}

pub(crate) fn with_auth(req: reqwest::RequestBuilder, cfg: &WebDavConfig) -> reqwest::RequestBuilder {
    if !cfg.username.is_empty() || !cfg.password.is_empty() {
        req.basic_auth(&cfg.username, Some(&cfg.password))
    } else {
        req
    }
}

pub(crate) fn join_dir_url(server_url: &Url, remote_dir: &str) -> Result<Url, String> {
    let mut url = server_url.clone();
    let base_segs: Vec<String> = url
        .path_segments()
        .map(|it| {
            it.filter(|s| !s.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let dir_norm = normalize_remote_dir(remote_dir)?;
    let extra_segs: Vec<&str> = dir_norm.split('/').filter(|s| !s.is_empty()).collect();

    url.set_path("/");
    {
        let mut segs = url
            .path_segments_mut()
            .map_err(|_| "Invalid WebDAV URL path".to_string())?;
        for s in base_segs {
            segs.push(&s);
        }
        for s in extra_segs {
            segs.push(s);
        }
        // Trailing slash for WebDAV collection
        segs.push("");
    }
    Ok(url)
}

pub(crate) fn join_named_file_url(
    server_url: &Url,
    remote_dir: &str,
    exact_name: &str,
) -> Result<Url, String> {
    if exact_name.is_empty()
        || exact_name.contains('/')
        || exact_name.contains('\\')
        || exact_name.contains('\0')
        || exact_name.contains("..")
        || exact_name.chars().any(|c| c.is_control())
    {
        return Err("Invalid WebDAV file name".to_string());
    }
    let mut url = join_dir_url(server_url, remote_dir)?;
    {
        let mut segs = url
            .path_segments_mut()
            .map_err(|_| "Invalid WebDAV URL path".to_string())?;
        segs.pop_if_empty();
        segs.push(exact_name);
    }
    Ok(url)
}

fn join_file_url(server_url: &Url, remote_dir: &str, file_name: &str) -> Result<Url, String> {
    validate_backup_filename(file_name)?;
    let mut url = join_dir_url(server_url, remote_dir)?;
    {
        let mut segs = url
            .path_segments_mut()
            .map_err(|_| "Invalid WebDAV URL path".to_string())?;
        segs.pop_if_empty();
        segs.push(file_name);
    }
    Ok(url)
}

fn cumulative_dir_urls(server_url: &Url, remote_dir: &str) -> Result<Vec<Url>, String> {
    let dir_norm = normalize_remote_dir(remote_dir)?;
    let parts: Vec<&str> = dir_norm.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::with_capacity(parts.len());
    let mut acc = String::new();
    for p in parts {
        acc.push('/');
        acc.push_str(p);
        out.push(join_dir_url(server_url, &acc)?);
    }
    Ok(out)
}

fn propfind_method() -> Method {
    Method::from_bytes(b"PROPFIND").expect("valid PROPFIND method")
}

fn mkcol_method() -> Method {
    Method::from_bytes(b"MKCOL").expect("valid MKCOL method")
}

pub(crate) fn map_http_status_err(status: StatusCode, op: &str) -> WebDavError {
    match status {
        StatusCode::UNAUTHORIZED => WebDavError::AuthFailed(format!(
            "WebDAV {op} failed: HTTP 401 Unauthorized (check username/password)"
        )),
        StatusCode::FORBIDDEN => WebDavError::AuthFailed(format!(
            "WebDAV {op} failed: HTTP 403 Forbidden (check directory permissions)"
        )),
        StatusCode::NOT_FOUND => WebDavError::NotFound(format!("WebDAV {op} failed: HTTP 404 Not Found")),
        _ => WebDavError::Remote(format!("WebDAV {op} failed: HTTP {}", status.as_u16())),
    }
}

pub(crate) fn sanitize_reqwest_err(op: &str, err: reqwest::Error) -> WebDavError {
    let detail = err.without_url().to_string();
    WebDavError::Remote(format!("WebDAV {op} request failed: {detail}"))
}

// ── Encryption Envelope (PROTOCOL.md §10.3) ─────────────────────────────────

pub fn encrypt_backup_payload(
    plaintext: &[u8],
    password: &str,
    source_app: &str,
    exported_at: &str,
) -> Result<EncryptedBackupEnvelope, String> {
    if password.is_empty() {
        return Err("Encryption password must not be empty".to_string());
    }
    let rng = SystemRandom::new();
    let mut salt = [0u8; SALT_LEN];
    rng.fill(&mut salt)
        .map_err(|_| "Failed to generate random salt".to_string())?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rng.fill(&mut nonce_bytes)
        .map_err(|_| "Failed to generate random nonce".to_string())?;

    let mut key_bytes = [0u8; 32];
    let iterations = NonZeroU32::new(DEFAULT_PBKDF2_ITERATIONS).unwrap();
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iterations,
        &salt,
        password.as_bytes(),
        &mut key_bytes,
    );

    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| "Failed to create AES-256-GCM key".to_string())?;
    key_bytes.fill(0);
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let mut in_out = plaintext.to_vec();
    key.seal_in_place_append_tag(nonce, Aad::from(ENCRYPTED_AAD), &mut in_out)
        .map_err(|_| "AES-256-GCM encryption failed".to_string())?;

    Ok(EncryptedBackupEnvelope {
        format: ENCRYPTED_FORMAT.to_string(),
        version: ENCRYPTED_VERSION,
        source_app: source_app.to_string(),
        exported_at: exported_at.to_string(),
        kdf: ENCRYPTED_KDF.to_string(),
        iterations: DEFAULT_PBKDF2_ITERATIONS,
        cipher: ENCRYPTED_CIPHER.to_string(),
        salt: B64.encode(salt),
        nonce: B64.encode(nonce_bytes),
        aad: std::str::from_utf8(ENCRYPTED_AAD).unwrap().to_string(),
        ciphertext: B64.encode(&in_out),
    })
}

pub fn decrypt_backup_envelope(
    envelope: &EncryptedBackupEnvelope,
    password: &str,
) -> Result<Vec<u8>, WebDavError> {
    if password.is_empty() {
        return Err(WebDavError::NeedsPassword(
            "Encryption password is required to decrypt this backup".to_string(),
        ));
    }
    if envelope.format != ENCRYPTED_FORMAT {
        return Err(WebDavError::BadRequest(format!(
            "Unsupported encrypted backup format: {}",
            envelope.format
        )));
    }
    if envelope.version != ENCRYPTED_VERSION {
        return Err(WebDavError::BadRequest(format!(
            "Unsupported encrypted backup version: {}",
            envelope.version
        )));
    }
    if envelope.kdf != ENCRYPTED_KDF {
        return Err(WebDavError::BadRequest(format!(
            "Unsupported KDF: {}",
            envelope.kdf
        )));
    }
    if envelope.cipher != ENCRYPTED_CIPHER {
        return Err(WebDavError::BadRequest(format!(
            "Unsupported cipher: {}",
            envelope.cipher
        )));
    }
    if !(MIN_PBKDF2_ITERATIONS..=MAX_PBKDF2_ITERATIONS).contains(&envelope.iterations) {
        return Err(WebDavError::BadRequest(format!(
            "PBKDF2 iterations out of allowed range ({MIN_PBKDF2_ITERATIONS}..={MAX_PBKDF2_ITERATIONS})"
        )));
    }
    if envelope.aad.as_bytes() != ENCRYPTED_AAD {
        return Err(WebDavError::BadRequest("Unexpected encryption AAD".to_string()));
    }

    let salt = B64
        .decode(envelope.salt.trim())
        .map_err(|_| WebDavError::BadDecrypt("Invalid base64 salt".to_string()))?;
    if salt.len() != SALT_LEN {
        return Err(WebDavError::BadDecrypt("Invalid salt length".to_string()));
    }
    let nonce_vec = B64
        .decode(envelope.nonce.trim())
        .map_err(|_| WebDavError::BadDecrypt("Invalid base64 nonce".to_string()))?;
    if nonce_vec.len() != NONCE_LEN {
        return Err(WebDavError::BadDecrypt("Invalid nonce length".to_string()));
    }
    let mut nonce_bytes = [0u8; NONCE_LEN];
    nonce_bytes.copy_from_slice(&nonce_vec);

    let mut ciphertext = B64
        .decode(envelope.ciphertext.trim())
        .map_err(|_| WebDavError::BadDecrypt("Invalid base64 ciphertext".to_string()))?;
    if ciphertext.len() < AES_256_GCM.tag_len() {
        return Err(WebDavError::BadDecrypt("Ciphertext is truncated".to_string()));
    }

    let mut key_bytes = [0u8; 32];
    let iterations = NonZeroU32::new(envelope.iterations).unwrap();
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iterations,
        &salt,
        password.as_bytes(),
        &mut key_bytes,
    );

    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| WebDavError::BadDecrypt("Failed to create AES-256-GCM key".to_string()))?;
    key_bytes.fill(0);
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let plaintext = key
        .open_in_place(nonce, Aad::from(ENCRYPTED_AAD), &mut ciphertext)
        .map_err(|_| {
            WebDavError::BadDecrypt(
                "Decryption failed: incorrect password or corrupted backup".to_string(),
            )
        })?;
    Ok(plaintext.to_vec())
}

pub fn is_encrypted_payload(bytes: &[u8]) -> bool {
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return false;
    };
    val.get("format").and_then(|v| v.as_str()) == Some(ENCRYPTED_FORMAT)
}

// ── WebDAV XML Parsing (Namespace- & Case-Insensitive) ──────────────────────

pub fn parse_propfind_entries(
    xml: &str,
    dir_path_hint: &str,
) -> Result<Vec<WebDavBackupEntry>, String> {
    let dir_norm = normalize_path_for_compare(dir_path_hint);
    let mut entries = Vec::new();
    let mut seen = HashSet::new();

    for resp in parse_xml_responses(xml) {
        if resp.is_collection {
            continue;
        }
        let href = resp.href.trim();
        if href.is_empty() || href.ends_with('/') {
            continue;
        }
        let path_part = if href.starts_with("http://") || href.starts_with("https://") {
            match Url::parse(href) {
                Ok(u) => u.path().to_string(),
                Err(_) => continue,
            }
        } else {
            href.split(['?', '#']).next().unwrap_or(href).to_string()
        };

        let cmp_path = normalize_path_for_compare(&path_part);
        if cmp_path == dir_norm {
            continue;
        }

        let raw_seg = match path_part.rsplit('/').next() {
            Some(s) if !s.is_empty() => s,
            _ => continue,
        };
        let Ok(decoded) = percent_decode_utf8(raw_seg) else {
            continue;
        };
        let Ok((file_name, source_app, encrypted)) = validate_backup_filename(&decoded) else {
            continue;
        };
        if !seen.insert(file_name.clone()) {
            continue;
        }

        entries.push(WebDavBackupEntry {
            file_name,
            source_app,
            encrypted,
            size_bytes: resp.content_length.unwrap_or(0),
            last_modified: resp.last_modified.filter(|s| !s.is_empty()),
        });
    }

    entries.sort_by(|a, b| {
        extract_timestamp_key(&b.file_name)
            .cmp(extract_timestamp_key(&a.file_name))
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    Ok(entries)
}

fn normalize_path_for_compare(p: &str) -> String {
    let trimmed = p.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_string()
    } else if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    }
}

fn percent_decode_utf8(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err("Truncated percent-encoding".to_string());
            }
            let hi = hex_val(bytes[i + 1]).ok_or_else(|| "Invalid percent-encoding".to_string())?;
            let lo = hex_val(bytes[i + 2]).ok_or_else(|| "Invalid percent-encoding".to_string())?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "Invalid UTF-8 after percent-decoding".to_string())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[derive(Default)]
struct RawDavResponse {
    href: String,
    is_collection: bool,
    content_length: Option<u64>,
    last_modified: Option<String>,
}

#[derive(Default)]
struct PropStatAcc {
    status: String,
    is_collection: bool,
    content_length: Option<u64>,
    last_modified: Option<String>,
}

fn local_name_lower(raw_tag: &str) -> String {
    let trimmed = raw_tag.trim();
    let local = trimmed
        .rsplit_once(':')
        .map(|(_, l)| l)
        .unwrap_or(trimmed);
    local.to_ascii_lowercase()
}

fn is_propstat_ok(status: &str) -> bool {
    let s = status.trim().to_ascii_uppercase();
    if s.is_empty() {
        return true;
    }
    s.contains(" 200") || s.contains(" 201") || s.contains(" 204") || s == "200"
}

fn unescape_xml(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            let decoded = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn find_tag_end(xml: &str, start: usize) -> Option<usize> {
    let bytes = xml.as_bytes();
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn parse_xml_responses(xml: &str) -> Vec<RawDavResponse> {
    let mut out = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<RawDavResponse> = None;
    let mut propstat: Option<PropStatAcc> = None;

    let mut pos = 0;
    let len = xml.len();
    while pos < len {
        let Some(rel_lt) = xml[pos..].find('<') else {
            break;
        };
        let lt = pos + rel_lt;
        if lt > pos {
            let text = &xml[pos..lt];
            handle_xml_text(&stack, text, &mut current, &mut propstat);
        }

        if xml[lt..].starts_with("<!--") {
            if let Some(end) = xml[lt + 4..].find("-->") {
                pos = lt + 4 + end + 3;
                continue;
            }
            break;
        }
        if xml[lt..].starts_with("<![CDATA[") {
            if let Some(end) = xml[lt + 9..].find("]]>") {
                let cdata = &xml[lt + 9..lt + 9 + end];
                handle_xml_text_raw(&stack, cdata, &mut current, &mut propstat);
                pos = lt + 9 + end + 3;
                continue;
            }
            break;
        }
        if xml[lt..].starts_with("<?") {
            if let Some(end) = xml[lt + 2..].find("?>") {
                pos = lt + 2 + end + 2;
                continue;
            }
            break;
        }
        if xml[lt..].starts_with("<!") {
            let Some(gt) = find_tag_end(xml, lt + 2) else {
                break;
            };
            pos = gt + 1;
            continue;
        }

        let Some(gt) = find_tag_end(xml, lt + 1) else {
            break;
        };
        let inner = xml[lt + 1..gt].trim();
        pos = gt + 1;

        if inner.is_empty() {
            continue;
        }

        if let Some(rest) = inner.strip_prefix('/') {
            let name = rest.split_whitespace().next().unwrap_or("");
            let local = local_name_lower(name);
            if local == "propstat" {
                if let (Some(ref mut resp), Some(ps)) = (&mut current, propstat.take()) {
                    if is_propstat_ok(&ps.status) {
                        if ps.is_collection {
                            resp.is_collection = true;
                        }
                        if ps.content_length.is_some() {
                            resp.content_length = ps.content_length;
                        }
                        if ps.last_modified.is_some() {
                            resp.last_modified = ps.last_modified;
                        }
                    }
                }
            } else if local == "response" {
                if let Some(resp) = current.take() {
                    out.push(resp);
                }
                propstat = None;
            }
            if let Some(idx) = stack.iter().rposition(|s| s == &local) {
                stack.truncate(idx);
            }
            continue;
        }

        let self_closing = inner.ends_with('/');
        let tag_body = inner.trim_end_matches('/').trim();
        let raw_name = tag_body
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        let local = local_name_lower(raw_name);

        if local == "response" && !self_closing {
            current = Some(RawDavResponse::default());
            propstat = None;
        } else if local == "propstat" && current.is_some() && !self_closing {
            propstat = Some(PropStatAcc::default());
        } else if local == "collection" {
            if stack.iter().any(|s| s == "resourcetype") {
                if let Some(ref mut ps) = propstat {
                    ps.is_collection = true;
                } else if let Some(ref mut resp) = current {
                    resp.is_collection = true;
                }
            }
        }

        if !self_closing {
            stack.push(local);
        }
    }

    if let Some(resp) = current {
        out.push(resp);
    }
    out
}

fn handle_xml_text(
    stack: &[String],
    raw_text: &str,
    current: &mut Option<RawDavResponse>,
    propstat: &mut Option<PropStatAcc>,
) {
    let unescaped = unescape_xml(raw_text);
    handle_xml_text_raw(stack, &unescaped, current, propstat);
}

fn handle_xml_text_raw(
    stack: &[String],
    text: &str,
    current: &mut Option<RawDavResponse>,
    propstat: &mut Option<PropStatAcc>,
) {
    let Some(top) = stack.last() else {
        return;
    };
    let in_prop = stack.iter().any(|s| s == "prop");
    let in_propstat = stack.iter().any(|s| s == "propstat");

    if let Some(ref mut resp) = current {
        if top == "href" && !in_prop {
            resp.href.push_str(text);
        }
    }
    if let Some(ref mut ps) = propstat {
        if top == "status" && in_propstat && !in_prop {
            ps.status.push_str(text);
        } else if top == "getcontentlength" && in_prop {
            let trimmed = text.trim();
            if let Ok(n) = trimmed.parse::<u64>() {
                ps.content_length = Some(n);
            }
        } else if top == "getlastmodified" && in_prop {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                match ps.last_modified {
                    Some(ref mut s) => s.push_str(trimmed),
                    None => ps.last_modified = Some(trimmed.to_string()),
                }
            }
        }
    }
}

// ── WebDAV Network Operations ───────────────────────────────────────────────

pub(crate) async fn ensure_remote_dir(
    client: &Client,
    cfg: &WebDavConfig,
    server_url: &Url,
) -> Result<(), WebDavError> {
    let dirs = cumulative_dir_urls(server_url, &cfg.remote_dir).map_err(WebDavError::BadRequest)?;
    for dir_url in dirs {
        let resp = with_auth(client.request(mkcol_method(), dir_url), cfg)
            .send()
            .await
            .map_err(|e| sanitize_reqwest_err("MKCOL", e))?;
        let st = resp.status();
        match st.as_u16() {
            200 | 201 | 204 | 301 | 302 | 405 | 409 => {}
            _ => return Err(map_http_status_err(st, "MKCOL")),
        }
    }
    Ok(())
}

pub async fn test_connection(
    cfg: &WebDavConfig,
    upstream_proxy: &str,
) -> Result<WebDavTestResult, WebDavError> {
    let server_url = validate_server_url(&cfg.server_url).map_err(WebDavError::BadRequest)?;
    let client = build_http_client(&server_url, cfg.allow_insecure_tls, upstream_proxy)?;
    let dir_url = join_dir_url(&server_url, &cfg.remote_dir).map_err(WebDavError::BadRequest)?;

    let resp = with_auth(client.request(propfind_method(), dir_url), cfg)
        .header("Depth", "1")
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .body(PROPFIND_BODY)
        .send()
        .await
        .map_err(|e| sanitize_reqwest_err("PROPFIND", e))?;

    let st = resp.status();
    if st == StatusCode::MULTI_STATUS || st.is_success() {
        return Ok(WebDavTestResult {
            ok: true,
            dir_exists: true,
            status_code: st.as_u16(),
            message: "WebDAV connection verified".to_string(),
        });
    }
    if st == StatusCode::NOT_FOUND {
        // Probe root server_url to confirm credentials/reachability before reporting missing remoteDir
        let root_url = {
            let mut u = server_url.clone();
            if !u.path().ends_with('/') {
                let p = format!("{}/", u.path());
                u.set_path(&p);
            }
            u
        };
        let root_resp = with_auth(client.request(propfind_method(), root_url), cfg)
            .header("Depth", "0")
            .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
            .body(PROPFIND_BODY)
            .send()
            .await
            .map_err(|e| sanitize_reqwest_err("PROPFIND root", e))?;
        let rst = root_resp.status();
        if rst == StatusCode::MULTI_STATUS || rst.is_success() {
            return Ok(WebDavTestResult {
                ok: true,
                dir_exists: false,
                status_code: rst.as_u16(),
                message: "Connected; remote directory will be created automatically on backup"
                    .to_string(),
            });
        }
        return Err(map_http_status_err(rst, "PROPFIND"));
    }
    Err(map_http_status_err(st, "PROPFIND"))
}

pub async fn list_backups(
    cfg: &WebDavConfig,
    upstream_proxy: &str,
) -> Result<Vec<WebDavBackupEntry>, WebDavError> {
    let server_url = validate_server_url(&cfg.server_url).map_err(WebDavError::BadRequest)?;
    let client = build_http_client(&server_url, cfg.allow_insecure_tls, upstream_proxy)?;
    let dir_url = join_dir_url(&server_url, &cfg.remote_dir).map_err(WebDavError::BadRequest)?;
    let dir_path = dir_url.path().to_string();

    let resp = with_auth(client.request(propfind_method(), dir_url), cfg)
        .header("Depth", "1")
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .body(PROPFIND_BODY)
        .send()
        .await
        .map_err(|e| sanitize_reqwest_err("PROPFIND", e))?;

    let st = resp.status();
    if st == StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    if !(st == StatusCode::MULTI_STATUS || st.is_success()) {
        return Err(map_http_status_err(st, "PROPFIND"));
    }

    let body = resp
        .text()
        .await
        .map_err(|e| sanitize_reqwest_err("PROPFIND body", e))?;
    parse_propfind_entries(&body, &dir_path).map_err(WebDavError::Remote)
}

pub fn select_home_backups_to_prune(
    entries: &[WebDavBackupEntry],
    max_remote_backups: usize,
    protect_file: &str,
) -> Vec<String> {
    if max_remote_backups == 0 {
        return Vec::new();
    }
    let mut home_entries: Vec<&WebDavBackupEntry> = entries
        .iter()
        .filter(|e| e.source_app == SOURCE_APP)
        .collect();
    home_entries.sort_by(|a, b| {
        extract_timestamp_key(&b.file_name)
            .cmp(extract_timestamp_key(&a.file_name))
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    if home_entries.len() <= max_remote_backups {
        return Vec::new();
    }
    home_entries[max_remote_backups..]
        .iter()
        .filter(|e| e.file_name != protect_file)
        .map(|e| e.file_name.clone())
        .collect()
}

pub async fn delete_remote_backup(
    cfg: &WebDavConfig,
    upstream_proxy: &str,
    file_name: &str,
) -> Result<(), WebDavError> {
    let (clean_name, _, _) =
        validate_backup_filename(file_name).map_err(WebDavError::BadRequest)?;
    let server_url = validate_server_url(&cfg.server_url).map_err(WebDavError::BadRequest)?;
    let client = build_http_client(&server_url, cfg.allow_insecure_tls, upstream_proxy)?;
    let file_url = join_file_url(&server_url, &cfg.remote_dir, &clean_name)
        .map_err(WebDavError::BadRequest)?;

    let resp = with_auth(client.delete(file_url), cfg)
        .send()
        .await
        .map_err(|e| sanitize_reqwest_err("DELETE", e))?;
    let st = resp.status();
    if st.is_success() || st == StatusCode::NO_CONTENT || st == StatusCode::ACCEPTED {
        Ok(())
    } else {
        Err(map_http_status_err(st, "DELETE"))
    }
}

pub async fn run_backup_and_persist(state: &AppState) -> Result<WebDavBackupResult, WebDavError> {
    let _guard = state.webdav_lock.try_lock().map_err(|_| {
        WebDavError::Conflict("A WebDAV backup is already in progress".to_string())
    })?;

    let snap = state.config.snapshot();
    let cfg = snap.webdav.clone();
    let upstream_proxy = snap.dns.upstream_proxy.clone();

    let result = execute_upload_and_prune(&snap, &cfg, &upstream_proxy).await;

    match &result {
        Ok(_) => {
            let now = Utc::now().to_rfc3339();
            let _ = state
                .config
                .update(|c| {
                    c.webdav.last_backup_at = Some(now);
                    c.webdav.last_backup_status = Some("ok".to_string());
                    c.webdav.last_backup_error = None;
                })
                .await;
        }
        Err(e) => {
            let msg = e.message().to_string();
            let _ = state
                .config
                .update(|c| {
                    c.webdav.last_backup_status = Some("error".to_string());
                    c.webdav.last_backup_error = Some(msg);
                })
                .await;
        }
    }

    result
}

async fn execute_upload_and_prune(
    home_cfg: &crate::config::models::HomeConfig,
    cfg: &WebDavConfig,
    upstream_proxy: &str,
) -> Result<WebDavBackupResult, WebDavError> {
    let server_url = validate_server_url(&cfg.server_url).map_err(WebDavError::BadRequest)?;
    let client = build_http_client(&server_url, cfg.allow_insecure_tls, upstream_proxy)?;

    ensure_remote_dir(&client, cfg, &server_url).await?;

    let now = Utc::now();
    let portable = export_portable_v1(home_cfg);
    let exported_at = portable.exported_at.clone();
    let plain_json = serde_json::to_vec_pretty(&portable)
        .map_err(|e| WebDavError::Remote(format!("Failed to serialize backup JSON: {e}")))?;

    let encrypted = !cfg.encryption_password.is_empty();
    let payload_bytes = if encrypted {
        let pwd = cfg.encryption_password.clone();
        let exp = exported_at.clone();
        let env = tokio::task::spawn_blocking(move || {
            encrypt_backup_payload(&plain_json, &pwd, SOURCE_APP, &exp)
        })
        .await
        .map_err(|e| WebDavError::Remote(format!("Encryption task failed: {e}")))?
        .map_err(WebDavError::Remote)?;
        serde_json::to_vec_pretty(&env)
            .map_err(|e| WebDavError::Remote(format!("Failed to serialize envelope JSON: {e}")))?
    } else {
        plain_json
    };

    let file_name = build_backup_filename(SOURCE_APP, now, encrypted);
    let file_url = join_file_url(&server_url, &cfg.remote_dir, &file_name)
        .map_err(WebDavError::BadRequest)?;

    let size_bytes = payload_bytes.len();
    let resp = with_auth(client.put(file_url), cfg)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .body(payload_bytes)
        .send()
        .await
        .map_err(|e| sanitize_reqwest_err("PUT", e))?;
    let st = resp.status();
    if !(st.is_success() || st == StatusCode::CREATED || st == StatusCode::NO_CONTENT) {
        return Err(map_http_status_err(st, "PUT"));
    }

    let mut pruned_count = 0usize;
    if cfg.max_remote_backups > 0 {
        match list_backups(cfg, upstream_proxy).await {
            Ok(entries) => {
                let to_prune =
                    select_home_backups_to_prune(&entries, cfg.max_remote_backups, &file_name);
                for old_name in to_prune {
                    match delete_remote_backup(cfg, upstream_proxy, &old_name).await {
                        Ok(()) => pruned_count += 1,
                        Err(e) => {
                            tracing::warn!("Failed to prune old WebDAV backup {old_name}: {}", e.message());
                        }
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Failed to list WebDAV backups for retention pruning: {}", e.message());
            }
        }
    }

    Ok(WebDavBackupResult {
        file_name,
        encrypted,
        size_bytes,
        pruned_count,
        exported_at,
    })
}

pub async fn download_and_restore(
    state: &AppState,
    file_name: &str,
    encryption_password_override: Option<&str>,
) -> Result<WebDavRestoreResult, WebDavError> {
    let (clean_name, file_source_app, file_encrypted) =
        validate_backup_filename(file_name).map_err(WebDavError::BadRequest)?;

    let snap = state.config.snapshot();
    let cfg = snap.webdav.clone();
    let server_url = validate_server_url(&cfg.server_url).map_err(WebDavError::BadRequest)?;
    let client = build_http_client(&server_url, cfg.allow_insecure_tls, &snap.dns.upstream_proxy)?;
    let file_url = join_file_url(&server_url, &cfg.remote_dir, &clean_name)
        .map_err(WebDavError::BadRequest)?;

    let resp = with_auth(client.get(file_url), &cfg)
        .send()
        .await
        .map_err(|e| sanitize_reqwest_err("GET", e))?;
    let st = resp.status();
    if !st.is_success() {
        return Err(map_http_status_err(st, "GET"));
    }
    if let Some(len) = resp.content_length() {
        if len as usize > MAX_BACKUP_BYTES {
            return Err(WebDavError::BadRequest(
                "Remote backup file exceeds 16 MB safety limit".to_string(),
            ));
        }
    }
    let raw_bytes = resp
        .bytes()
        .await
        .map_err(|e| sanitize_reqwest_err("GET body", e))?;
    if raw_bytes.len() > MAX_BACKUP_BYTES {
        return Err(WebDavError::BadRequest(
            "Remote backup file exceeds 16 MB safety limit".to_string(),
        ));
    }

    let actually_encrypted = file_encrypted || is_encrypted_payload(&raw_bytes);
    let plaintext = if actually_encrypted {
        let envelope: EncryptedBackupEnvelope = serde_json::from_slice(&raw_bytes)
            .map_err(|e| WebDavError::BadRequest(format!("Invalid encrypted backup envelope: {e}")))?;
        let pwd = encryption_password_override
            .filter(|s| !s.is_empty())
            .unwrap_or(&cfg.encryption_password)
            .to_string();
        if pwd.is_empty() {
            return Err(WebDavError::NeedsPassword(
                "This backup is encrypted; enter the decryption password".to_string(),
            ));
        }
        tokio::task::spawn_blocking(move || decrypt_backup_envelope(&envelope, &pwd))
            .await
            .map_err(|e| WebDavError::Remote(format!("Decryption task failed: {e}")))??
    } else {
        raw_bytes.to_vec()
    };

    let incoming: PortableConfigV1 = serde_json::from_slice(&plaintext)
        .map_err(|e| WebDavError::BadRequest(format!("Invalid PortableConfigV1 JSON: {e}")))?;
    if incoming.schema_version != 1 {
        return Err(WebDavError::BadRequest(format!(
            "Unsupported schemaVersion: {} (expected 1)",
            incoming.schema_version
        )));
    }

    // Apply backup while strictly preserving webdav, auth, tls, http, and initialized
    let preserved_webdav = snap.webdav.clone();
    let preserved_auth = snap.auth.clone();
    let preserved_tls = snap.tls.clone();
    let preserved_http = snap.http.clone();
    let preserved_init = snap.initialized;

    let mut apply_err = None;
    let saved = state
        .config
        .update(|c| {
            if let Err(e) = apply_portable_v1(c, &incoming) {
                apply_err = Some(e);
                return;
            }
            c.webdav = preserved_webdav;
            c.auth = preserved_auth;
            c.tls = preserved_tls;
            c.http = preserved_http;
            c.initialized = preserved_init;
        })
        .await
        .map_err(WebDavError::Remote)?;

    if let Some(err) = apply_err {
        return Err(WebDavError::BadRequest(err));
    }

    let (rules_count, _) = state
        .filter_store
        .compile_into(&saved.filtering, &state.pipeline.filter);
    state.pipeline.reload_from_config();

    Ok(WebDavRestoreResult {
        file_name: clean_name,
        source_app: if incoming.source_app.is_empty() {
            file_source_app
        } else {
            incoming.source_app
        },
        encrypted: actually_encrypted,
        rules_count,
    })
}

pub fn should_run_auto_backup(cfg: &WebDavConfig, initialized: bool, now: DateTime<Utc>) -> bool {
    if !initialized
        || !cfg.enabled
        || !cfg.auto_backup_enabled
        || cfg.auto_backup_interval_hours == 0
        || cfg.server_url.trim().is_empty()
    {
        return false;
    }
    let Some(ref last) = cfg.last_backup_at else {
        return true;
    };
    let Ok(parsed) = DateTime::parse_from_rfc3339(last) else {
        return true;
    };
    let elapsed = now.signed_duration_since(parsed.with_timezone(&Utc));
    elapsed.num_seconds() >= (cfg.auto_backup_interval_hours as i64) * 3600
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encryption_envelope_roundtrip_wrong_password_and_tamper() {
        let sample = br#"{"schemaVersion":1,"sourceApp":"home","allowlist":["example.com"]}"#;
        let env = encrypt_backup_payload(
            sample,
            "s3cr3t-中文-密碼!",
            "home",
            "2026-12-27T15:00:00Z",
        )
        .unwrap();

        assert_eq!(env.format, "adgod-encrypted-backup");
        assert_eq!(env.version, 1);
        assert_eq!(env.kdf, "PBKDF2-HMAC-SHA256");
        assert_eq!(env.iterations, 200_000);
        assert_eq!(env.cipher, "AES-256-GCM");
        assert_eq!(env.aad, "adgod-backup-v1");
        assert_eq!(B64.decode(&env.salt).unwrap().len(), 16);
        assert_eq!(B64.decode(&env.nonce).unwrap().len(), 12);
        let ct = B64.decode(&env.ciphertext).unwrap();
        assert_eq!(ct.len(), sample.len() + 16);

        // Round-trip
        let dec = decrypt_backup_envelope(&env, "s3cr3t-中文-密碼!").unwrap();
        assert_eq!(dec, sample);

        // Missing password
        assert!(matches!(
            decrypt_backup_envelope(&env, ""),
            Err(WebDavError::NeedsPassword(_))
        ));

        // Wrong password
        assert!(matches!(
            decrypt_backup_envelope(&env, "wrong-password"),
            Err(WebDavError::BadDecrypt(_))
        ));

        // Tampered ciphertext
        let mut bad_ct = ct.clone();
        bad_ct[0] ^= 0x01;
        let mut tampered = env.clone();
        tampered.ciphertext = B64.encode(&bad_ct);
        assert!(matches!(
            decrypt_backup_envelope(&tampered, "s3cr3t-中文-密碼!"),
            Err(WebDavError::BadDecrypt(_))
        ));

        // Out-of-range iterations rejected
        let mut low_iter = env.clone();
        low_iter.iterations = 500;
        assert!(matches!(
            decrypt_backup_envelope(&low_iter, "s3cr3t-中文-密碼!"),
            Err(WebDavError::BadRequest(_))
        ));
    }

    #[test]
    fn propfind_xml_multi_namespace_case_insensitive_and_traversal_safe() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
        <D:multistatus xmlns:D="DAV:" xmlns:lp1="http://apache.org/dav/props/">
          <!-- directory self entry -->
          <D:response>
            <D:href>/dav/AdGod/</D:href>
            <D:propstat>
              <D:prop>
                <D:resourcetype><D:collection/></D:resourcetype>
              </D:prop>
              <D:status>HTTP/1.1 200 OK</D:status>
            </D:propstat>
          </D:response>
          <!-- lowercase prefix, 404 propstat ignored -->
          <d:response>
            <d:href>/dav/AdGod/adgod-backup-desktop-20261227-140000.adgod.enc.json</d:href>
            <d:propstat>
              <d:prop>
                <lp1:getcontentlength>4096</lp1:getcontentlength>
                <d:getlastmodified>Sun, 27 Dec 2026 14:00:00 GMT</d:getlastmodified>
              </d:prop>
              <d:status>HTTP/1.1 200 OK</d:status>
            </d:propstat>
            <d:propstat>
              <d:prop><d:getcontentlength>999999</d:getcontentlength></d:prop>
              <d:status>HTTP/1.1 404 Not Found</d:status>
            </d:propstat>
          </d:response>
          <!-- no namespace prefix + uppercase tags + full URL href -->
          <RESPONSE>
            <Href>https://nas.local/dav/AdGod/adgod-backup-home-20261227-153000.json</Href>
            <PropStat>
              <Prop>
                <GetContentLength>1234</GetContentLength>
                <GetLastModified>Sun, 27 Dec 2026 15:30:00 GMT</GetLastModified>
              </Prop>
              <Status>HTTP/1.1 200 OK</Status>
            </PropStat>
          </RESPONSE>
          <!-- android backup -->
          <d:response>
            <d:href>/dav/AdGod/adgod-backup-android-20261227-160000.json</d:href>
            <d:propstat>
              <d:prop><d:getcontentlength>777</d:getcontentlength></d:prop>
              <d:status>HTTP/1.1 200 OK</d:status>
            </d:propstat>
          </d:response>
          <!-- traversal attempts & unrelated files must be ignored -->
          <d:response>
            <d:href>/dav/AdGod/..%2fadgod-backup-home-20261227-170000.json</d:href>
            <d:propstat><d:prop><d:getcontentlength>10</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
          </d:response>
          <d:response>
            <d:href>/dav/AdGod/..%5cadgod-backup-home-20261227-170001.json</d:href>
            <d:propstat><d:prop><d:getcontentlength>10</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
          </d:response>
          <d:response>
            <d:href>/dav/AdGod/notes.txt</d:href>
            <d:propstat><d:prop><d:getcontentlength>50</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
          </d:response>
        </multistatus>"#;

        let list = parse_propfind_entries(xml, "/dav/AdGod/").unwrap();
        assert_eq!(list.len(), 3);
        // Sorted reverse chronologically across apps
        assert_eq!(list[0].file_name, "adgod-backup-android-20261227-160000.json");
        assert_eq!(list[0].source_app, "android");
        assert!(!list[0].encrypted);
        assert_eq!(list[0].size_bytes, 777);

        assert_eq!(list[1].file_name, "adgod-backup-home-20261227-153000.json");
        assert_eq!(list[1].source_app, "home");
        assert_eq!(list[1].size_bytes, 1234);

        assert_eq!(
            list[2].file_name,
            "adgod-backup-desktop-20261227-140000.adgod.enc.json"
        );
        assert_eq!(list[2].source_app, "desktop");
        assert!(list[2].encrypted);
        assert_eq!(list[2].size_bytes, 4096); // 404 propstat ignored!
    }

    #[test]
    fn validates_paths_urls_and_filenames() {
        assert_eq!(normalize_remote_dir("AdGod/").unwrap(), "/AdGod");
        assert_eq!(normalize_remote_dir("/AdGod//sub/").unwrap(), "/AdGod/sub");
        assert_eq!(normalize_remote_dir("").unwrap(), "/");
        assert!(normalize_remote_dir("/AdGod/../secret").is_err());
        assert!(normalize_remote_dir("/AdGod/%2e%2e/secret").is_err());
        assert!(normalize_remote_dir(r"\AdGod\bad").is_err());

        assert!(validate_server_url("https://dav.example.com/dav").is_ok());
        assert!(validate_server_url("http://192.168.1.10:5005").is_ok());
        assert!(validate_server_url("file:///etc/passwd").is_err());
        assert!(validate_server_url("ftp://nas.local").is_err());

        assert!(validate_backup_filename("adgod-backup-home-20261227-120000.json").is_ok());
        assert!(validate_backup_filename("adgod-backup-desktop-20261227-120000.adgod.enc.json").is_ok());
        assert!(validate_backup_filename("adgod-backup-macos-20261227-120000.json").is_ok());
        assert!(validate_backup_filename("adgod-backup-ios-20261227-120000.adgod.enc.json").is_ok());
        assert!(validate_backup_filename("adgod-backup-linux-20261227-120000.json").is_err());
        assert!(validate_backup_filename("../adgod-backup-home-20261227-120000.json").is_err());
        assert!(validate_backup_filename("sub/adgod-backup-home-20261227-120000.json").is_err());
        assert!(validate_backup_filename("evil.json").is_err());
    }

    #[test]
    fn retention_pruning_only_removes_old_home_backups() {
        let mk = |name: &str, app: &str| WebDavBackupEntry {
            file_name: name.to_string(),
            source_app: app.to_string(),
            encrypted: false,
            size_bytes: 100,
            last_modified: None,
        };
        let entries = vec![
            mk("adgod-backup-desktop-20261220-000000.json", "desktop"),
            mk("adgod-backup-macos-20261220-120000.json", "macos"),
            mk("adgod-backup-android-20261221-000000.json", "android"),
            mk("adgod-backup-ios-20261221-120000.json", "ios"),
            mk("adgod-backup-home-20261227-030000.json", "home"),
            mk("adgod-backup-home-20261227-020000.json", "home"),
            mk("adgod-backup-home-20261227-010000.json", "home"),
            mk("adgod-backup-home-20261226-000000.json", "home"),
        ];

        let pruned =
            select_home_backups_to_prune(&entries, 2, "adgod-backup-home-20261227-030000.json");
        assert_eq!(
            pruned,
            vec![
                "adgod-backup-home-20261227-010000.json",
                "adgod-backup-home-20261226-000000.json",
            ]
        );
        // 0 means unlimited (never prune)
        assert!(select_home_backups_to_prune(&entries, 0, "").is_empty());
    }

    #[test]
    fn lan_detection_works_for_no_proxy() {
        assert!(is_local_or_lan_url(&Url::parse("http://127.0.0.1:8080").unwrap()));
        assert!(is_local_or_lan_url(&Url::parse("http://192.168.1.50:5005/dav").unwrap()));
        assert!(is_local_or_lan_url(&Url::parse("http://localhost:9000").unwrap()));
        assert!(is_local_or_lan_url(&Url::parse("http://nas.local/dav").unwrap()));
        assert!(is_local_or_lan_url(&Url::parse("http://synology/webdav").unwrap()));
        assert!(!is_local_or_lan_url(&Url::parse("https://dav.jianguoyun.com/dav").unwrap()));
    }
}
