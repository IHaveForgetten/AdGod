use crate::config::models::{
    AppSettings, DnsFilterList, DnsProtocol, DnsServerPreset, FilterCategory, FilterSubscription,
    UserRuleEntry,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::net::IpAddr;
use std::time::Duration;
use uuid::Uuid;

pub const ADGOD_HOME_PRESET_ID: &str = "adgod-home-lan";
const MAX_CLIENT_ID_LEN: usize = 64;

fn default_true() -> bool {
    true
}

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeImportProfile {
    pub source_format: String,
    pub protocol_version: u32,
    pub name: String,
    pub host: Option<String>,
    pub api_url: Option<String>,
    pub requested_protocol: String,
    pub effective_protocol: DnsProtocol,
    pub protocol_fallback_reason: Option<String>,
    pub doh_url: Option<String>,
    pub dot_url: Option<String>,
    pub doq_url: Option<String>,
    pub udp_addr: Option<String>,
    pub client_id: String,
    pub allow_insecure_tls: bool,
    pub api_token: Option<String>,
    pub has_token: bool,
    pub sync_config: bool,
    pub target: Option<String>,
    pub version: Option<String>,
    pub resolved_endpoint: String,
    pub raw_payload: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyHomeImportRequest {
    pub name: String,
    pub host: Option<String>,
    pub api_url: Option<String>,
    pub protocol: DnsProtocol,
    pub doh_url: Option<String>,
    pub dot_url: Option<String>,
    pub udp_addr: Option<String>,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub allow_insecure_tls: bool,
    #[serde(default)]
    pub api_token: Option<String>,
    #[serde(default)]
    pub sync_config: bool,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableConfigV1 {
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exported_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_app: Option<String>,
    #[serde(default)]
    pub subscriptions: Vec<PortableSubscription>,
    #[serde(default)]
    pub user_rules: Vec<PortableUserRule>,
    #[serde(default)]
    pub allowlist: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowlist_inverted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns: Option<PortableDnsConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stealth: Option<PortableStealthConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub android: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableSubscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub category: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableUserRule {
    #[serde(default)]
    pub id: String,
    pub rule: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableDnsUpstream {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub endpoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bootstrap_ip: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub allow_insecure_tls: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableDnsFilter {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PortableDnsConfig {
    #[serde(default)]
    pub upstreams: Vec<PortableDnsUpstream>,
    #[serde(default)]
    pub dns_filters: Vec<PortableDnsFilter>,
    #[serde(default)]
    pub dns_user_rules: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PortableStealthConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_trackers: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip_tracking_params: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_dnt: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_referer: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_webrtc: Option<bool>,
}

#[derive(Debug, Clone, Copy)]
pub struct PortableImportOptions {
    pub include_subscriptions: bool,
    pub include_cosmetic_user_rules: bool,
    pub include_dns_upstreams: bool,
    pub include_stealth: bool,
}

impl PortableImportOptions {
    pub fn for_home_sync() -> Self {
        Self {
            include_subscriptions: false,
            include_cosmetic_user_rules: false,
            include_dns_upstreams: false,
            include_stealth: false,
        }
    }

    pub fn full_merge() -> Self {
        Self {
            include_subscriptions: true,
            include_cosmetic_user_rules: true,
            include_dns_upstreams: true,
            include_stealth: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PortableConfigImportSummary {
    pub subscriptions_added: usize,
    pub user_rules_added: usize,
    pub allowlist_added: usize,
    pub dns_upstreams_added: usize,
    pub dns_upstreams_skipped: usize,
    pub dns_filters_added: usize,
    pub dns_user_rules_added: usize,
    pub stealth_updated: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfflineHomeDnsAddresses {
    #[serde(default)]
    udp: Option<String>,
    #[serde(default)]
    doh: Option<String>,
    #[serde(default)]
    dot: Option<String>,
    #[serde(default)]
    doq: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfflineHomeProfileFile {
    #[serde(default = "default_profile_version")]
    profile_version: u32,
    #[serde(rename = "type", default)]
    profile_type: Option<String>,
    #[serde(default)]
    schema_version: Option<u32>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    host: Option<String>,
    #[serde(default)]
    api_url: Option<String>,
    #[serde(default)]
    preferred_protocol: Option<String>,
    #[serde(default)]
    dns_addresses: Option<OfflineHomeDnsAddresses>,
    #[serde(default)]
    client_id: Option<String>,
    #[serde(default)]
    allow_insecure_tls: bool,
    #[serde(default)]
    api_token: Option<String>,
    #[serde(default)]
    sync_config: bool,
    #[serde(default)]
    target: Option<String>,
}

fn default_profile_version() -> u32 {
    1
}

fn strip_bom_and_quotes(raw: &str) -> &str {
    let mut s = raw.trim_start_matches('\u{FEFF}').trim();
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s = s[1..s.len() - 1].trim();
    }
    s
}

fn parse_bool_flag(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn opt_non_empty(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn is_forbidden_scheme_prefix(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    for bad in [
        "javascript:",
        "vbscript:",
        "data:",
        "file:",
        "about:",
        "blob:",
        "ftp:",
    ] {
        if lower.starts_with(bad) {
            return true;
        }
    }
    false
}

fn validate_host_only(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_start_matches('[').trim_end_matches(']');
    if trimmed.is_empty() {
        return Err("主机地址不能为空".into());
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("主机地址包含非法空白或控制字符".into());
    }
    if trimmed.contains("://")
        || trimmed.contains('/')
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.contains('@')
        || trimmed.contains('\\')
    {
        return Err(format!("非法主机地址：{raw}"));
    }
    if trimmed.parse::<IpAddr>().is_ok() {
        return Ok(trimmed.to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
    {
        return Err(format!("非法主机名：{raw}"));
    }
    Ok(trimmed.to_string())
}

fn format_host_port(host: &str, port: u16) -> String {
    let clean = host.trim().trim_start_matches('[').trim_end_matches(']');
    if clean.contains(':') {
        format!("[{clean}]:{port}")
    } else {
        format!("{clean}:{port}")
    }
}

fn split_host_and_optional_port(input: &str) -> Result<(String, Option<u16>), String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("地址不能为空".into());
    }
    if is_forbidden_scheme_prefix(s) {
        return Err(format!("拒绝不安全的协议：{s}"));
    }
    if s.chars().any(|c| c.is_whitespace() || c.is_control())
        || s.contains('/')
        || s.contains('?')
        || s.contains('#')
        || s.contains('@')
        || s.contains('\\')
    {
        return Err(format!("非法端点地址：{s}"));
    }

    if let Some(rest) = s.strip_prefix('[') {
        let Some((host_part, after)) = rest.split_once(']') else {
            return Err(format!("非法 IPv6 地址：{s}"));
        };
        let host = validate_host_only(host_part)?;
        if after.is_empty() {
            return Ok((host, None));
        }
        let Some(port_str) = after.strip_prefix(':') else {
            return Err(format!("非法端口格式：{s}"));
        };
        let port: u16 = port_str
            .parse()
            .map_err(|_| format!("非法端口号：{port_str}"))?;
        if port == 0 {
            return Err("端口号必须大于 0".into());
        }
        return Ok((host, Some(port)));
    }

    let colon_count = s.matches(':').count();
    if colon_count == 0 {
        return Ok((validate_host_only(s)?, None));
    }
    if colon_count == 1 {
        let (h, p) = s.split_once(':').unwrap();
        let port: u16 = p.parse().map_err(|_| format!("非法端口号：{p}"))?;
        if port == 0 {
            return Err("端口号必须大于 0".into());
        }
        return Ok((validate_host_only(h)?, Some(port)));
    }
    if s.parse::<IpAddr>().is_ok() {
        return Ok((s.to_string(), None));
    }
    Err(format!("非法地址格式：{s}"))
}

fn validate_http_url(raw: &str, strip_info_suffix: bool) -> Result<String, String> {
    let trimmed = raw.trim();
    if is_forbidden_scheme_prefix(trimmed) {
        return Err(format!("拒绝不安全的 URL 协议：{trimmed}"));
    }
    let parsed = url::Url::parse(trimmed).map_err(|e| format!("无效的 HTTP(S) URL ({trimmed}): {e}"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        other => return Err(format!("仅允许 http/https 协议，拒绝：{other}")),
    }
    if parsed.host_str().map(str::is_empty).unwrap_or(true) {
        return Err(format!("URL 缺少主机名：{trimmed}"));
    }
    let mut normalized = parsed.to_string();
    while normalized.ends_with('/') {
        normalized.pop();
    }
    if strip_info_suffix {
        if let Some(stripped) = normalized.strip_suffix("/api/v1/info") {
            normalized = stripped.trim_end_matches('/').to_string();
        }
    }
    Ok(normalized)
}

fn validate_dot_or_doq(raw: &str, required_scheme: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(format!("{required_scheme} 端点不能为空"));
    }
    if is_forbidden_scheme_prefix(trimmed) {
        return Err(format!("拒绝不安全的协议：{trimmed}"));
    }
    let rest = if let Some((scheme, after)) = trimmed.split_once("://") {
        if !scheme.eq_ignore_ascii_case(required_scheme) {
            return Err(format!(
                "协议不匹配：期望 {required_scheme}://，实际收到 {scheme}://"
            ));
        }
        after.trim_end_matches('/')
    } else {
        trimmed
    };
    let (host, port_opt) = split_host_and_optional_port(rest)?;
    let port = port_opt.unwrap_or(853);
    Ok(format!("{required_scheme}://{}", format_host_port(&host, port)))
}

fn validate_udp_addr(raw: &str, fallback_host: Option<&str>) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("UDP DNS 地址不能为空".into());
    }
    if is_forbidden_scheme_prefix(trimmed) {
        return Err(format!("拒绝不安全的协议：{trimmed}"));
    }
    let rest = if let Some((scheme, after)) = trimmed.split_once("://") {
        if !scheme.eq_ignore_ascii_case("udp") {
            return Err(format!("UDP 端点仅允许 udp:// 或 host:port，拒绝：{scheme}://"));
        }
        after.trim_end_matches('/')
    } else {
        trimmed
    };

    if rest.chars().all(|c| c.is_ascii_digit()) {
        let port: u16 = rest
            .parse()
            .map_err(|_| format!("非法 UDP 端口号：{rest}"))?;
        if port == 0 {
            return Err("UDP 端口号必须大于 0".into());
        }
        let host = fallback_host
            .ok_or_else(|| "UDP 参数仅提供了端口号，缺少 host 信息".to_string())?;
        return Ok(format_host_port(&validate_host_only(host)?, port));
    }

    let (host, port_opt) = split_host_and_optional_port(rest)?;
    let port = port_opt.unwrap_or(53);
    Ok(format_host_port(&host, port))
}

pub fn validate_client_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.len() > MAX_CLIENT_ID_LEN {
        return Err(format!(
            "ClientID 长度超过限制（最多 {MAX_CLIENT_ID_LEN} 字符）"
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return Err("ClientID 仅允许字母、数字、点、下划线与连字符".into());
    }
    Ok(trimmed.to_string())
}

fn extract_host_from_url(raw: &str) -> Option<String> {
    url::Url::parse(raw)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches('[').trim_end_matches(']').to_string()))
        .filter(|h| !h.is_empty())
}

fn extract_host_from_udp(raw: &str) -> Option<String> {
    split_host_and_optional_port(raw).ok().map(|(h, _)| h)
}

fn percent_encode_segment(segment: &str) -> String {
    url::form_urlencoded::byte_serialize(segment.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

pub fn build_doh_endpoint_with_client_id(doh_base: &str, client_id: &str) -> String {
    let base_trimmed = doh_base.trim().trim_end_matches('/');
    let cid = client_id.trim();
    if cid.is_empty() {
        return base_trimmed.to_string();
    }
    if let Ok(mut parsed) = url::Url::parse(base_trimmed) {
        let path_trimmed = parsed.path().trim_end_matches('/');
        if path_trimmed.to_ascii_lowercase().ends_with("/dns-query") {
            let new_path = format!("{path_trimmed}/{}", percent_encode_segment(cid));
            parsed.set_path(&new_path);
            return parsed.to_string();
        }
        return base_trimmed.to_string();
    }
    if base_trimmed.to_ascii_lowercase().ends_with("/dns-query") {
        format!("{base_trimmed}/{}", percent_encode_segment(cid))
    } else {
        base_trimmed.to_string()
    }
}

fn proto_name(proto: &DnsProtocol) -> &'static str {
    match proto {
        DnsProtocol::Doh => "doh",
        DnsProtocol::Dot => "dot",
        DnsProtocol::Udp => "udp",
    }
}

fn first_available_protocol(
    has_doh: bool,
    has_dot: bool,
    has_udp: bool,
) -> Option<DnsProtocol> {
    if has_doh {
        Some(DnsProtocol::Doh)
    } else if has_dot {
        Some(DnsProtocol::Dot)
    } else if has_udp {
        Some(DnsProtocol::Udp)
    } else {
        None
    }
}

pub fn resolve_desktop_protocol(
    requested_raw: Option<&str>,
    has_doh: bool,
    has_dot: bool,
    has_udp: bool,
) -> Result<(String, DnsProtocol, Option<String>), String> {
    let fallback = first_available_protocol(has_doh, has_dot, has_udp)
        .ok_or_else(|| "未提供任何桌面端可用的 DNS 端点（DoH / DoT / UDP）".to_string())?;
    let req = requested_raw
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    match req.as_str() {
        "" => Ok((proto_name(&fallback).to_string(), fallback, None)),
        "doq" => {
            let reason = format!("doq_unsupported_fallback_to_{}", proto_name(&fallback));
            Ok(("doq".to_string(), fallback, Some(reason)))
        }
        "doh" => {
            if has_doh {
                Ok(("doh".to_string(), DnsProtocol::Doh, None))
            } else {
                let reason = format!("doh_unavailable_fallback_to_{}", proto_name(&fallback));
                Ok(("doh".to_string(), fallback, Some(reason)))
            }
        }
        "dot" => {
            if has_dot {
                Ok(("dot".to_string(), DnsProtocol::Dot, None))
            } else {
                let reason = format!("dot_unavailable_fallback_to_{}", proto_name(&fallback));
                Ok(("dot".to_string(), fallback, Some(reason)))
            }
        }
        "udp" => {
            if has_udp {
                Ok(("udp".to_string(), DnsProtocol::Udp, None))
            } else {
                let reason = format!("udp_unavailable_fallback_to_{}", proto_name(&fallback));
                Ok(("udp".to_string(), fallback, Some(reason)))
            }
        }
        other => Err(format!("不支持的协议参数：{other}")),
    }
}

fn assemble_home_profile(
    source_format: &str,
    protocol_version: u32,
    name_opt: Option<String>,
    host_opt: Option<String>,
    api_opt: Option<String>,
    proto_opt: Option<String>,
    doh_opt: Option<String>,
    dot_opt: Option<String>,
    doq_opt: Option<String>,
    udp_opt: Option<String>,
    cid_opt: Option<String>,
    allow_insecure_tls: bool,
    token_opt: Option<String>,
    sync_config: bool,
    target_opt: Option<String>,
    version_opt: Option<String>,
    raw_payload: String,
) -> Result<HomeImportProfile, String> {
    if protocol_version == 0 || protocol_version > 1 {
        return Err(format!(
            "不支持的导入协议版本 v={protocol_version}，请升级 AdGod 客户端"
        ));
    }

    let api_url = match api_opt.as_deref() {
        Some(v) => Some(validate_http_url(v, true)?),
        None => None,
    };
    let doh_url = match doh_opt.as_deref() {
        Some(v) => Some(validate_http_url(v, false)?),
        None => None,
    };
    let dot_url = match dot_opt.as_deref() {
        Some(v) => Some(validate_dot_or_doq(v, "tls")?),
        None => None,
    };
    let doq_url = match doq_opt.as_deref() {
        Some(v) => Some(validate_dot_or_doq(v, "quic")?),
        None => None,
    };

    let explicit_host = match host_opt.as_deref() {
        Some(v) => Some(validate_host_only(v)?),
        None => None,
    };
    let inferred_host = explicit_host
        .clone()
        .or_else(|| api_url.as_deref().and_then(extract_host_from_url))
        .or_else(|| doh_url.as_deref().and_then(extract_host_from_url))
        .or_else(|| dot_url.as_deref().and_then(extract_host_from_url))
        .or_else(|| doq_url.as_deref().and_then(extract_host_from_url));

    let mut udp_addr = match udp_opt.as_deref() {
        Some(v) => Some(validate_udp_addr(v, inferred_host.as_deref())?),
        None => None,
    };

    let host = inferred_host.or_else(|| udp_addr.as_deref().and_then(extract_host_from_udp));
    if api_url.is_none()
        && host.is_none()
        && doh_url.is_none()
        && dot_url.is_none()
        && doq_url.is_none()
        && udp_addr.is_none()
    {
        return Err("导入内容至少需要包含 api、host 或任一 DNS 端点".into());
    }

    if doh_url.is_none() && dot_url.is_none() && udp_addr.is_none() {
        if let Some(ref h) = host {
            udp_addr = Some(format_host_port(h, 53));
        }
    }

    let client_id = validate_client_id(cid_opt.as_deref().unwrap_or(""))?;
    let (requested_protocol, effective_protocol, protocol_fallback_reason) =
        resolve_desktop_protocol(
            proto_opt.as_deref(),
            doh_url.is_some(),
            dot_url.is_some(),
            udp_addr.is_some(),
        )?;

    let resolved_endpoint = match effective_protocol {
        DnsProtocol::Doh => build_doh_endpoint_with_client_id(
            doh_url.as_deref().unwrap_or(""),
            &client_id,
        ),
        DnsProtocol::Dot => dot_url.clone().unwrap_or_default(),
        DnsProtocol::Udp => udp_addr.clone().unwrap_or_default(),
    };

    let api_token = opt_non_empty(token_opt.as_deref());
    let has_token = api_token.is_some();
    let name = opt_non_empty(name_opt.as_deref()).unwrap_or_else(|| "AdGod Home".to_string());
    let target = opt_non_empty(target_opt.as_deref()).map(|t| t.to_ascii_lowercase());

    Ok(HomeImportProfile {
        source_format: source_format.to_string(),
        protocol_version,
        name,
        host,
        api_url,
        requested_protocol,
        effective_protocol,
        protocol_fallback_reason,
        doh_url,
        dot_url,
        doq_url,
        udp_addr,
        client_id,
        allow_insecure_tls,
        api_token,
        has_token,
        sync_config,
        target,
        version: opt_non_empty(version_opt.as_deref()),
        resolved_endpoint,
        raw_payload,
    })
}

pub fn parse_home_import_payload(raw: &str) -> Result<HomeImportProfile, String> {
    let cleaned = strip_bom_and_quotes(raw);
    if cleaned.is_empty() {
        return Err("导入内容为空".into());
    }

    if cleaned.starts_with('{') {
        let parsed: OfflineHomeProfileFile = serde_json::from_str(cleaned)
            .map_err(|e| format!("解析 .adgod-home.json 失败：{e}"))?;
        if parsed.profile_type.as_deref() != Some("adgod-home-connect") {
            if parsed.schema_version.is_some() {
                return Err(
                    "检测到 Schema v1 规则配置包（schemaVersion），请在设置页使用「导入跨端配置」"
                        .into(),
                );
            }
            return Err("JSON 文件缺少 \"type\": \"adgod-home-connect\" 标识".into());
        }
        let addrs = parsed.dns_addresses;
        return assemble_home_profile(
            "profileJson",
            parsed.profile_version,
            parsed.name,
            parsed.host,
            parsed.api_url,
            parsed.preferred_protocol,
            addrs.as_ref().and_then(|a| opt_non_empty(a.doh.as_deref())),
            addrs.as_ref().and_then(|a| opt_non_empty(a.dot.as_deref())),
            addrs.as_ref().and_then(|a| opt_non_empty(a.doq.as_deref())),
            addrs.as_ref().and_then(|a| opt_non_empty(a.udp.as_deref())),
            parsed.client_id,
            parsed.allow_insecure_tls,
            parsed.api_token,
            parsed.sync_config,
            parsed.target,
            parsed.version,
            cleaned.to_string(),
        );
    }

    if cleaned.len() >= 8 && cleaned[..8].eq_ignore_ascii_case("adgod://") {
        let parsed =
            url::Url::parse(cleaned).map_err(|e| format!("解析 adgod:// 链接失败：{e}"))?;
        if !parsed.scheme().eq_ignore_ascii_case("adgod") {
            return Err("仅支持 adgod://home 深度链接".into());
        }
        let host_part = parsed.host_str().unwrap_or("");
        if !host_part.eq_ignore_ascii_case("home") {
            return Err(format!("不支持的深度链接目标：adgod://{host_part}"));
        }

        let mut v_opt: Option<u32> = None;
        let mut host_opt: Option<String> = None;
        let mut api_opt: Option<String> = None;
        let mut proto_opt: Option<String> = None;
        let mut doh_opt: Option<String> = None;
        let mut dot_opt: Option<String> = None;
        let mut doq_opt: Option<String> = None;
        let mut udp_opt: Option<String> = None;
        let mut cid_opt: Option<String> = None;
        let mut name_opt: Option<String> = None;
        let mut insecure = false;
        let mut token_opt: Option<String> = None;
        let mut sync_config = false;
        let mut target_opt: Option<String> = None;

        for (k, v) in parsed.query_pairs() {
            let val = v.trim();
            match k.as_ref() {
                "v" if !val.is_empty() => {
                    let parsed_v: u32 = val
                        .parse()
                        .map_err(|_| format!("非法的协议版本号 v={val}"))?;
                    v_opt = Some(parsed_v);
                }
                "host" => host_opt = opt_non_empty(Some(val)),
                "api" => api_opt = opt_non_empty(Some(val)),
                "proto" => proto_opt = opt_non_empty(Some(val)),
                "doh" => doh_opt = opt_non_empty(Some(val)),
                "dot" => dot_opt = opt_non_empty(Some(val)),
                "doq" => doq_opt = opt_non_empty(Some(val)),
                "udp" => udp_opt = opt_non_empty(Some(val)),
                "cid" => cid_opt = opt_non_empty(Some(val)),
                "name" => name_opt = opt_non_empty(Some(val)),
                "insecure" => insecure = parse_bool_flag(val),
                "token" => token_opt = opt_non_empty(Some(val)),
                "sync" => sync_config = parse_bool_flag(val),
                "target" => target_opt = opt_non_empty(Some(val)),
                _ => {}
            }
        }

        return assemble_home_profile(
            "deepLink",
            v_opt.unwrap_or(1),
            name_opt,
            host_opt,
            api_opt,
            proto_opt,
            doh_opt,
            dot_opt,
            doq_opt,
            udp_opt,
            cid_opt,
            insecure,
            token_opt,
            sync_config,
            target_opt,
            None,
            cleaned.to_string(),
        );
    }

    Err("仅支持 adgod://home?... 链接或 .adgod-home.json 配置文件".into())
}

pub fn build_adgod_home_preset(req: &ApplyHomeImportRequest) -> Result<DnsServerPreset, String> {
    let cid = validate_client_id(&req.client_id)?;
    let fallback_host = match req.host.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(h) => Some(validate_host_only(h)?),
        None => req
            .api_url
            .as_deref()
            .and_then(|u| validate_http_url(u, true).ok())
            .and_then(|u| extract_host_from_url(&u)),
    };

    let endpoint = match req.protocol {
        DnsProtocol::Doh => {
            let raw_doh = req
                .doh_url
                .as_deref()
                .ok_or_else(|| "所选 DoH 协议缺少有效的 DoH 地址".to_string())?;
            let valid_base = validate_http_url(raw_doh, false)?;
            build_doh_endpoint_with_client_id(&valid_base, &cid)
        }
        DnsProtocol::Dot => {
            let raw_dot = req
                .dot_url
                .as_deref()
                .ok_or_else(|| "所选 DoT 协议缺少有效的 DoT 地址".to_string())?;
            validate_dot_or_doq(raw_dot, "tls")?
        }
        DnsProtocol::Udp => {
            let raw_udp = req
                .udp_addr
                .as_deref()
                .ok_or_else(|| "所选 UDP 协议缺少有效的 UDP 地址".to_string())?;
            validate_udp_addr(raw_udp, fallback_host.as_deref())?
        }
    };

    let bootstrap_ip = match req.protocol {
        DnsProtocol::Doh | DnsProtocol::Dot => extract_host_from_url(&endpoint),
        DnsProtocol::Udp => extract_host_from_udp(&endpoint),
    }
    .filter(|h| h.parse::<IpAddr>().is_ok())
    .or_else(|| fallback_host.filter(|h| h.parse::<IpAddr>().is_ok()));

    let display_name = if req.name.trim().is_empty() {
        "AdGod Home".to_string()
    } else {
        req.name.trim().to_string()
    };
    let ver_suffix = req
        .version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|v| format!(" v{v}"))
        .unwrap_or_default();

    Ok(DnsServerPreset {
        id: ADGOD_HOME_PRESET_ID.to_string(),
        name: format!("{display_name} ({})", proto_name(&req.protocol).to_uppercase()),
        provider: "AdGod Home".to_string(),
        description: format!("局域网 {display_name}{ver_suffix}"),
        protocol: req.protocol.clone(),
        endpoint,
        bootstrap_ip,
        custom: true,
        last_latency_ms: None,
        allow_insecure_tls: if req.protocol == DnsProtocol::Udp {
            false
        } else {
            req.allow_insecure_tls
        },
    })
}

pub async fn fetch_home_portable_config_v1(
    api_url: &str,
    api_token: Option<&str>,
    allow_insecure_tls: bool,
) -> Result<PortableConfigV1, String> {
    let base = validate_http_url(api_url, true)?;
    let url = format!("{base}/api/v1/config/export");
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(6))
        .danger_accept_invalid_certs(allow_insecure_tls)
        .build()
        .map_err(|e| format!("创建同步客户端失败: {e}"))?;

    let mut req = client.get(&url);
    if let Some(tok) = api_token.map(str::trim).filter(|s| !s.is_empty()) {
        req = req.header("Authorization", format!("Bearer {tok}"));
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("拉取 Home 配置失败 ({url}): {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("拉取 Home 配置返回 HTTP {}", resp.status()));
    }
    let body = resp
        .text()
        .await
        .map_err(|e| format!("读取 Home 配置响应失败: {e}"))?;
    parse_portable_config_v1(&body)
}

pub fn parse_portable_config_v1(raw: &str) -> Result<PortableConfigV1, String> {
    let cleaned = raw.trim_start_matches('\u{FEFF}').trim();
    if cleaned.is_empty() {
        return Err("配置文件为空".into());
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(cleaned) {
        if val.get("type").and_then(|v| v.as_str()) == Some("adgod-home-connect") {
            return Err(
                "检测到 .adgod-home.json 接入配置包，请通过 Home 一键接入确认弹窗导入".into(),
            );
        }
    }
    let cfg: PortableConfigV1 =
        serde_json::from_str(cleaned).map_err(|e| format!("解析 Schema v1 配置失败：{e}"))?;
    if cfg.schema_version != 1 {
        return Err(format!(
            "不支持的配置 Schema 版本：{}（当前仅支持 v1）",
            cfg.schema_version
        ));
    }
    Ok(cfg)
}

fn category_to_str(cat: &FilterCategory) -> &'static str {
    match cat {
        FilterCategory::Ads => "ads",
        FilterCategory::Privacy => "privacy",
        FilterCategory::Annoyances => "annoyances",
        FilterCategory::Social => "social",
        FilterCategory::Regional => "regional",
        FilterCategory::Custom => "custom",
    }
}

fn str_to_category(raw: &str) -> FilterCategory {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ads" => FilterCategory::Ads,
        "privacy" => FilterCategory::Privacy,
        "annoyances" => FilterCategory::Annoyances,
        "social" => FilterCategory::Social,
        "regional" => FilterCategory::Regional,
        _ => FilterCategory::Custom,
    }
}

fn is_allowed_filter_url(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("builtin://")
}

pub fn is_cosmetic_rule(rule: &str) -> bool {
    let trimmed = rule.trim();
    trimmed.contains("##")
        || trimmed.contains("#@#")
        || trimmed.contains("#?#")
        || trimmed.contains("#@?#")
        || trimmed.contains("#$#")
        || trimmed.contains("#@$#")
        || trimmed.contains("$$")
        || trimmed.contains("$@$")
}

pub fn export_portable_config_v1(settings: &AppSettings) -> PortableConfigV1 {
    PortableConfigV1 {
        schema_version: 1,
        exported_at: Some(Utc::now().to_rfc3339()),
        source_app: Some(crate::system::webdav::BACKUP_SOURCE_APP.to_string()),
        subscriptions: settings
            .ad_blocker
            .subscriptions
            .iter()
            .map(|s| PortableSubscription {
                id: s.id.clone(),
                name: s.name.clone(),
                url: s.url.clone(),
                category: category_to_str(&s.category).to_string(),
                enabled: s.enabled,
            })
            .collect(),
        user_rules: settings
            .ad_blocker
            .user_rules
            .iter()
            .map(|r| PortableUserRule {
                id: r.id.clone(),
                rule: r.rule.clone(),
                enabled: r.enabled,
                comment: r.comment.clone(),
            })
            .collect(),
        allowlist: settings.ad_blocker.allowlist.clone(),
        allowlist_inverted: Some(settings.ad_blocker.allowlist_inverted),
        dns: Some(PortableDnsConfig {
            upstreams: settings
                .dns
                .servers
                .iter()
                .map(|s| PortableDnsUpstream {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    protocol: proto_name(&s.protocol).to_string(),
                    endpoint: s.endpoint.clone(),
                    bootstrap_ip: s.bootstrap_ip.clone(),
                    allow_insecure_tls: s.allow_insecure_tls,
                })
                .collect(),
            dns_filters: settings
                .dns
                .dns_filters
                .iter()
                .map(|f| PortableDnsFilter {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    url: f.url.clone(),
                    enabled: f.enabled,
                })
                .collect(),
            dns_user_rules: settings.dns.dns_user_rules.clone(),
        }),
        stealth: Some(PortableStealthConfig {
            enabled: Some(settings.stealth.enabled),
            block_trackers: Some(settings.stealth.block_trackers),
            strip_tracking_params: Some(settings.stealth.strip_tracking_params),
            send_dnt: Some(settings.stealth.send_dnt),
            hide_referer: Some(settings.stealth.hide_referer),
            block_webrtc: Some(settings.stealth.block_webrtc),
        }),
        desktop: Some(serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "selectedServerId": settings.dns.selected_server_id,
            "adBlockerEnabled": settings.ad_blocker.enabled,
            "dnsEnabled": settings.dns.enabled,
            "dnsBlockingMode": settings.dns.blocking_mode,
            "dnsCacheEnabled": settings.dns.cache_enabled,
            "dnsCacheSize": settings.dns.cache_size,
            "browsingSecurity": {
                "enabled": settings.browsing_security.enabled,
                "notifyOnBlock": settings.browsing_security.notify_on_block,
                "threatListUrl": settings.browsing_security.threat_list_url,
            },
            "general": {
                "theme": settings.general.theme,
                "language": settings.general.language,
                "closeToTray": settings.general.close_to_tray,
                "autoUpdateFiltersHours": settings.general.auto_update_filters_hours,
                "startMinimized": settings.general.start_minimized,
            },
            "stealthExtra": {
                "trackingParams": settings.stealth.tracking_params,
                "hideSearchQueries": settings.stealth.hide_search_queries,
                "spoofUserAgent": settings.stealth.spoof_user_agent,
                "customUserAgent": settings.stealth.custom_user_agent,
                "stripXClientData": settings.stealth.strip_x_client_data,
                "selfDestructThirdPartyCookies": settings.stealth.self_destruct_third_party_cookies,
                "thirdPartyCookieTtlMinutes": settings.stealth.third_party_cookie_ttl_minutes,
            },
            "extensions": settings.extensions,
        })),
        android: None,
        home: None,
    }
}

/// Apply non-sensitive Desktop extension settings from a same-end Schema v1 backup.
/// Strictly NEVER touches `webdav`, `network`, `outbound_proxy`, `general.autostart`, `apps`, or Root CA.
pub fn apply_desktop_extension_v1(settings: &mut AppSettings, cfg: &PortableConfigV1) -> bool {
    if !cfg
        .source_app
        .as_deref()
        .map(|s| s.eq_ignore_ascii_case("desktop") || s.eq_ignore_ascii_case("macos"))
        .unwrap_or(false)
    {
        return false;
    }
    let Some(ext) = cfg.desktop.as_ref().and_then(|v| v.as_object()) else {
        return false;
    };

    let mut applied = false;

    if let Some(sel_id) = ext.get("selectedServerId").and_then(|v| v.as_str()) {
        let trimmed = sel_id.trim();
        if !trimmed.is_empty() && settings.dns.servers.iter().any(|s| s.id == trimmed) {
            settings.dns.selected_server_id = trimmed.to_string();
            applied = true;
        }
    }
    if let Some(v) = ext.get("adBlockerEnabled").and_then(|v| v.as_bool()) {
        settings.ad_blocker.enabled = v;
        applied = true;
    }
    if let Some(v) = ext.get("dnsEnabled").and_then(|v| v.as_bool()) {
        settings.dns.enabled = v;
        applied = true;
    }
    if let Some(mode_val) = ext.get("dnsBlockingMode") {
        if let Ok(mode) =
            serde_json::from_value::<crate::config::models::DnsBlockingMode>(mode_val.clone())
        {
            settings.dns.blocking_mode = mode;
            applied = true;
        }
    }
    if let Some(v) = ext.get("dnsCacheEnabled").and_then(|v| v.as_bool()) {
        settings.dns.cache_enabled = v;
        applied = true;
    }
    if let Some(sz) = ext.get("dnsCacheSize").and_then(|v| v.as_u64()) {
        settings.dns.cache_size = (sz as usize).clamp(128, 100_000);
        applied = true;
    }
    if let Some(bs) = ext.get("browsingSecurity").and_then(|v| v.as_object()) {
        if let Some(v) = bs.get("enabled").and_then(|v| v.as_bool()) {
            settings.browsing_security.enabled = v;
            applied = true;
        }
        if let Some(v) = bs.get("notifyOnBlock").and_then(|v| v.as_bool()) {
            settings.browsing_security.notify_on_block = v;
            applied = true;
        }
        if let Some(url) = bs.get("threatListUrl").and_then(|v| v.as_str()) {
            let trimmed = url.trim();
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                settings.browsing_security.threat_list_url = trimmed.to_string();
                applied = true;
            }
        }
    }
    if let Some(gen) = ext.get("general").and_then(|v| v.as_object()) {
        if let Some(theme_val) = gen.get("theme") {
            if let Ok(theme) =
                serde_json::from_value::<crate::config::models::ThemeMode>(theme_val.clone())
            {
                settings.general.theme = theme;
                applied = true;
            }
        }
        if let Some(lang) = gen.get("language").and_then(|v| v.as_str()) {
            if matches!(lang, "zh-CN" | "en-US") {
                settings.general.language = lang.to_string();
                applied = true;
            }
        }
        if let Some(v) = gen.get("closeToTray").and_then(|v| v.as_bool()) {
            settings.general.close_to_tray = v;
            applied = true;
        }
        if let Some(h) = gen.get("autoUpdateFiltersHours").and_then(|v| v.as_u64()) {
            settings.general.auto_update_filters_hours = (h as u32).min(720);
            applied = true;
        }
        if let Some(v) = gen.get("startMinimized").and_then(|v| v.as_bool()) {
            settings.general.start_minimized = v;
            applied = true;
        }
    }
    if let Some(se) = ext.get("stealthExtra").and_then(|v| v.as_object()) {
        if let Some(arr) = se.get("trackingParams").and_then(|v| v.as_array()) {
            let params: Vec<String> = arr
                .iter()
                .filter_map(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            if !params.is_empty() {
                settings.stealth.tracking_params = params;
                applied = true;
            }
        }
        if let Some(v) = se.get("hideSearchQueries").and_then(|v| v.as_bool()) {
            settings.stealth.hide_search_queries = v;
            applied = true;
        }
        if let Some(v) = se.get("spoofUserAgent").and_then(|v| v.as_bool()) {
            settings.stealth.spoof_user_agent = v;
            applied = true;
        }
        if let Some(ua) = se.get("customUserAgent").and_then(|v| v.as_str()) {
            settings.stealth.custom_user_agent = ua.to_string();
            applied = true;
        }
        if let Some(v) = se.get("stripXClientData").and_then(|v| v.as_bool()) {
            settings.stealth.strip_x_client_data = v;
            applied = true;
        }
        if let Some(v) = se
            .get("selfDestructThirdPartyCookies")
            .and_then(|v| v.as_bool())
        {
            settings.stealth.self_destruct_third_party_cookies = v;
            applied = true;
        }
        if let Some(ttl) = se.get("thirdPartyCookieTtlMinutes").and_then(|v| v.as_u64()) {
            settings.stealth.third_party_cookie_ttl_minutes = (ttl as u32).min(10080);
            applied = true;
        }
    }
    if let Some(exts_val) = ext.get("extensions") {
        if let Ok(incoming_exts) =
            serde_json::from_value::<Vec<crate::config::models::UserScriptItem>>(exts_val.clone())
        {
            for item in incoming_exts {
                if item.id.trim().is_empty() {
                    continue;
                }
                if let Some(pos) = settings.extensions.iter().position(|e| e.id == item.id) {
                    settings.extensions[pos] = item;
                } else {
                    settings.extensions.push(item);
                }
                applied = true;
            }
        }
    }

    applied
}

fn normalize_allowlist_domain(raw: &str) -> String {
    raw.trim()
        .trim_end_matches('.')
        .trim_start_matches("*.")
        .to_ascii_lowercase()
}

pub fn apply_portable_config_v1(
    settings: &mut AppSettings,
    cfg: &PortableConfigV1,
    opts: PortableImportOptions,
) -> PortableConfigImportSummary {
    let mut summary = PortableConfigImportSummary::default();

    if opts.include_subscriptions {
        let mut seen_ids: HashSet<String> = settings
            .ad_blocker
            .subscriptions
            .iter()
            .map(|s| s.id.to_ascii_lowercase())
            .collect();
        let mut seen_urls: HashSet<String> = settings
            .ad_blocker
            .subscriptions
            .iter()
            .map(|s| s.url.trim().to_ascii_lowercase())
            .collect();

        for sub in &cfg.subscriptions {
            let url = sub.url.trim();
            if url.is_empty() || !is_allowed_filter_url(url) {
                continue;
            }
            let id = if sub.id.trim().is_empty() {
                format!("sub-{}", Uuid::new_v4().simple())
            } else {
                sub.id.trim().to_string()
            };
            if seen_ids.contains(&id.to_ascii_lowercase())
                || seen_urls.contains(&url.to_ascii_lowercase())
            {
                continue;
            }
            seen_ids.insert(id.to_ascii_lowercase());
            seen_urls.insert(url.to_ascii_lowercase());
            settings.ad_blocker.subscriptions.push(FilterSubscription {
                id,
                name: if sub.name.trim().is_empty() {
                    url.to_string()
                } else {
                    sub.name.trim().to_string()
                },
                description: "跨端导入订阅过滤器".into(),
                category: str_to_category(&sub.category),
                url: url.to_string(),
                enabled: sub.enabled,
                builtin: url.to_ascii_lowercase().starts_with("builtin://"),
                rule_count: 0,
                last_updated: None,
                last_error: None,
            });
            summary.subscriptions_added += 1;
        }
    }

    let mut seen_rules: HashSet<String> = settings
        .ad_blocker
        .user_rules
        .iter()
        .map(|r| r.rule.trim().to_string())
        .collect();
    for incoming in &cfg.user_rules {
        let rule = incoming.rule.trim();
        if rule.is_empty() {
            continue;
        }
        if !opts.include_cosmetic_user_rules && is_cosmetic_rule(rule) {
            continue;
        }
        if seen_rules.contains(rule) {
            continue;
        }
        seen_rules.insert(rule.to_string());
        settings.ad_blocker.user_rules.push(UserRuleEntry {
            id: if incoming.id.trim().is_empty() {
                Uuid::new_v4().to_string()
            } else {
                incoming.id.trim().to_string()
            },
            rule: rule.to_string(),
            enabled: incoming.enabled,
            comment: incoming.comment.clone(),
        });
        summary.user_rules_added += 1;
    }

    let mut seen_allow: HashSet<String> = settings
        .ad_blocker
        .allowlist
        .iter()
        .map(|d| normalize_allowlist_domain(d))
        .collect();
    for raw_dom in &cfg.allowlist {
        let dom = normalize_allowlist_domain(raw_dom);
        if dom.is_empty() || seen_allow.contains(&dom) {
            continue;
        }
        seen_allow.insert(dom.clone());
        settings.ad_blocker.allowlist.push(dom);
        summary.allowlist_added += 1;
    }
    if opts.include_subscriptions {
        if let Some(inv) = cfg.allowlist_inverted {
            settings.ad_blocker.allowlist_inverted = inv;
        }
    }

    if let Some(ref dns_cfg) = cfg.dns {
        let mut seen_dns_ids: HashSet<String> = settings
            .dns
            .dns_filters
            .iter()
            .map(|f| f.id.to_ascii_lowercase())
            .collect();
        let mut seen_dns_urls: HashSet<String> = settings
            .dns
            .dns_filters
            .iter()
            .map(|f| f.url.trim().to_ascii_lowercase())
            .collect();

        for df in &dns_cfg.dns_filters {
            let url = df.url.trim();
            if url.is_empty() || !is_allowed_filter_url(url) {
                continue;
            }
            let id = if df.id.trim().is_empty() {
                format!("dns-{}", Uuid::new_v4().simple())
            } else {
                df.id.trim().to_string()
            };
            if seen_dns_ids.contains(&id.to_ascii_lowercase())
                || seen_dns_urls.contains(&url.to_ascii_lowercase())
            {
                continue;
            }
            seen_dns_ids.insert(id.to_ascii_lowercase());
            seen_dns_urls.insert(url.to_ascii_lowercase());
            settings.dns.dns_filters.push(DnsFilterList {
                id,
                name: if df.name.trim().is_empty() {
                    url.to_string()
                } else {
                    df.name.trim().to_string()
                },
                url: url.to_string(),
                enabled: df.enabled,
                builtin: url.to_ascii_lowercase().starts_with("builtin://"),
                rule_count: 0,
                last_updated: None,
            });
            summary.dns_filters_added += 1;
        }

        let mut seen_dns_rules: HashSet<String> = settings
            .dns
            .dns_user_rules
            .iter()
            .map(|r| r.trim().to_string())
            .collect();
        for rule_raw in &dns_cfg.dns_user_rules {
            let rule = rule_raw.trim();
            if rule.is_empty() || seen_dns_rules.contains(rule) {
                continue;
            }
            seen_dns_rules.insert(rule.to_string());
            settings.dns.dns_user_rules.push(rule.to_string());
            summary.dns_user_rules_added += 1;
        }

        if opts.include_dns_upstreams {
            let mut seen_srv_ids: HashSet<String> = settings
                .dns
                .servers
                .iter()
                .map(|s| s.id.to_ascii_lowercase())
                .collect();
            for up in &dns_cfg.upstreams {
                let p_lower = up.protocol.trim().to_ascii_lowercase();
                let (proto, normalized_ep) = match p_lower.as_str() {
                    "doh" => match validate_http_url(&up.endpoint, false) {
                        Ok(ep) => (DnsProtocol::Doh, ep),
                        Err(_) => {
                            summary.dns_upstreams_skipped += 1;
                            continue;
                        }
                    },
                    "dot" => match validate_dot_or_doq(&up.endpoint, "tls") {
                        Ok(ep) => (DnsProtocol::Dot, ep),
                        Err(_) => {
                            summary.dns_upstreams_skipped += 1;
                            continue;
                        }
                    },
                    "udp" => match validate_udp_addr(&up.endpoint, None) {
                        Ok(ep) => (DnsProtocol::Udp, ep),
                        Err(_) => {
                            summary.dns_upstreams_skipped += 1;
                            continue;
                        }
                    },
                    _ => {
                        summary.dns_upstreams_skipped += 1;
                        continue;
                    }
                };
                let id = if up.id.trim().is_empty() {
                    format!("custom-dns-{}", Uuid::new_v4().simple())
                } else {
                    up.id.trim().to_string()
                };
                if seen_srv_ids.contains(&id.to_ascii_lowercase()) {
                    continue;
                }
                seen_srv_ids.insert(id.to_ascii_lowercase());
                settings.dns.servers.push(DnsServerPreset {
                    id,
                    name: if up.name.trim().is_empty() {
                        normalized_ep.clone()
                    } else {
                        up.name.trim().to_string()
                    },
                    provider: "Imported".into(),
                    description: "跨端导入 DNS 上游".into(),
                    protocol: proto.clone(),
                    endpoint: normalized_ep,
                    bootstrap_ip: up.bootstrap_ip.clone(),
                    custom: true,
                    last_latency_ms: None,
                    allow_insecure_tls: if proto == DnsProtocol::Udp {
                        false
                    } else {
                        up.allow_insecure_tls
                    },
                });
                summary.dns_upstreams_added += 1;
            }
        }
    }

    if opts.include_stealth {
        if let Some(ref st) = cfg.stealth {
            let mut changed = false;
            if let Some(v) = st.enabled {
                settings.stealth.enabled = v;
                changed = true;
            }
            if let Some(v) = st.block_trackers {
                settings.stealth.block_trackers = v;
                changed = true;
            }
            if let Some(v) = st.strip_tracking_params {
                settings.stealth.strip_tracking_params = v;
                changed = true;
            }
            if let Some(v) = st.send_dnt {
                settings.stealth.send_dnt = v;
                changed = true;
            }
            if let Some(v) = st.hide_referer {
                settings.stealth.hide_referer = v;
                changed = true;
            }
            if let Some(v) = st.block_webrtc {
                settings.stealth.block_webrtc = v;
                changed = true;
            }
            summary.stealth_updated = changed;
        }
    }

    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_deep_link_with_all_fields() {
        let uri = "adgod://home?v=1&host=192.168.1.7&api=https%3A%2F%2F192.168.1.7%3A8443%2F&proto=doh&doh=https%3A%2F%2F192.168.1.7%3A8443%2Fdns-query&dot=tls%3A%2F%2F192.168.1.7%3A853&doq=quic%3A%2F%2F192.168.1.7%3A853&udp=192.168.1.7%3A5353&cid=desktop-win_01&name=My%20NAS%20Home&insecure=1&token=ro_tok_abc&sync=1&target=desktop";
        let p = parse_home_import_payload(uri).unwrap();
        assert_eq!(p.source_format, "deepLink");
        assert_eq!(p.protocol_version, 1);
        assert_eq!(p.host.as_deref(), Some("192.168.1.7"));
        assert_eq!(p.api_url.as_deref(), Some("https://192.168.1.7:8443"));
        assert_eq!(p.requested_protocol, "doh");
        assert_eq!(p.effective_protocol, DnsProtocol::Doh);
        assert!(p.protocol_fallback_reason.is_none());
        assert_eq!(p.doh_url.as_deref(), Some("https://192.168.1.7:8443/dns-query"));
        assert_eq!(p.dot_url.as_deref(), Some("tls://192.168.1.7:853"));
        assert_eq!(p.doq_url.as_deref(), Some("quic://192.168.1.7:853"));
        assert_eq!(p.udp_addr.as_deref(), Some("192.168.1.7:5353"));
        assert_eq!(p.client_id, "desktop-win_01");
        assert_eq!(p.name, "My NAS Home");
        assert!(p.allow_insecure_tls);
        assert!(p.has_token);
        assert_eq!(p.api_token.as_deref(), Some("ro_tok_abc"));
        assert!(p.sync_config);
        assert_eq!(p.target.as_deref(), Some("desktop"));
        assert_eq!(
            p.resolved_endpoint,
            "https://192.168.1.7:8443/dns-query/desktop-win_01"
        );
    }

    #[test]
    fn parses_minimal_deep_links_and_udp_variants() {
        let p1 = parse_home_import_payload("adgod://home?host=192.168.1.7").unwrap();
        assert_eq!(p1.effective_protocol, DnsProtocol::Udp);
        assert_eq!(p1.udp_addr.as_deref(), Some("192.168.1.7:53"));
        assert_eq!(p1.name, "AdGod Home");

        let p2 = parse_home_import_payload("adgod://home?api=http://192.168.1.8:3000/api/v1/info").unwrap();
        assert_eq!(p2.api_url.as_deref(), Some("http://192.168.1.8:3000"));
        assert_eq!(p2.host.as_deref(), Some("192.168.1.8"));
        assert_eq!(p2.udp_addr.as_deref(), Some("192.168.1.8:53"));

        let p3 = parse_home_import_payload("adgod://home?host=192.168.1.9&udp=5353").unwrap();
        assert_eq!(p3.udp_addr.as_deref(), Some("192.168.1.9:5353"));

        let p4 = parse_home_import_payload("adgod://home?udp=udp://192.168.1.10:5354").unwrap();
        assert_eq!(p4.udp_addr.as_deref(), Some("192.168.1.10:5354"));
        assert_eq!(p4.host.as_deref(), Some("192.168.1.10"));

        let p5 = parse_home_import_payload("adgod://home?udp=192.168.1.11:53").unwrap();
        assert_eq!(p5.udp_addr.as_deref(), Some("192.168.1.11:53"));
    }

    #[test]
    fn doq_falls_back_in_doh_dot_udp_order() {
        let p_doh = parse_home_import_payload(
            "adgod://home?proto=doq&doh=https://192.168.1.7:8443/dns-query&dot=tls://192.168.1.7:853&udp=192.168.1.7:53",
        )
        .unwrap();
        assert_eq!(p_doh.requested_protocol, "doq");
        assert_eq!(p_doh.effective_protocol, DnsProtocol::Doh);
        assert_eq!(
            p_doh.protocol_fallback_reason.as_deref(),
            Some("doq_unsupported_fallback_to_doh")
        );

        let p_dot = parse_home_import_payload(
            "adgod://home?proto=doq&dot=tls://192.168.1.7:853&udp=192.168.1.7:53",
        )
        .unwrap();
        assert_eq!(p_dot.effective_protocol, DnsProtocol::Dot);
        assert_eq!(
            p_dot.protocol_fallback_reason.as_deref(),
            Some("doq_unsupported_fallback_to_dot")
        );

        let p_udp = parse_home_import_payload(
            "adgod://home?proto=doq&udp=192.168.1.7:5353",
        )
        .unwrap();
        assert_eq!(p_udp.effective_protocol, DnsProtocol::Udp);
        assert_eq!(
            p_udp.protocol_fallback_reason.as_deref(),
            Some("doq_unsupported_fallback_to_udp")
        );
    }

    #[test]
    fn rejects_invalid_schemes_versions_client_ids_and_empty_inputs() {
        assert!(parse_home_import_payload("").is_err());
        assert!(parse_home_import_payload("javascript:alert(1)").is_err());
        assert!(parse_home_import_payload("file:///etc/passwd").is_err());
        assert!(parse_home_import_payload("https://192.168.1.7").is_err());
        assert!(parse_home_import_payload("adgod://other?host=192.168.1.7").is_err());
        assert!(parse_home_import_payload("adgod://home?v=2&host=192.168.1.7").is_err());
        assert!(parse_home_import_payload("adgod://home?v=1").is_err());
        assert!(parse_home_import_payload("adgod://home?host=192.168.1.7&proto=ftp").is_err());
        assert!(parse_home_import_payload("adgod://home?api=javascript:alert(1)").is_err());
        assert!(parse_home_import_payload("adgod://home?doh=file:///tmp/x").is_err());
        assert!(parse_home_import_payload("adgod://home?dot=https://192.168.1.7:853").is_err());
        assert!(parse_home_import_payload("adgod://home?doq=javascript:alert(1)").is_err());
        assert!(parse_home_import_payload("adgod://home?udp=http://192.168.1.7:53").is_err());
        assert!(parse_home_import_payload("adgod://home?host=192.168.1.7&cid=bad/id").is_err());
        let long_cid = "a".repeat(65);
        assert!(
            parse_home_import_payload(&format!("adgod://home?host=192.168.1.7&cid={long_cid}"))
                .is_err()
        );
    }

    #[test]
    fn parses_offline_profile_json_with_bom_and_validates_version() {
        let json = "\u{FEFF}{\"profileVersion\":1,\"type\":\"adgod-home-connect\",\"name\":\"Home NAS\",\"version\":\"1.0.1\",\"host\":\"192.168.1.20\",\"apiUrl\":\"http://192.168.1.20:3000\",\"preferredProtocol\":\"doq\",\"dnsAddresses\":{\"udp\":\"udp://192.168.1.20:53\",\"doh\":\"https://192.168.1.20:8443/dns-query\",\"dot\":\"tls://192.168.1.20:853\",\"doq\":\"quic://192.168.1.20:853\"},\"clientId\":\"desktop-win\",\"allowInsecureTls\":true,\"apiToken\":null,\"syncConfig\":true}";
        let p = parse_home_import_payload(json).unwrap();
        assert_eq!(p.source_format, "profileJson");
        assert_eq!(p.name, "Home NAS");
        assert_eq!(p.version.as_deref(), Some("1.0.1"));
        assert_eq!(p.effective_protocol, DnsProtocol::Doh);
        assert_eq!(
            p.protocol_fallback_reason.as_deref(),
            Some("doq_unsupported_fallback_to_doh")
        );
        assert!(!p.has_token);
        assert!(p.sync_config);

        let v2 = r#"{"profileVersion":2,"type":"adgod-home-connect","host":"192.168.1.20"}"#;
        assert!(parse_home_import_payload(v2).is_err());
        let schema_v1 = r#"{"schemaVersion":1,"allowlist":[]}"#;
        assert!(parse_home_import_payload(schema_v1).is_err());
    }

    #[test]
    fn doh_client_id_appends_once_and_never_duplicates() {
        assert_eq!(
            build_doh_endpoint_with_client_id("https://192.168.1.7:8443/dns-query", "desktop-win"),
            "https://192.168.1.7:8443/dns-query/desktop-win"
        );
        assert_eq!(
            build_doh_endpoint_with_client_id("https://192.168.1.7:8443/dns-query/", "desktop-win"),
            "https://192.168.1.7:8443/dns-query/desktop-win"
        );
        assert_eq!(
            build_doh_endpoint_with_client_id(
                "https://192.168.1.7:8443/dns-query/existing",
                "desktop-win"
            ),
            "https://192.168.1.7:8443/dns-query/existing"
        );
        assert_eq!(
            build_doh_endpoint_with_client_id("https://192.168.1.7:8443/dns-query", ""),
            "https://192.168.1.7:8443/dns-query"
        );
    }

    #[test]
    fn portable_config_v1_round_trips_merges_and_ignores_unknown_sections() {
        let mut src = AppSettings::default();
        src.ad_blocker.user_rules.push(UserRuleEntry {
            id: "r1".into(),
            rule: "||ads.test.example^".into(),
            enabled: true,
            comment: Some("net".into()),
        });
        src.ad_blocker.allowlist.push("Bank.Example.com".into());
        src.dns.dns_user_rules.push("||telemetry.home.local^".into());

        let exported = export_portable_config_v1(&src);
        let json = serde_json::to_string(&exported).unwrap();
        let parsed = parse_portable_config_v1(&json).unwrap();
        assert_eq!(parsed.schema_version, 1);
        assert_eq!(parsed.source_app.as_deref(), Some("desktop"));

        // Incoming config with unknown android/home sections, doq upstream, and cosmetic rule
        let incoming_raw = r#"{
            "schemaVersion": 1,
            "sourceApp": "home",
            "subscriptions": [
                {"id": "custom-sub-1", "name": "Extra", "url": "https://filters.example.com/list.txt", "category": "ads", "enabled": true}
            ],
            "userRules": [
                {"id": "u1", "rule": "||home-block.example^", "enabled": true, "comment": "home"},
                {"id": "u2", "rule": "example.com##.banner-ad", "enabled": true}
            ],
            "allowlist": ["safe.example.com", "bank.example.com"],
            "dns": {
                "upstreams": [
                    {"id": "home-doq", "name": "Home DoQ", "protocol": "doq", "endpoint": "quic://192.168.1.7:853"},
                    {"id": "home-dot", "name": "Home DoT", "protocol": "dot", "endpoint": "tls://192.168.1.7:853", "allowInsecureTls": true}
                ],
                "dnsFilters": [
                    {"id": "home-dns-1", "name": "Home Extra DNS", "url": "https://dns.example.com/block.txt", "enabled": true}
                ],
                "dnsUserRules": ["||dns-only.example^", "||telemetry.home.local^"]
            },
            "stealth": {"enabled": false, "blockWebrtc": false},
            "android": {"vpnMode": "local"},
            "home": {"rewrites": [{"domain": "nas.lan", "answer": "192.168.1.7"}]}
        }"#;
        let incoming = parse_portable_config_v1(incoming_raw).unwrap();

        // Home sync mode: skips subscriptions, cosmetic rules, DNS upstreams, and stealth
        let mut home_target = AppSettings::default();
        home_target.dns.dns_user_rules.push("||telemetry.home.local^".into());
        let s1 = apply_portable_config_v1(
            &mut home_target,
            &incoming,
            PortableImportOptions::for_home_sync(),
        );
        assert_eq!(s1.subscriptions_added, 0);
        assert_eq!(s1.user_rules_added, 1);
        assert!(home_target
            .ad_blocker
            .user_rules
            .iter()
            .all(|r| !is_cosmetic_rule(&r.rule)));
        assert_eq!(s1.allowlist_added, 2);
        assert_eq!(s1.dns_filters_added, 1);
        assert_eq!(s1.dns_user_rules_added, 1);
        assert_eq!(s1.dns_upstreams_added, 0);
        assert!(!s1.stealth_updated);

        // Full merge mode: includes subscriptions, cosmetic rules, DoT upstream (skips DoQ), and stealth
        let mut full_target = AppSettings::default();
        let s2 = apply_portable_config_v1(
            &mut full_target,
            &incoming,
            PortableImportOptions::full_merge(),
        );
        assert_eq!(s2.subscriptions_added, 1);
        assert_eq!(s2.user_rules_added, 2);
        assert_eq!(s2.dns_upstreams_added, 1);
        assert_eq!(s2.dns_upstreams_skipped, 1);
        assert!(s2.stealth_updated);
        assert!(!full_target.stealth.enabled);
        assert!(!full_target.stealth.block_webrtc);
    }
}
