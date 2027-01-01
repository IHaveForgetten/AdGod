use crate::config::models::{AppSettings, WebDavSettings};
use crate::dns::home_import::{
    apply_desktop_extension_v1, apply_portable_config_v1, export_portable_config_v1,
    parse_portable_config_v1, PortableConfigImportSummary, PortableImportOptions,
};
use crate::proxy::outbound::{active_internal_proxy_url, is_lan_or_loopback};
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use base64::Engine as _;
use chrono::{DateTime, Utc};
use once_cell::sync::Lazy;
use regex::Regex;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::num::NonZeroU32;
use std::time::Duration;
use url::Url;

#[cfg(target_os = "macos")]
pub const BACKUP_SOURCE_APP: &str = "macos";
#[cfg(not(target_os = "macos"))]
pub const BACKUP_SOURCE_APP: &str = "desktop";
pub const ENCRYPTED_FORMAT: &str = "adgod-encrypted-backup";
pub const ENCRYPTED_VERSION: u32 = 1;
pub const KDF_NAME: &str = "PBKDF2-HMAC-SHA256";
pub const DEFAULT_KDF_ITERATIONS: u32 = 200_000;
pub const MIN_KDF_ITERATIONS: u32 = 10_000;
pub const MAX_KDF_ITERATIONS: u32 = 2_000_000;
pub const CIPHER_NAME: &str = "AES-256-GCM";
pub const ENVELOPE_AAD: &str = "adgod-backup-v1";
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
pub const KEY_LEN: usize = 32;
pub const TAG_LEN: usize = 16;
pub const MAX_REMOTE_BACKUPS_LIMIT: u32 = 100;
pub const MAX_BACKUP_DOWNLOAD_BYTES: usize = 32 * 1024 * 1024;
pub const ERR_PASSWORD_REQUIRED_PREFIX: &str = "ENCRYPTED_PASSWORD_REQUIRED:";

static BACKUP_FILE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"^adgod-backup-(desktop|macos|android|ios|home)-([0-9]{8}-[0-9]{6})(\.adgod\.enc)?\.json$",
    )
    .expect("valid backup filename regex")
});

const PROPFIND_BODY: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<d:propfind xmlns:d="DAV:">
  <d:prop>
    <d:resourcetype/>
    <d:getcontentlength/>
    <d:getlastmodified/>
  </d:prop>
</d:propfind>"#;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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
pub struct WebDavTestResponse {
    pub ok: bool,
    pub remote_dir: String,
    pub existing_backups: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct BackupUploadOutcome {
    pub file_name: String,
    pub encrypted: bool,
    pub size_bytes: usize,
    pub deleted_old_count: usize,
    pub uploaded_at: String,
    pub retention_warning: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BackupRestoreOutcome {
    pub file_name: String,
    pub source_app: String,
    pub encrypted: bool,
    pub summary: PortableConfigImportSummary,
    pub desktop_section_applied: bool,
}

pub fn redact_secret(msg: &str, cfg: &WebDavSettings) -> String {
    let mut out = msg.to_string();
    for secret in [&cfg.password, &cfg.encryption_password] {
        let s = secret.trim();
        if s.len() >= 2 && out.contains(s) {
            out = out.replace(s, "***");
        }
    }
    out
}

pub fn validate_server_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("WebDAV 服务器地址不能为空".into());
    }
    let parsed = Url::parse(trimmed).map_err(|e| format!("无效的 WebDAV 服务器地址: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        other => return Err(format!("WebDAV 仅支持 http/https 协议，拒绝：{other}")),
    }
    if parsed.host_str().map(str::is_empty).unwrap_or(true) {
        return Err("WebDAV 服务器地址缺少主机名".into());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("WebDAV 服务器地址不应包含查询参数或锚点".into());
    }
    let mut normalized = parsed.to_string();
    while normalized.ends_with('/') {
        normalized.pop();
    }
    Ok(normalized)
}

fn percent_decode_utf8(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err("非法的百分号编码".into());
            }
            let hi = (bytes[i + 1] as char)
                .to_digit(16)
                .ok_or_else(|| "非法的百分号编码".to_string())?;
            let lo = (bytes[i + 2] as char)
                .to_digit(16)
                .ok_or_else(|| "非法的百分号编码".to_string())?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "无效的 UTF-8 编码".to_string())
}

pub fn normalize_remote_dir(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return Ok("/".to_string());
    }
    if trimmed.contains('\\') || trimmed.chars().any(|c| c.is_control()) {
        return Err("远程目录包含非法反斜杠或控制字符".into());
    }
    if trimmed.contains('?') || trimmed.contains('#') {
        return Err("远程目录不应包含查询参数或锚点".into());
    }

    let mut clean_segments: Vec<String> = Vec::new();
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." || seg.contains('\\') {
            return Err("远程目录禁止包含 .. 路径穿越".into());
        }
        if let Ok(decoded) = percent_decode_utf8(seg) {
            if decoded == ".."
                || decoded.contains('/')
                || decoded.contains('\\')
                || decoded.chars().any(|c| c.is_control())
            {
                return Err("远程目录解码后包含非法路径字符".into());
            }
        }
        clean_segments.push(seg.to_string());
    }
    if clean_segments.is_empty() {
        Ok("/".to_string())
    } else {
        Ok(format!("/{}", clean_segments.join("/")))
    }
}

pub fn validate_webdav_settings(cfg: &WebDavSettings, require_server: bool) -> Result<WebDavSettings, String> {
    let mut normalized = cfg.clone();
    normalized.server_url = normalized.server_url.trim().to_string();
    normalized.username = normalized.username.trim().to_string();
    normalized.remote_dir = normalize_remote_dir(&normalized.remote_dir)?;

    if require_server || normalized.enabled || !normalized.server_url.is_empty() {
        normalized.server_url = validate_server_url(&normalized.server_url)?;
    }

    if normalized.max_remote_backups > MAX_REMOTE_BACKUPS_LIMIT {
        return Err(format!(
            "最大保留备份数必须在 0..={MAX_REMOTE_BACKUPS_LIMIT} 范围内"
        ));
    }
    if normalized.auto_backup_enabled && normalized.auto_backup_interval_hours == 0 {
        return Err("启用自动备份时，备份间隔小时数必须大于 0".into());
    }
    if normalized.auto_backup_interval_hours > 8760 {
        return Err("自动备份间隔不能超过 8760 小时".into());
    }
    if !(5..=1440).contains(&normalized.sync_interval_minutes) {
        return Err("自动同步间隔必须在 5..=1440 分钟范围内".into());
    }
    Ok(normalized)
}

pub fn parse_backup_file_meta(file_name: &str) -> Result<(String, String, bool), String> {
    let trimmed = file_name.trim();
    if trimmed.is_empty() {
        return Err("备份文件名不能为空".into());
    }
    let decoded = percent_decode_utf8(trimmed)?;
    if decoded != trimmed
        || decoded.contains('/')
        || decoded.contains('\\')
        || decoded.contains("..")
        || decoded.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("非法备份文件名（拒绝路径穿越或特殊字符）".into());
    }
    let caps = BACKUP_FILE_RE
        .captures(&decoded)
        .ok_or_else(|| "备份文件名不符合 AdGod 规范".to_string())?;
    let source_app = caps[1].to_string();
    let timestamp = caps[2].to_string();
    let encrypted = caps.get(3).is_some();
    Ok((source_app, timestamp, encrypted))
}

pub fn validate_backup_file_name(file_name: &str) -> Result<String, String> {
    let _ = parse_backup_file_meta(file_name)?;
    Ok(file_name.trim().to_string())
}

pub fn build_backup_file_name(source_app: &str, ts: DateTime<Utc>, encrypted: bool) -> String {
    let stamp = ts.format("%Y%m%d-%H%M%S");
    if encrypted {
        format!("adgod-backup-{source_app}-{stamp}.adgod.enc.json")
    } else {
        format!("adgod-backup-{source_app}-{stamp}.json")
    }
}

pub fn build_remote_dir_url(server_url: &str, remote_dir: &str) -> Result<Url, String> {
    let base = validate_server_url(server_url)?;
    let norm_dir = normalize_remote_dir(remote_dir)?;
    let mut url = Url::parse(&base).map_err(|e| format!("解析服务器 URL 失败: {e}"))?;
    {
        let mut segs = url
            .path_segments_mut()
            .map_err(|_| "WebDAV URL 不支持路径段".to_string())?;
        segs.pop_if_empty();
        if norm_dir != "/" {
            for part in norm_dir.trim_start_matches('/').split('/') {
                if !part.is_empty() {
                    segs.push(part);
                }
            }
        }
        // Trailing slash ensures WebDAV treats the target as a collection
        segs.push("");
    }
    Ok(url)
}

pub fn build_remote_file_url(
    server_url: &str,
    remote_dir: &str,
    file_name: &str,
) -> Result<Url, String> {
    let valid_name = validate_backup_file_name(file_name)?;
    let base = validate_server_url(server_url)?;
    let norm_dir = normalize_remote_dir(remote_dir)?;
    let mut url = Url::parse(&base).map_err(|e| format!("解析服务器 URL 失败: {e}"))?;
    {
        let mut segs = url
            .path_segments_mut()
            .map_err(|_| "WebDAV URL 不支持路径段".to_string())?;
        segs.pop_if_empty();
        if norm_dir != "/" {
            for part in norm_dir.trim_start_matches('/').split('/') {
                if !part.is_empty() {
                    segs.push(part);
                }
            }
        }
        segs.push(&valid_name);
    }
    Ok(url)
}

pub fn is_auto_backup_due(cfg: &WebDavSettings, now: DateTime<Utc>) -> bool {
    if !cfg.enabled
        || !cfg.auto_backup_enabled
        || cfg.auto_backup_interval_hours == 0
        || cfg.server_url.trim().is_empty()
    {
        return false;
    }
    match cfg.last_backup_at.as_deref() {
        None => true,
        Some(ts) => match DateTime::parse_from_rfc3339(ts) {
            Ok(dt) => {
                (now - dt.with_timezone(&Utc))
                    >= chrono::Duration::hours(cfg.auto_backup_interval_hours as i64)
            }
            Err(_) => true,
        },
    }
}

pub fn encrypt_backup_payload(
    plaintext_json: &str,
    password: &str,
    source_app: &str,
    exported_at: &str,
    iterations: u32,
) -> Result<String, String> {
    if password.is_empty() {
        return Err("加密密码不能为空".into());
    }
    if !(MIN_KDF_ITERATIONS..=MAX_KDF_ITERATIONS).contains(&iterations) {
        return Err(format!(
            "KDF 迭代次数必须在 {MIN_KDF_ITERATIONS}..={MAX_KDF_ITERATIONS} 之间"
        ));
    }
    let rng = SystemRandom::new();
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rng.fill(&mut salt)
        .map_err(|_| "生成随机 salt 失败".to_string())?;
    rng.fill(&mut nonce_bytes)
        .map_err(|_| "生成随机 nonce 失败".to_string())?;

    let mut key_bytes = [0u8; KEY_LEN];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(iterations).unwrap(),
        &salt,
        password.as_bytes(),
        &mut key_bytes,
    );

    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| "初始化 AES-256-GCM 密钥失败".to_string())?;
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);

    let mut in_out = plaintext_json.as_bytes().to_vec();
    key.seal_in_place_append_tag(nonce, Aad::from(ENVELOPE_AAD.as_bytes()), &mut in_out)
        .map_err(|_| "AES-256-GCM 加密失败".to_string())?;

    let env = EncryptedBackupEnvelope {
        format: ENCRYPTED_FORMAT.to_string(),
        version: ENCRYPTED_VERSION,
        source_app: source_app.to_string(),
        exported_at: exported_at.to_string(),
        kdf: KDF_NAME.to_string(),
        iterations,
        cipher: CIPHER_NAME.to_string(),
        salt: BASE64_STD.encode(salt),
        nonce: BASE64_STD.encode(nonce_bytes),
        aad: ENVELOPE_AAD.to_string(),
        ciphertext: BASE64_STD.encode(&in_out),
    };
    serde_json::to_string_pretty(&env).map_err(|e| format!("序列化加密信封失败: {e}"))
}

pub fn is_encrypted_envelope(raw: &str) -> bool {
    let cleaned = raw.trim_start_matches('\u{FEFF}').trim();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(cleaned) {
        return val.get("format").and_then(|v| v.as_str()) == Some(ENCRYPTED_FORMAT);
    }
    false
}

pub fn decrypt_backup_payload(raw_envelope: &str, password: &str) -> Result<String, String> {
    let cleaned = raw_envelope.trim_start_matches('\u{FEFF}').trim();
    let env: EncryptedBackupEnvelope = serde_json::from_str(cleaned)
        .map_err(|e| format!("解析加密备份信封失败: {e}"))?;

    if env.format != ENCRYPTED_FORMAT {
        return Err(format!("不支持的加密备份格式：{}", env.format));
    }
    if env.version != ENCRYPTED_VERSION {
        return Err(format!("不支持的加密信封版本：{}", env.version));
    }
    if env.kdf != KDF_NAME {
        return Err(format!("不支持的密钥派生算法：{}", env.kdf));
    }
    if env.cipher != CIPHER_NAME {
        return Err(format!("不支持的加密算法：{}", env.cipher));
    }
    if !(MIN_KDF_ITERATIONS..=MAX_KDF_ITERATIONS).contains(&env.iterations) {
        return Err(format!(
            "非法的 KDF 迭代次数 {}（允许范围 {MIN_KDF_ITERATIONS}..={MAX_KDF_ITERATIONS}）",
            env.iterations
        ));
    }
    if env.aad != ENVELOPE_AAD {
        return Err("加密信封 AAD 校验不匹配".into());
    }
    if password.is_empty() {
        return Err(format!(
            "{ERR_PASSWORD_REQUIRED_PREFIX} 此备份已加密，请输入解密密码"
        ));
    }

    let salt = BASE64_STD
        .decode(env.salt.trim())
        .map_err(|_| "加密信封 salt Base64 无效".to_string())?;
    if salt.len() != SALT_LEN {
        return Err(format!("加密信封 salt 长度无效：{}", salt.len()));
    }
    let nonce_vec = BASE64_STD
        .decode(env.nonce.trim())
        .map_err(|_| "加密信封 nonce Base64 无效".to_string())?;
    if nonce_vec.len() != NONCE_LEN {
        return Err(format!("加密信封 nonce 长度无效：{}", nonce_vec.len()));
    }
    let mut ct = BASE64_STD
        .decode(env.ciphertext.trim())
        .map_err(|_| "加密信封 ciphertext Base64 无效".to_string())?;
    if ct.len() < TAG_LEN {
        return Err("加密信封密文长度不足（缺少 GCM 认证标签）".into());
    }

    let mut key_bytes = [0u8; KEY_LEN];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(env.iterations).unwrap(),
        &salt,
        password.as_bytes(),
        &mut key_bytes,
    );

    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| "初始化 AES-256-GCM 解密密钥失败".to_string())?;
    let key = LessSafeKey::new(unbound);
    let nonce_arr: [u8; NONCE_LEN] = nonce_vec
        .try_into()
        .map_err(|_| "加密信封 nonce 长度无效".to_string())?;
    let nonce = Nonce::assume_unique_for_key(nonce_arr);

    let plaintext = key
        .open_in_place(nonce, Aad::from(env.aad.as_bytes()), &mut ct)
        .map_err(|_| "解密失败：密码错误或备份内容已被篡改".to_string())?;
    String::from_utf8(plaintext.to_vec())
        .map_err(|_| "解密后的内容不是有效的 UTF-8 JSON".to_string())
}

// ---------------------------------------------------------------------------
// Namespace-agnostic, case-insensitive WebDAV PROPFIND XML parser
// ---------------------------------------------------------------------------

fn local_tag_name(raw_name: &str) -> String {
    let trimmed = raw_name.trim().trim_start_matches('/').trim();
    let local = match trimmed.rsplit_once(':') {
        Some((_, after)) => after,
        None => trimmed,
    };
    local.to_ascii_lowercase()
}

fn decode_xml_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            let decoded_char = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded_char {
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

#[derive(Default)]
struct XmlResponseBuilder {
    href: String,
    is_collection: bool,
    size_bytes: Option<u64>,
    last_modified: Option<String>,
    propstat_status: String,
    propstat_is_collection: bool,
    propstat_size_bytes: Option<u64>,
    propstat_last_modified: Option<String>,
}

impl XmlResponseBuilder {
    fn flush_propstat(&mut self) {
        let status_trimmed = self.propstat_status.trim();
        let ok = status_trimmed.is_empty()
            || status_trimmed
                .split_whitespace()
                .nth(1)
                .and_then(|code| code.parse::<u16>().ok())
                .map(|c| (200..300).contains(&c))
                .unwrap_or_else(|| status_trimmed.contains("200"));
        if ok {
            if self.propstat_is_collection {
                self.is_collection = true;
            }
            if self.propstat_size_bytes.is_some() {
                self.size_bytes = self.propstat_size_bytes;
            }
            if self.propstat_last_modified.is_some() {
                self.last_modified = self.propstat_last_modified.take();
            }
        }
        self.propstat_status.clear();
        self.propstat_is_collection = false;
        self.propstat_size_bytes = None;
        self.propstat_last_modified = None;
    }
}

fn find_tag_end(xml: &str, start_after_lt: usize) -> Option<usize> {
    let bytes = xml.as_bytes();
    let mut i = start_after_lt;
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

fn parse_tag_name(raw_tag: &str) -> String {
    let end = raw_tag
        .find(|c: char| c.is_whitespace() || c == '/')
        .unwrap_or(raw_tag.len());
    local_tag_name(&raw_tag[..end])
}

fn extract_backup_name_from_href(href_raw: &str, collection_path: &str) -> Option<(String, String, bool)> {
    let href_no_frag = href_raw.split('#').next().unwrap_or(href_raw);
    let href_no_query = href_no_frag.split('?').next().unwrap_or(href_no_frag).trim();
    if href_no_query.is_empty() || href_no_query.ends_with('/') {
        return None;
    }

    let path_only = if href_no_query.contains("://") {
        Url::parse(href_no_query).ok()?.path().to_string()
    } else {
        href_no_query.to_string()
    };
    if path_only.ends_with('/') {
        return None;
    }

    let norm_coll = collection_path.trim_end_matches('/');
    let norm_path = path_only.trim_end_matches('/');
    if !norm_coll.is_empty() && norm_path.eq_ignore_ascii_case(norm_coll) {
        return None;
    }

    let last_seg = path_only.rsplit('/').next()?.trim();
    if last_seg.is_empty() {
        return None;
    }
    let decoded = percent_decode_utf8(last_seg).ok()?;
    if decoded.contains('/')
        || decoded.contains('\\')
        || decoded.contains("..")
        || decoded.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let (source_app, timestamp, encrypted) = parse_backup_file_meta(&decoded).ok()?;
    let _ = timestamp;
    Some((decoded, source_app, encrypted))
}

pub fn parse_propfind_backups(xml: &str, collection_path: &str) -> Vec<WebDavBackupEntry> {
    let mut stack: Vec<String> = Vec::new();
    let mut cur: Option<XmlResponseBuilder> = None;
    let mut entries: Vec<(String, WebDavBackupEntry)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut pos = 0usize;
    let len = xml.len();

    let handle_text = |stack: &[String], cur: &mut Option<XmlResponseBuilder>, raw_text: &str| {
        let Some(resp) = cur.as_mut() else { return };
        if raw_text.is_empty() {
            return;
        }
        let Some(top) = stack.last() else { return };
        let in_propstat = stack.iter().any(|t| t == "propstat");
        let in_prop = stack.iter().any(|t| t == "prop");
        let text = decode_xml_entities(raw_text);
        if top == "href" && !in_propstat && stack.iter().filter(|t| *t == "response").count() >= 1 {
            if stack.len() >= 2 && stack[stack.len() - 2] == "response" {
                resp.href.push_str(&text);
            }
        } else if top == "status" && in_propstat && !in_prop {
            resp.propstat_status.push_str(&text);
        } else if top == "getcontentlength" && in_prop {
            if let Ok(sz) = text.trim().parse::<u64>() {
                resp.propstat_size_bytes = Some(sz);
            }
        } else if top == "getlastmodified" && in_prop {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                resp.propstat_last_modified = Some(trimmed.to_string());
            }
        }
    };

    let finish_response = |mut resp: XmlResponseBuilder,
                           entries: &mut Vec<(String, WebDavBackupEntry)>,
                           seen: &mut HashSet<String>| {
        if !resp.propstat_status.is_empty()
            || resp.propstat_is_collection
            || resp.propstat_size_bytes.is_some()
            || resp.propstat_last_modified.is_some()
        {
            resp.flush_propstat();
        }
        if resp.is_collection {
            return;
        }
        let href = resp.href.trim();
        let Some((file_name, source_app, encrypted)) =
            extract_backup_name_from_href(href, collection_path)
        else {
            return;
        };
        if !seen.insert(file_name.clone()) {
            return;
        }
        let ts = parse_backup_file_meta(&file_name)
            .map(|(_, t, _)| t)
            .unwrap_or_default();
        entries.push((
            ts,
            WebDavBackupEntry {
                file_name,
                source_app,
                encrypted,
                size_bytes: resp.size_bytes.unwrap_or(0),
                last_modified: resp.last_modified,
            },
        ));
    };

    while pos < len {
        let Some(rel_lt) = xml[pos..].find('<') else {
            handle_text(&stack, &mut cur, &xml[pos..]);
            break;
        };
        if rel_lt > 0 {
            handle_text(&stack, &mut cur, &xml[pos..pos + rel_lt]);
        }
        let lt = pos + rel_lt;
        let after = &xml[lt..];

        if after.starts_with("<!--") {
            if let Some(end) = after.find("-->") {
                pos = lt + end + 3;
                continue;
            }
            break;
        }
        if after.starts_with("<![CDATA[") {
            if let Some(end) = after.find("]]>") {
                handle_text(&stack, &mut cur, &after[9..end]);
                pos = lt + end + 3;
                continue;
            }
            break;
        }
        if after.starts_with("<?") {
            if let Some(end) = after.find("?>") {
                pos = lt + end + 2;
                continue;
            }
            break;
        }
        if after.starts_with("<!") {
            if let Some(end) = find_tag_end(xml, lt + 2) {
                pos = end + 1;
                continue;
            }
            break;
        }

        let Some(gt) = find_tag_end(xml, lt + 1) else {
            break;
        };
        let raw_inner = xml[lt + 1..gt].trim();
        pos = gt + 1;

        if let Some(closing) = raw_inner.strip_prefix('/') {
            let name = parse_tag_name(closing);
            if name == "propstat" {
                if let Some(resp) = cur.as_mut() {
                    resp.flush_propstat();
                }
            }
            if let Some(idx) = stack.iter().rposition(|t| t == &name) {
                stack.truncate(idx);
            }
            if name == "response" {
                if let Some(resp) = cur.take() {
                    finish_response(resp, &mut entries, &mut seen);
                }
            }
        } else {
            let self_closing = raw_inner.ends_with('/');
            let name = parse_tag_name(raw_inner);
            if name.is_empty() {
                continue;
            }
            if name == "response" {
                if let Some(prev) = cur.take() {
                    finish_response(prev, &mut entries, &mut seen);
                }
                cur = Some(XmlResponseBuilder::default());
            } else if name == "collection" {
                if stack.iter().any(|t| t == "resourcetype") {
                    if let Some(resp) = cur.as_mut() {
                        resp.propstat_is_collection = true;
                    }
                }
            }
            if !self_closing {
                stack.push(name);
            }
        }
    }

    if let Some(resp) = cur.take() {
        finish_response(resp, &mut entries, &mut seen);
    }

    entries.sort_by(|(ts_a, a), (ts_b, b)| {
        ts_b.cmp(ts_a).then_with(|| b.file_name.cmp(&a.file_name))
    });
    entries.into_iter().map(|(_, e)| e).collect()
}

pub fn select_backups_to_prune(
    entries: &[WebDavBackupEntry],
    source_app: &str,
    max_remote_backups: u32,
    keep_file_name: &str,
) -> Vec<String> {
    if max_remote_backups == 0 {
        return vec![];
    }
    let keep_limit = max_remote_backups as usize;
    let mut own: Vec<&WebDavBackupEntry> = entries
        .iter()
        .filter(|e| e.source_app == source_app)
        .collect();
    own.sort_by(|a, b| {
        let a_new = a.file_name == keep_file_name;
        let b_new = b.file_name == keep_file_name;
        let ts_a = parse_backup_file_meta(&a.file_name)
            .map(|(_, t, _)| t)
            .unwrap_or_default();
        let ts_b = parse_backup_file_meta(&b.file_name)
            .map(|(_, t, _)| t)
            .unwrap_or_default();
        b_new
            .cmp(&a_new)
            .then_with(|| ts_b.cmp(&ts_a))
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    if own.len() <= keep_limit {
        return vec![];
    }
    own[keep_limit..]
        .iter()
        .map(|e| e.file_name.clone())
        .collect()
}

// ---------------------------------------------------------------------------
// HTTP / WebDAV client with LAN no_proxy(), optional upstream proxy & TLS opt-in
// ---------------------------------------------------------------------------

fn candidate_proxies(server_url: &str, proxy_url: Option<&str>) -> Vec<Option<String>> {
    let host = Url::parse(server_url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    if is_lan_or_loopback(&host) {
        return vec![None];
    }
    if let Some(p) = proxy_url.map(str::trim).filter(|s| !s.is_empty()) {
        vec![Some(p.to_string()), None]
    } else {
        vec![None]
    }
}

fn build_http_client(
    proxy: Option<&str>,
    allow_insecure_tls: bool,
    disable_redirects: bool,
) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .user_agent(concat!("AdGod/", env!("CARGO_PKG_VERSION")))
        .danger_accept_invalid_certs(allow_insecure_tls);
    if disable_redirects {
        builder = builder.redirect(reqwest::redirect::Policy::none());
    }
    if let Some(p) = proxy {
        let pr = reqwest::Proxy::all(p).map_err(|e| format!("无效的出站代理 URL: {e}"))?;
        builder = builder.proxy(pr);
    } else {
        builder = builder.no_proxy();
    }
    builder
        .build()
        .map_err(|e| format!("创建 WebDAV HTTP 客户端失败: {e}"))
}

fn apply_basic_auth(req: reqwest::RequestBuilder, cfg: &WebDavSettings) -> reqwest::RequestBuilder {
    if !cfg.username.is_empty() || !cfg.password.is_empty() {
        req.basic_auth(&cfg.username, Some(&cfg.password))
    } else {
        req
    }
}

pub(crate) async fn send_webdav_request(
    cfg: &WebDavSettings,
    proxy_url: Option<&str>,
    method: reqwest::Method,
    url: &Url,
    headers: &[(&str, &str)],
    body: Option<Vec<u8>>,
    disable_redirects: bool,
) -> Result<reqwest::Response, String> {
    let proxies = candidate_proxies(&cfg.server_url, proxy_url);
    let mut last_err = String::new();

    for proxy_opt in proxies {
        let client = build_http_client(
            proxy_opt.as_deref(),
            cfg.allow_insecure_tls,
            disable_redirects,
        )?;
        let mut req = client.request(method.clone(), url.clone());
        req = apply_basic_auth(req, cfg);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        if let Some(ref b) = body {
            req = req.body(b.clone());
        }
        match req.send().await {
            Ok(resp) => return Ok(resp),
            Err(e) => {
                last_err = redact_secret(&e.to_string(), cfg);
            }
        }
    }

    Err(format!("WebDAV 请求失败 ({method}): {last_err}"))
}

pub(crate) fn auth_or_status_error(action: &str, status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        401 => format!("{action} 失败：鉴权失败 (HTTP 401)，请检查用户名与密码/应用密码"),
        403 => format!("{action} 失败：权限不足 (HTTP 403)"),
        404 => format!("{action} 失败：目标路径或文件不存在 (HTTP 404)"),
        code => format!("{action} 失败：服务器返回 HTTP {code}"),
    }
}

pub async fn ensure_remote_dir(cfg: &WebDavSettings, proxy_url: Option<&str>) -> Result<(), String> {
    let base = validate_server_url(&cfg.server_url)?;
    let norm_dir = normalize_remote_dir(&cfg.remote_dir)?;
    if norm_dir == "/" {
        return Ok(());
    }

    let mkcol = reqwest::Method::from_bytes(b"MKCOL").unwrap();
    let mut cumulative = Url::parse(&base).map_err(|e| format!("解析服务器 URL 失败: {e}"))?;
    for segment in norm_dir.trim_start_matches('/').split('/') {
        if segment.is_empty() {
            continue;
        }
        {
            let mut segs = cumulative
                .path_segments_mut()
                .map_err(|_| "WebDAV URL 不支持路径段".to_string())?;
            segs.pop_if_empty();
            segs.push(segment);
            segs.push("");
        }
        let resp = send_webdav_request(
            cfg,
            proxy_url,
            mkcol.clone(),
            &cumulative,
            &[],
            None,
            true,
        )
        .await?;
        let code = resp.status().as_u16();
        if !matches!(code, 200 | 201 | 204 | 301 | 405 | 409) {
            return Err(auth_or_status_error(&format!("创建远程目录 {segment}"), resp.status()));
        }
    }
    Ok(())
}

pub async fn list_remote_backups(
    cfg: &WebDavSettings,
    proxy_url: Option<&str>,
) -> Result<Vec<WebDavBackupEntry>, String> {
    let valid = validate_webdav_settings(cfg, true)?;
    let dir_url = build_remote_dir_url(&valid.server_url, &valid.remote_dir)?;
    let propfind = reqwest::Method::from_bytes(b"PROPFIND").unwrap();
    let resp = send_webdav_request(
        &valid,
        proxy_url,
        propfind,
        &dir_url,
        &[
            ("Depth", "1"),
            ("Content-Type", "application/xml; charset=utf-8"),
        ],
        Some(PROPFIND_BODY.as_bytes().to_vec()),
        false,
    )
    .await?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(vec![]);
    }
    if !(status.as_u16() == 207 || status.is_success()) {
        return Err(auth_or_status_error("读取远程目录列表", status));
    }
    let body = resp
        .text()
        .await
        .map_err(|e| redact_secret(&format!("读取 PROPFIND 响应失败: {e}"), &valid))?;
    Ok(parse_propfind_backups(&body, dir_url.path()))
}

pub async fn test_connection(
    cfg: &WebDavSettings,
    proxy_url: Option<&str>,
) -> Result<WebDavTestResponse, String> {
    let valid = validate_webdav_settings(cfg, true)?;
    let dir_url = build_remote_dir_url(&valid.server_url, &valid.remote_dir)?;
    let propfind = reqwest::Method::from_bytes(b"PROPFIND").unwrap();

    let resp = send_webdav_request(
        &valid,
        proxy_url,
        propfind.clone(),
        &dir_url,
        &[
            ("Depth", "1"),
            ("Content-Type", "application/xml; charset=utf-8"),
        ],
        Some(PROPFIND_BODY.as_bytes().to_vec()),
        false,
    )
    .await?;

    let status = resp.status();
    let xml = if status.as_u16() == 404 {
        ensure_remote_dir(&valid, proxy_url).await?;
        let resp2 = send_webdav_request(
            &valid,
            proxy_url,
            propfind,
            &dir_url,
            &[
                ("Depth", "1"),
                ("Content-Type", "application/xml; charset=utf-8"),
            ],
            Some(PROPFIND_BODY.as_bytes().to_vec()),
            false,
        )
        .await?;
        let st2 = resp2.status();
        if !(st2.as_u16() == 207 || st2.is_success()) {
            return Err(auth_or_status_error("验证远程目录", st2));
        }
        resp2
            .text()
            .await
            .map_err(|e| redact_secret(&format!("读取 PROPFIND 响应失败: {e}"), &valid))?
    } else if status.as_u16() == 207 || status.is_success() {
        resp.text()
            .await
            .map_err(|e| redact_secret(&format!("读取 PROPFIND 响应失败: {e}"), &valid))?
    } else {
        return Err(auth_or_status_error("测试 WebDAV 连接", status));
    };

    let list = parse_propfind_backups(&xml, dir_url.path());
    Ok(WebDavTestResponse {
        ok: true,
        remote_dir: valid.remote_dir.clone(),
        existing_backups: list.len(),
        message: format!("连接成功（目录 {}，现有 {} 份备份）", valid.remote_dir, list.len()),
    })
}

pub async fn upload_backup(
    settings: &AppSettings,
    cfg: &WebDavSettings,
) -> Result<BackupUploadOutcome, String> {
    let valid = validate_webdav_settings(cfg, true)?;
    let proxy_url = active_internal_proxy_url(settings);

    let now = Utc::now();
    let exported_at = now.to_rfc3339();
    let mut portable = export_portable_config_v1(settings);
    portable.exported_at = Some(exported_at.clone());
    let plain_json = serde_json::to_string_pretty(&portable)
        .map_err(|e| format!("序列化备份载荷失败: {e}"))?;

    let encrypted = !valid.encryption_password.is_empty();
    let payload_str = if encrypted {
        encrypt_backup_payload(
            &plain_json,
            &valid.encryption_password,
            BACKUP_SOURCE_APP,
            &exported_at,
            DEFAULT_KDF_ITERATIONS,
        )?
    } else {
        plain_json
    };

    let file_name = build_backup_file_name(BACKUP_SOURCE_APP, now, encrypted);
    let file_url = build_remote_file_url(&valid.server_url, &valid.remote_dir, &file_name)?;
    let payload_bytes = payload_str.into_bytes();
    let size_bytes = payload_bytes.len();

    ensure_remote_dir(&valid, proxy_url.as_deref()).await?;

    let resp = send_webdav_request(
        &valid,
        proxy_url.as_deref(),
        reqwest::Method::PUT,
        &file_url,
        &[("Content-Type", "application/json; charset=utf-8")],
        Some(payload_bytes),
        false,
    )
    .await?;
    let status = resp.status();
    if !matches!(status.as_u16(), 200 | 201 | 204) {
        return Err(auth_or_status_error("上传备份文件", status));
    }

    let mut deleted_old_count = 0usize;
    let mut retention_warning = None;
    if valid.max_remote_backups > 0 {
        match list_remote_backups(&valid, proxy_url.as_deref()).await {
            Ok(entries) => {
                let to_delete = select_backups_to_prune(
                    &entries,
                    BACKUP_SOURCE_APP,
                    valid.max_remote_backups,
                    &file_name,
                );
                for old_name in to_delete {
                    match delete_remote_backup_inner(&valid, proxy_url.as_deref(), &old_name, true)
                        .await
                    {
                        Ok(()) => deleted_old_count += 1,
                        Err(e) => {
                            let safe_err = redact_secret(&e, &valid);
                            tracing::warn!("WebDAV retention delete failed for {old_name}: {safe_err}");
                            retention_warning = Some(format!("旧备份清理部分失败: {safe_err}"));
                        }
                    }
                }
            }
            Err(e) => {
                let safe_err = redact_secret(&e, &valid);
                tracing::warn!("WebDAV retention list failed: {safe_err}");
                retention_warning = Some(format!("上传成功，但清理旧备份失败: {safe_err}"));
            }
        }
    }

    Ok(BackupUploadOutcome {
        file_name,
        encrypted,
        size_bytes,
        deleted_old_count,
        uploaded_at: exported_at,
        retention_warning,
    })
}

async fn delete_remote_backup_inner(
    valid: &WebDavSettings,
    proxy_url: Option<&str>,
    file_name: &str,
    allow_404: bool,
) -> Result<(), String> {
    let checked = validate_backup_file_name(file_name)?;
    let url = build_remote_file_url(&valid.server_url, &valid.remote_dir, &checked)?;
    let resp = send_webdav_request(
        valid,
        proxy_url,
        reqwest::Method::DELETE,
        &url,
        &[],
        None,
        false,
    )
    .await?;
    let status = resp.status();
    let code = status.as_u16();
    if matches!(code, 200 | 202 | 204) || (allow_404 && code == 404) {
        Ok(())
    } else {
        Err(auth_or_status_error("删除远程备份", status))
    }
}

pub async fn delete_remote_backup(
    cfg: &WebDavSettings,
    proxy_url: Option<&str>,
    file_name: &str,
) -> Result<String, String> {
    let valid = validate_webdav_settings(cfg, true)?;
    let checked = validate_backup_file_name(file_name)?;
    delete_remote_backup_inner(&valid, proxy_url, &checked, false).await?;
    Ok(checked)
}

pub async fn download_and_apply_backup(
    current: &mut AppSettings,
    cfg: &WebDavSettings,
    proxy_url: Option<&str>,
    file_name: &str,
    decryption_password: Option<&str>,
) -> Result<BackupRestoreOutcome, String> {
    let valid = validate_webdav_settings(cfg, true)?;
    let (meta_source, _ts, meta_encrypted) = parse_backup_file_meta(file_name)?;
    let checked = file_name.trim().to_string();
    let url = build_remote_file_url(&valid.server_url, &valid.remote_dir, &checked)?;

    let resp = send_webdav_request(
        &valid,
        proxy_url,
        reqwest::Method::GET,
        &url,
        &[],
        None,
        false,
    )
    .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(auth_or_status_error("下载远程备份", status));
    }
    if let Some(len) = resp.content_length() {
        if len > MAX_BACKUP_DOWNLOAD_BYTES as u64 {
            return Err("远程备份文件过大（超过 32 MiB 限制）".into());
        }
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| redact_secret(&format!("读取备份内容失败: {e}"), &valid))?;
    if bytes.len() > MAX_BACKUP_DOWNLOAD_BYTES {
        return Err("远程备份文件过大（超过 32 MiB 限制）".into());
    }
    let raw_text =
        String::from_utf8(bytes.to_vec()).map_err(|_| "远程备份不是有效的 UTF-8 文本".to_string())?;

    let is_enc = meta_encrypted || is_encrypted_envelope(&raw_text);
    let plain_json = if is_enc {
        let pwd = decryption_password
            .filter(|s| !s.is_empty())
            .unwrap_or(&valid.encryption_password);
        if pwd.is_empty() {
            return Err(format!(
                "{ERR_PASSWORD_REQUIRED_PREFIX} 此备份已加密，请输入解密密码"
            ));
        }
        decrypt_backup_payload(&raw_text, pwd)?
    } else {
        raw_text
    };

    let portable = parse_portable_config_v1(&plain_json)?;
    let preserved_webdav = current.webdav.clone();
    let preserved_network = current.network.clone();
    let preserved_outbound = current.outbound_proxy.clone();
    let preserved_autostart = current.general.autostart;
    let preserved_apps = current.apps.clone();

    let summary = apply_portable_config_v1(current, &portable, PortableImportOptions::full_merge());
    let desktop_section_applied = apply_desktop_extension_v1(current, &portable);

    // Hard credential & local-environment isolation invariants (§10.1)
    current.webdav = preserved_webdav;
    current.network = preserved_network;
    current.outbound_proxy = preserved_outbound;
    current.general.autostart = preserved_autostart;
    current.apps = preserved_apps;

    let effective_source = portable
        .source_app
        .clone()
        .unwrap_or_else(|| meta_source);

    Ok(BackupRestoreOutcome {
        file_name: checked,
        source_app: effective_source,
        encrypted: is_enc,
        summary,
        desktop_section_applied,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::models::{CaptureMode, ThemeMode, UserRuleEntry};
    use http_body_util::{BodyExt, Full};
    use hyper::body::{Bytes, Incoming};
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper::{Method, Request, Response, StatusCode};
    use hyper_util::rt::TokioIo;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};
    use tokio::net::TcpListener;

    #[derive(Default)]
    struct MockWebDavState {
        expected_auth: Option<String>,
        dirs: HashSet<String>,
        files: BTreeMap<String, Vec<u8>>,
        mkcol_paths: Vec<String>,
        deleted_paths: Vec<String>,
        put_paths: Vec<String>,
    }

    async fn spawn_mock_webdav(
        state: Arc<Mutex<MockWebDavState>>,
    ) -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let st = state.clone();
                tokio::spawn(async move {
                    let io = TokioIo::new(stream);
                    let svc = service_fn(move |req: Request<Incoming>| {
                        let st = st.clone();
                        async move {
                            let method = req.method().clone();
                            let path = req.uri().path().to_string();
                            let auth_hdr = req
                                .headers()
                                .get("authorization")
                                .and_then(|v| v.to_str().ok())
                                .map(String::from);
                            let body_bytes = req
                                .into_body()
                                .collect()
                                .await
                                .map(|c| c.to_bytes().to_vec())
                                .unwrap_or_default();

                            let mut guard = st.lock().unwrap();
                            if let Some(ref exp) = guard.expected_auth {
                                if auth_hdr.as_deref() != Some(exp.as_str()) {
                                    return Ok::<_, hyper::Error>(
                                        Response::builder()
                                            .status(StatusCode::UNAUTHORIZED)
                                            .body(Full::new(Bytes::from_static(b"unauthorized")))
                                            .unwrap(),
                                    );
                                }
                            }

                            match method.as_str() {
                                "MKCOL" => {
                                    guard.mkcol_paths.push(path.clone());
                                    let norm = path.trim_end_matches('/').to_string();
                                    if guard.dirs.contains(&norm) {
                                        return Ok(Response::builder()
                                            .status(StatusCode::METHOD_NOT_ALLOWED)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap());
                                    }
                                    guard.dirs.insert(norm);
                                    Ok(Response::builder()
                                        .status(StatusCode::CREATED)
                                        .body(Full::new(Bytes::new()))
                                        .unwrap())
                                }
                                "PUT" => {
                                    guard.put_paths.push(path.clone());
                                    let parent = path
                                        .rsplit_once('/')
                                        .map(|(p, _)| p.to_string())
                                        .unwrap_or_default();
                                    if !parent.is_empty() && !guard.dirs.contains(&parent) {
                                        return Ok(Response::builder()
                                            .status(StatusCode::CONFLICT)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap());
                                    }
                                    guard.files.insert(path, body_bytes);
                                    Ok(Response::builder()
                                        .status(StatusCode::CREATED)
                                        .body(Full::new(Bytes::new()))
                                        .unwrap())
                                }
                                "GET" => {
                                    if let Some(data) = guard.files.get(&path).cloned() {
                                        Ok(Response::builder()
                                            .status(StatusCode::OK)
                                            .body(Full::new(Bytes::from(data)))
                                            .unwrap())
                                    } else {
                                        Ok(Response::builder()
                                            .status(StatusCode::NOT_FOUND)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap())
                                    }
                                }
                                "DELETE" => {
                                    guard.deleted_paths.push(path.clone());
                                    if guard.files.remove(&path).is_some() {
                                        Ok(Response::builder()
                                            .status(StatusCode::NO_CONTENT)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap())
                                    } else {
                                        Ok(Response::builder()
                                            .status(StatusCode::NOT_FOUND)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap())
                                    }
                                }
                                "PROPFIND" => {
                                    let norm_dir = path.trim_end_matches('/').to_string();
                                    if !norm_dir.is_empty() && !guard.dirs.contains(&norm_dir) {
                                        return Ok(Response::builder()
                                            .status(StatusCode::NOT_FOUND)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap());
                                    }
                                    let prefix = if norm_dir.is_empty() {
                                        "/".to_string()
                                    } else {
                                        format!("{norm_dir}/")
                                    };
                                    let mut xml = format!(
                                        r#"<?xml version="1.0" encoding="utf-8"?><D:multistatus xmlns:D="DAV:"><D:response><D:href>{prefix}</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"#
                                    );
                                    for (fp, data) in &guard.files {
                                        if let Some(rest) = fp.strip_prefix(&prefix) {
                                            if !rest.contains('/') {
                                                xml.push_str(&format!(
                                                    r#"<d:response><d:href>{fp}</d:href><d:propstat><d:prop><d:resourcetype/><d:getcontentlength>{}</d:getcontentlength><d:getlastmodified>Sun, 27 Dec 2026 12:00:00 GMT</d:getlastmodified></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"#,
                                                    data.len()
                                                ));
                                            }
                                        }
                                    }
                                    xml.push_str("</D:multistatus>");
                                    Ok(Response::builder()
                                        .status(StatusCode::MULTI_STATUS)
                                        .header("Content-Type", "application/xml; charset=utf-8")
                                        .body(Full::new(Bytes::from(xml)))
                                        .unwrap())
                                }
                                _ if method == Method::OPTIONS => Ok(Response::builder()
                                    .status(StatusCode::OK)
                                    .body(Full::new(Bytes::new()))
                                    .unwrap()),
                                _ => Ok(Response::builder()
                                    .status(StatusCode::METHOD_NOT_ALLOWED)
                                    .body(Full::new(Bytes::new()))
                                    .unwrap()),
                            }
                        }
                    });
                    let _ = http1::Builder::new().serve_connection(io, svc).await;
                });
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), handle)
    }

    #[test]
    fn validates_remote_dir_server_url_and_backup_filenames() {
        assert_eq!(validate_server_url("https://dav.example.com/dav/").unwrap(), "https://dav.example.com/dav");
        assert!(validate_server_url("ftp://dav.example.com").is_err());
        assert!(validate_server_url("javascript:alert(1)").is_err());
        assert!(validate_server_url("").is_err());

        assert_eq!(normalize_remote_dir("").unwrap(), "/");
        assert_eq!(normalize_remote_dir("/").unwrap(), "/");
        assert_eq!(normalize_remote_dir("AdGod/backups/").unwrap(), "/AdGod/backups");
        assert_eq!(normalize_remote_dir("/AdGod//sub/").unwrap(), "/AdGod/sub");
        assert!(normalize_remote_dir("/AdGod/../etc").is_err());
        assert!(normalize_remote_dir("/AdGod\\sub").is_err());
        assert!(normalize_remote_dir("/AdGod/%2e%2e/etc").is_err());

        assert!(validate_backup_file_name("adgod-backup-desktop-20261227-120000.json").is_ok());
        assert!(validate_backup_file_name("adgod-backup-android-20261227-120000.adgod.enc.json").is_ok());
        assert!(validate_backup_file_name("adgod-backup-home-20261227-010203.json").is_ok());
        assert!(validate_backup_file_name("../adgod-backup-desktop-20261227-120000.json").is_err());
        assert!(validate_backup_file_name("sub/adgod-backup-desktop-20261227-120000.json").is_err());
        assert!(validate_backup_file_name("..%2fadgod-backup-desktop-20261227-120000.json").is_err());
        assert!(validate_backup_file_name("adgod-backup-unknown-20261227-120000.json").is_err());
        assert!(validate_backup_file_name("notes.txt").is_err());
    }

    #[test]
    fn parses_multi_namespace_case_insensitive_propfind_xml() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
        <!-- mock multistatus -->
        <D:multistatus xmlns:D="DAV:" xmlns:ns0="DAV:">
          <D:response>
            <D:href>/dav/AdGod/</D:href>
            <D:propstat>
              <D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop>
              <D:status>HTTP/1.1 200 OK</D:status>
            </D:propstat>
          </D:response>
          <d:Response>
            <d:Href>/dav/AdGod/adgod-backup-home-20261227-100000.json</d:Href>
            <d:PropStat>
              <d:Prop>
                <d:GetContentLength>1234</d:GetContentLength>
                <d:GetLastModified>Sun, 27 Dec 2026 10:00:00 GMT</d:GetLastModified>
              </d:Prop>
              <d:Status>HTTP/1.1 200 OK</d:Status>
            </d:PropStat>
          </d:Response>
          <response xmlns="DAV:">
            <href>https://dav.example.com/dav/AdGod/adgod-backup-desktop-20261227-120000.adgod.enc.json</href>
            <propstat>
              <prop>
                <getcontentlength>4096</getcontentlength>
                <getlastmodified>Sun, 27 Dec 2026 12:00:00 GMT</getlastmodified>
              </prop>
              <status>HTTP/1.1 200 OK</status>
            </propstat>
            <propstat>
              <prop><getcontentlength>999999</getcontentlength></prop>
              <status>HTTP/1.1 404 Not Found</status>
            </propstat>
          </response>
          <ns0:response>
            <ns0:href>/dav/AdGod/adgod-backup-android-20261227-110000.json</ns0:href>
            <ns0:propstat>
              <ns0:prop><ns0:getcontentlength>555</ns0:getcontentlength></ns0:prop>
              <ns0:status>HTTP/1.1 200 OK</ns0:status>
            </ns0:propstat>
          </ns0:response>
          <D:response>
            <D:href>/dav/AdGod/..%2Fadgod-backup-desktop-20261227-130000.json</D:href>
            <D:propstat><D:prop><D:getcontentlength>10</D:getcontentlength></D:prop></D:propstat>
          </D:response>
          <D:response>
            <D:href>/dav/AdGod/README.txt</D:href>
            <D:propstat><D:prop><D:getcontentlength>42</D:getcontentlength></D:prop></D:propstat>
          </D:response>
          <D:response>
            <D:href>/dav/AdGod/adgod-backup-desktop-20261227-140000.json</D:href>
            <D:propstat>
              <D:prop><D:resourcetype><D:collection></D:collection></D:resourcetype></D:prop>
              <D:status>HTTP/1.1 200 OK</D:status>
            </D:propstat>
          </D:response>
        </D:multistatus>"#;

        let list = parse_propfind_backups(xml, "/dav/AdGod/");
        assert_eq!(list.len(), 3);
        // Sorted strictly by UTC timestamp descending (12:00 > 11:00 > 10:00)
        assert_eq!(list[0].file_name, "adgod-backup-desktop-20261227-120000.adgod.enc.json");
        assert_eq!(list[0].source_app, "desktop");
        assert!(list[0].encrypted);
        assert_eq!(list[0].size_bytes, 4096); // 404 propstat must NOT override 200
        assert_eq!(list[1].file_name, "adgod-backup-android-20261227-110000.json");
        assert_eq!(list[1].source_app, "android");
        assert!(!list[1].encrypted);
        assert_eq!(list[1].size_bytes, 555);
        assert_eq!(list[2].file_name, "adgod-backup-home-20261227-100000.json");
        assert_eq!(list[2].source_app, "home");
        assert_eq!(list[2].size_bytes, 1234);
    }

    #[test]
    fn encryption_envelope_round_trips_and_rejects_bad_password_tamper_and_iterations() {
        let plain = r#"{"schemaVersion":1,"sourceApp":"desktop","allowlist":["bank.example.com"]}"#;
        let enc_json = encrypt_backup_payload(
            plain,
            "S3cr3t!密码",
            "desktop",
            "2026-12-27T15:00:00Z",
            12_000, // fast valid iteration count for unit test
        )
        .unwrap();

        assert!(is_encrypted_envelope(&enc_json));
        let env: EncryptedBackupEnvelope = serde_json::from_str(&enc_json).unwrap();
        assert_eq!(env.format, "adgod-encrypted-backup");
        assert_eq!(env.version, 1);
        assert_eq!(env.kdf, "PBKDF2-HMAC-SHA256");
        assert_eq!(env.cipher, "AES-256-GCM");
        assert_eq!(env.aad, "adgod-backup-v1");
        assert_eq!(BASE64_STD.decode(&env.salt).unwrap().len(), 16);
        assert_eq!(BASE64_STD.decode(&env.nonce).unwrap().len(), 12);
        assert_eq!(
            BASE64_STD.decode(&env.ciphertext).unwrap().len(),
            plain.len() + 16
        );

        let dec = decrypt_backup_payload(&enc_json, "S3cr3t!密码").unwrap();
        assert_eq!(dec, plain);

        // Wrong password rejected
        assert!(decrypt_backup_payload(&enc_json, "wrong-password").is_err());

        // Empty password returns structured prefix
        let empty_err = decrypt_backup_payload(&enc_json, "").unwrap_err();
        assert!(empty_err.starts_with(ERR_PASSWORD_REQUIRED_PREFIX));

        // Tampered ciphertext rejected
        let mut tampered_ct = BASE64_STD.decode(&env.ciphertext).unwrap();
        tampered_ct[0] ^= 0x55;
        let mut tampered_env = env.clone();
        tampered_env.ciphertext = BASE64_STD.encode(&tampered_ct);
        assert!(decrypt_backup_payload(
            &serde_json::to_string(&tampered_env).unwrap(),
            "S3cr3t!密码"
        )
        .is_err());

        // Tampered AAD rejected
        let mut bad_aad = env.clone();
        bad_aad.aad = "other-aad".into();
        assert!(decrypt_backup_payload(
            &serde_json::to_string(&bad_aad).unwrap(),
            "S3cr3t!密码"
        )
        .is_err());

        // Out-of-bounds iteration counts rejected
        let mut low_iter = env.clone();
        low_iter.iterations = 9_999;
        assert!(decrypt_backup_payload(
            &serde_json::to_string(&low_iter).unwrap(),
            "S3cr3t!密码"
        )
        .is_err());
        let mut high_iter = env;
        high_iter.iterations = 2_000_001;
        assert!(decrypt_backup_payload(
            &serde_json::to_string(&high_iter).unwrap(),
            "S3cr3t!密码"
        )
        .is_err());
    }

    #[test]
    fn retention_prunes_only_own_source_app_backups() {
        let entries = vec![
            WebDavBackupEntry {
                file_name: "adgod-backup-desktop-20261227-150000.json".into(),
                source_app: "desktop".into(),
                encrypted: false,
                size_bytes: 100,
                last_modified: None,
            },
            WebDavBackupEntry {
                file_name: "adgod-backup-android-20261227-090000.json".into(),
                source_app: "android".into(),
                encrypted: false,
                size_bytes: 100,
                last_modified: None,
            },
            WebDavBackupEntry {
                file_name: "adgod-backup-home-20261227-080000.json".into(),
                source_app: "home".into(),
                encrypted: false,
                size_bytes: 100,
                last_modified: None,
            },
            WebDavBackupEntry {
                file_name: "adgod-backup-desktop-20261227-140000.json".into(),
                source_app: "desktop".into(),
                encrypted: false,
                size_bytes: 100,
                last_modified: None,
            },
            WebDavBackupEntry {
                file_name: "adgod-backup-desktop-20261227-130000.json".into(),
                source_app: "desktop".into(),
                encrypted: false,
                size_bytes: 100,
                last_modified: None,
            },
        ];

        let prune = select_backups_to_prune(
            &entries,
            "desktop",
            2,
            "adgod-backup-desktop-20261227-150000.json",
        );
        assert_eq!(prune, vec!["adgod-backup-desktop-20261227-130000.json"]);

        let prune_zero = select_backups_to_prune(&entries, "desktop", 0, "adgod-backup-desktop-20261227-150000.json");
        assert!(prune_zero.is_empty());
    }

    #[test]
    fn five_platform_backup_regex_and_cross_end_retention_isolation() {
        let cases = [
            ("adgod-backup-desktop-20270101-100000.json", "desktop", "20270101-100000", false),
            ("adgod-backup-macos-20270101-100500.adgod.enc.json", "macos", "20270101-100500", true),
            ("adgod-backup-android-20270101-101000.json", "android", "20270101-101000", false),
            ("adgod-backup-ios-20270101-101500.adgod.enc.json", "ios", "20270101-101500", true),
            ("adgod-backup-home-20270101-102000.json", "home", "20270101-102000", false),
        ];
        for (name, expected_app, expected_ts, expected_enc) in cases {
            let (app, ts, enc) = parse_backup_file_meta(name).expect("valid 5-platform backup name");
            assert_eq!(app, expected_app);
            assert_eq!(ts, expected_ts);
            assert_eq!(enc, expected_enc);
        }
        assert!(parse_backup_file_meta("adgod-backup-linux-20270101-102000.json").is_err());
        assert!(parse_backup_file_meta("../adgod-backup-macos-20270101-102000.json").is_err());
        assert!(parse_backup_file_meta("adgod-backup-ios-20270101-102000.enc.json").is_err());

        let xml = r#"<d:multistatus xmlns:d="DAV:">
          <d:response>
            <d:href>/dav/adgod-backup-macos-20270101-120000.adgod.enc.json</d:href>
            <d:propstat><d:prop><d:getcontentlength>2048</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
          </d:response>
          <d:response>
            <d:href>/dav/adgod-backup-ios-20270101-110000.json</d:href>
            <d:propstat><d:prop><d:getcontentlength>1024</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
          </d:response>
        </d:multistatus>"#;
        let parsed = parse_propfind_backups(xml, "/dav/");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].source_app, "macos");
        assert!(parsed[0].encrypted);
        assert_eq!(parsed[1].source_app, "ios");
        assert!(!parsed[1].encrypted);

        // Pruning `macos` must NOT delete `desktop`, `android`, `ios`, or `home` backups.
        let entries = vec![
            WebDavBackupEntry { file_name: "adgod-backup-desktop-20270101-010000.json".into(), source_app: "desktop".into(), encrypted: false, size_bytes: 1, last_modified: None },
            WebDavBackupEntry { file_name: "adgod-backup-android-20270101-020000.json".into(), source_app: "android".into(), encrypted: false, size_bytes: 1, last_modified: None },
            WebDavBackupEntry { file_name: "adgod-backup-ios-20270101-030000.json".into(), source_app: "ios".into(), encrypted: false, size_bytes: 1, last_modified: None },
            WebDavBackupEntry { file_name: "adgod-backup-home-20270101-040000.json".into(), source_app: "home".into(), encrypted: false, size_bytes: 1, last_modified: None },
            WebDavBackupEntry { file_name: "adgod-backup-macos-20270101-050000.json".into(), source_app: "macos".into(), encrypted: false, size_bytes: 1, last_modified: None },
            WebDavBackupEntry { file_name: "adgod-backup-macos-20270101-060000.json".into(), source_app: "macos".into(), encrypted: false, size_bytes: 1, last_modified: None },
        ];
        assert_eq!(
            select_backups_to_prune(&entries, "macos", 1, "adgod-backup-macos-20270101-060000.json"),
            vec!["adgod-backup-macos-20270101-050000.json"]
        );
        assert_eq!(
            select_backups_to_prune(&entries, "desktop", 1, "adgod-backup-desktop-20270101-010000.json"),
            Vec::<String>::new()
        );
    }

    #[tokio::test]
    async fn mock_webdav_end_to_end_mkcol_put_list_restore_retention_delete_and_isolation() {
        let mock_state = Arc::new(Mutex::new(MockWebDavState {
            expected_auth: Some(format!("Basic {}", BASE64_STD.encode("alice:dav-pass"))),
            ..Default::default()
        }));
        {
            let mut g = mock_state.lock().unwrap();
            // Seed pre-existing old backups: 2 old desktop, 1 android, 1 home
            g.dirs.insert("/AdGod".into());
            g.dirs.insert("/AdGod/nested".into());
            g.files.insert(
                "/AdGod/nested/adgod-backup-desktop-20261226-010000.json".into(),
                b"{}".to_vec(),
            );
            g.files.insert(
                "/AdGod/nested/adgod-backup-desktop-20261226-020000.json".into(),
                b"{}".to_vec(),
            );
            g.files.insert(
                "/AdGod/nested/adgod-backup-android-20261225-010000.json".into(),
                b"{}".to_vec(),
            );
            g.files.insert(
                "/AdGod/nested/adgod-backup-home-20261224-010000.json".into(),
                b"{}".to_vec(),
            );
        }
        let (base_url, handle) = spawn_mock_webdav(mock_state.clone()).await;

        let mut source = AppSettings::default();
        source.general.theme = ThemeMode::Dark;
        source.ad_blocker.user_rules.push(UserRuleEntry {
            id: "r-dav".into(),
            rule: "||dav-blocked.example^".into(),
            enabled: true,
            comment: Some("backup-test".into()),
        });
        source.ad_blocker.allowlist.push("keep-me.example".into());
        source.dns.dns_user_rules.push("||dav-dns.example^".into());
        source.webdav = WebDavSettings {
            enabled: true,
            server_url: base_url.clone(),
            username: "alice".into(),
            password: "dav-pass".into(),
            remote_dir: "/AdGod/nested".into(),
            allow_insecure_tls: false,
            encryption_password: "backup-secret-password".into(),
            auto_backup_enabled: false,
            auto_backup_interval_hours: 24,
            max_remote_backups: 2,
            last_backup_at: None,
            last_backup_status: None,
            last_backup_error: None,
            ..Default::default()
        };

        // 1. Test auth rejection with wrong password
        let mut wrong_cfg = source.webdav.clone();
        wrong_cfg.password = "wrong".into();
        assert!(test_connection(&wrong_cfg, None).await.is_err());

        // 2. Test recursive MKCOL on fresh directory
        let mut mkcol_cfg = source.webdav.clone();
        mkcol_cfg.remote_dir = "/brand-new/sub".into();
        let test_ok = test_connection(&mkcol_cfg, None).await.unwrap();
        assert!(test_ok.ok);
        {
            let g = mock_state.lock().unwrap();
            assert!(g.mkcol_paths.contains(&"/brand-new/".to_string()));
            assert!(g.mkcol_paths.contains(&"/brand-new/sub/".to_string()));
        }

        // 3. Upload encrypted backup to /AdGod/nested (max_remote_backups = 2)
        let outcome = upload_backup(&source, &source.webdav).await.unwrap();
        assert!(outcome.encrypted);
        assert!(outcome.file_name.ends_with(".adgod.enc.json"));
        assert_eq!(outcome.deleted_old_count, 1);

        // Verify payload on server NEVER contains webdav password or encryption password
        {
            let g = mock_state.lock().unwrap();
            let raw = String::from_utf8(
                g.files
                    .get(&format!("/AdGod/nested/{}", outcome.file_name))
                    .unwrap()
                    .clone(),
            )
            .unwrap();
            assert!(is_encrypted_envelope(&raw));
            assert!(!raw.contains("dav-pass"));
            assert!(!raw.contains("backup-secret-password"));
            // Oldest desktop pruned; android & home untouched
            assert!(!g
                .files
                .contains_key("/AdGod/nested/adgod-backup-desktop-20261226-010000.json"));
            assert!(g
                .files
                .contains_key("/AdGod/nested/adgod-backup-desktop-20261226-020000.json"));
            assert!(g
                .files
                .contains_key("/AdGod/nested/adgod-backup-android-20261225-010000.json"));
            assert!(g
                .files
                .contains_key("/AdGod/nested/adgod-backup-home-20261224-010000.json"));
        }

        // 4. List returns 4 remaining backups
        let listed = list_remote_backups(&source.webdav, None).await.unwrap();
        assert_eq!(listed.len(), 4);
        assert_eq!(listed[0].file_name, outcome.file_name);

        // 5. Restore onto a fresh target with distinct local webdav/proxy/network settings
        let mut target = AppSettings::default();
        target.network.proxy_port = 19999;
        target.network.bridge_port = 19998;
        target.network.capture_mode = CaptureMode::WinDivert;
        target.network.windivert_block_quic = false;
        target.outbound_proxy.manual_proxy = "http://127.0.0.1:7890".into();
        target.webdav = WebDavSettings {
            enabled: true,
            server_url: base_url.clone(),
            username: "alice".into(),
            password: "dav-pass".into(),
            remote_dir: "/AdGod/nested".into(),
            encryption_password: String::new(), // empty locally -> must pass prompt password
            ..Default::default()
        };

        // Missing password rejected with structured prefix
        let target_dav = target.webdav.clone();
        let err = download_and_apply_backup(
            &mut target,
            &target_dav,
            None,
            &outcome.file_name,
            None,
        )
        .await
        .unwrap_err();
        assert!(err.starts_with(ERR_PASSWORD_REQUIRED_PREFIX));

        // Restore with correct password succeeds & isolates local network/proxy/webdav settings
        let restored = download_and_apply_backup(
            &mut target,
            &target_dav,
            None,
            &outcome.file_name,
            Some("backup-secret-password"),
        )
        .await
        .unwrap();
        assert_eq!(restored.source_app, "desktop");
        assert!(restored.encrypted);
        assert!(restored.desktop_section_applied);
        assert_eq!(target.general.theme, ThemeMode::Dark);
        assert!(target
            .ad_blocker
            .user_rules
            .iter()
            .any(|r| r.rule == "||dav-blocked.example^"));
        assert!(target
            .ad_blocker
            .allowlist
            .iter()
            .any(|d| d == "keep-me.example"));
        assert!(target
            .dns
            .dns_user_rules
            .iter()
            .any(|r| r == "||dav-dns.example^"));

        // Local environment strictly isolated
        assert_eq!(target.network.proxy_port, 19999);
        assert_eq!(target.network.bridge_port, 19998);
        assert_eq!(target.network.capture_mode, CaptureMode::WinDivert);
        assert!(!target.network.windivert_block_quic);
        assert_eq!(target.outbound_proxy.manual_proxy, "http://127.0.0.1:7890");
        assert_eq!(target.webdav.password, "dav-pass");
        assert!(target.webdav.encryption_password.is_empty());

        // 6. Plaintext backup payload also excludes webdav credentials
        let mut plain_cfg = source.webdav.clone();
        plain_cfg.encryption_password.clear();
        let plain_out = upload_backup(&source, &plain_cfg).await.unwrap();
        assert!(!plain_out.encrypted);
        assert!(plain_out.file_name.ends_with(".json"));
        assert!(!plain_out.file_name.ends_with(".adgod.enc.json"));
        {
            let g = mock_state.lock().unwrap();
            let raw = String::from_utf8(
                g.files
                    .get(&format!("/AdGod/nested/{}", plain_out.file_name))
                    .unwrap()
                    .clone(),
            )
            .unwrap();
            assert!(!raw.contains("dav-pass"));
            assert!(!raw.contains("backup-secret-password"));
            assert!(!raw.contains("\"webdav\""));
        }

        // 7. Path traversal delete rejected before hitting server
        assert!(delete_remote_backup(&source.webdav, None, "../secret.json")
            .await
            .is_err());

        // 8. Valid delete removes remote file
        delete_remote_backup(&source.webdav, None, &plain_out.file_name)
            .await
            .unwrap();
        {
            let g = mock_state.lock().unwrap();
            assert!(!g
                .files
                .contains_key(&format!("/AdGod/nested/{}", plain_out.file_name)));
        }

        handle.abort();
    }
}
