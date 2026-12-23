use crate::config::models::{ProxyGroup, ProxyNode};
use base64::Engine as _;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tokio::task::JoinSet;
use uuid::Uuid;

pub struct ParsedSubscription {
    pub nodes: Vec<ProxyNode>,
    pub groups: Vec<ProxyGroup>,
    pub rules: Vec<String>,
    pub format_label: String,
    pub skipped_count: usize,
    pub provider_urls: Vec<(String, String)>,
    pub raw_groups: Vec<Map<String, Value>>,
}

#[derive(Debug, Clone, Default)]
pub struct SubscriptionUsage {
    pub upload: Option<u64>,
    pub download: Option<u64>,
    pub total: Option<u64>,
    pub expire: Option<i64>,
}

pub fn parse_subscription_userinfo(header_val: &str) -> SubscriptionUsage {
    let mut usage = SubscriptionUsage::default();
    for part in header_val.split(';') {
        let mut kv = part.trim().splitn(2, '=');
        let key = kv.next().unwrap_or("").trim().to_ascii_lowercase();
        let val = kv.next().unwrap_or("").trim();
        match key.as_str() {
            "upload" => usage.upload = val.parse::<u64>().ok(),
            "download" => usage.download = val.parse::<u64>().ok(),
            "total" => usage.total = val.parse::<u64>().ok(),
            "expire" => usage.expire = val.parse::<i64>().ok(),
            _ => {}
        }
    }
    usage
}

pub fn infer_region(name: &str) -> String {
    let upper = name.to_ascii_uppercase();
    let rules: &[(&str, &[&str], &[&str])] = &[
        ("HK", &["🇭🇰", "香港", "港"], &["HK", "HONG KONG", "HONGKONG"]),
        ("TW", &["🇹🇼", "台湾", "台灣", "台北", "台"], &["TW", "TAIWAN", "TAIPEI"]),
        ("JP", &["🇯🇵", "日本", "东京", "大阪", "日"], &["JP", "JAPAN", "TOKYO", "OSAKA"]),
        ("SG", &["🇸🇬", "新加坡", "狮城", "新"], &["SG", "SINGAPORE"]),
        (
            "US",
            &["🇺🇸", "美国", "洛杉矶", "硅谷", "圣何塞", "纽约", "美"],
            &["US", "USA", "UNITED STATES", "LOS ANGELES", "SAN JOSE", "SEATTLE"],
        ),
        ("KR", &["🇰🇷", "韩国", "首尔", "韩"], &["KR", "KOREA", "SEOUL"]),
        ("UK", &["🇬🇧", "英国", "伦敦", "英"], &["UK", "GB", "UNITED KINGDOM", "LONDON"]),
        ("DE", &["🇩🇪", "德国", "法兰克福", "德"], &["DE", "GERMANY", "FRANKFURT"]),
        ("FR", &["🇫🇷", "法国", "巴黎", "法"], &["FR", "FRANCE", "PARIS"]),
        ("NL", &["🇳🇱", "荷兰", "阿姆斯特丹"], &["NL", "NETHERLANDS", "AMSTERDAM"]),
        ("CA", &["🇨🇦", "加拿大", "多伦多", "温哥华"], &["CA", "CANADA", "TORONTO"]),
        ("AU", &["🇦🇺", "澳大利亚", "澳洲", "悉尼"], &["AU", "AUSTRALIA", "SYDNEY"]),
        ("IN", &["🇮🇳", "印度", "孟买"], &["IN", "INDIA", "MUMBAI"]),
        ("TR", &["🇹🇷", "土耳其", "伊斯坦布尔"], &["TR", "TURKEY"]),
        ("RU", &["🇷🇺", "俄罗斯", "莫斯科"], &["RU", "RUSSIA", "MOSCOW"]),
    ];

    for (code, local_keys, _) in rules {
        for key in *local_keys {
            if key.chars().count() >= 2 && name.contains(key) {
                return (*code).to_string();
            }
            if key.chars().any(|c| (c as u32) >= 0x1F1E6) && name.contains(key) {
                return (*code).to_string();
            }
        }
    }

    let tokens: Vec<&str> = upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    for (code, _, ascii_keys) in rules {
        for key in *ascii_keys {
            if key.contains(' ') {
                if upper.contains(key) {
                    return (*code).to_string();
                }
            } else if tokens.iter().any(|t| *t == *key) {
                return (*code).to_string();
            }
        }
    }

    for (code, local_keys, _) in rules {
        for key in *local_keys {
            if key.chars().count() == 1 && name.contains(key) {
                return (*code).to_string();
            }
        }
    }

    "OTHER".to_string()
}

pub fn decode_base64_tolerant(input: &str) -> Option<String> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() {
        return None;
    }
    let engines = [
        base64::engine::general_purpose::STANDARD,
        base64::engine::general_purpose::STANDARD_NO_PAD,
        base64::engine::general_purpose::URL_SAFE,
        base64::engine::general_purpose::URL_SAFE_NO_PAD,
    ];
    for engine in &engines {
        if let Ok(bytes) = engine.decode(cleaned.as_bytes()) {
            if let Ok(s) = String::from_utf8(bytes) {
                return Some(s);
            }
        }
    }
    let rem = cleaned.len() % 4;
    if rem != 0 {
        let padded = format!("{cleaned}{}", "=".repeat(4 - rem));
        for engine in &[
            base64::engine::general_purpose::STANDARD,
            base64::engine::general_purpose::URL_SAFE,
        ] {
            if let Ok(bytes) = engine.decode(padded.as_bytes()) {
                if let Ok(s) = String::from_utf8(bytes) {
                    return Some(s);
                }
            }
        }
    }
    None
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn normalize_protocol(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ss" | "shadowsocks" => "ss".into(),
        "ssr" | "shadowsocksr" => "ssr".into(),
        "vmess" => "vmess".into(),
        "vless" => "vless".into(),
        "trojan" | "trojan-go" => "trojan".into(),
        "hysteria" | "hy" => "hysteria".into(),
        "hysteria2" | "hy2" => "hysteria2".into(),
        "tuic" => "tuic".into(),
        "wireguard" | "wg" => "wireguard".into(),
        "anytls" => "anytls".into(),
        "snell" => "snell".into(),
        "socks5" | "socks5h" | "socks" => "socks5".into(),
        "https" => "https".into(),
        "http" => "http".into(),
        "ssh" => "ssh".into(),
        "juicity" => "juicity".into(),
        "mieru" => "mieru".into(),
        other => other.into(),
    }
}

fn value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        }
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn extract_first_port(raw: &Value) -> Option<u16> {
    if let Some(n) = raw.as_u64() {
        if (1..=65535).contains(&n) {
            return Some(n as u16);
        }
    }
    if let Some(s) = raw.as_str() {
        return first_port_from_str(s);
    }
    None
}

fn first_port_from_str(s: &str) -> Option<u16> {
    for tok in s.split(|c: char| matches!(c, ',' | '/' | '-' | ';' | ' ')) {
        let t = tok.trim();
        if let Ok(p) = t.parse::<u16>() {
            if p > 0 {
                return Some(p);
            }
        }
    }
    None
}

fn looks_like_structured_sub(s: &str) -> bool {
    let t = s.trim();
    t.contains("://")
        || t.contains("proxies:")
        || t.contains("proxy-providers:")
        || t.contains("\"outbounds\"")
        || t.contains("\"servers\"")
        || t.contains("\"proxies\"")
}

fn pre_decode_base64_layers(input: &str) -> (String, bool) {
    let mut current = input.trim().trim_start_matches('\u{feff}').to_string();
    let mut decoded_any = false;
    for _ in 0..2 {
        let t = current.trim();
        if t.is_empty()
            || t.starts_with('{')
            || t.starts_with('[')
            || t.contains("proxies:")
            || t.contains("proxy-providers:")
            || t.contains("://")
        {
            break;
        }
        // Only try decoding if input looks plausibly base64 (no spaces/colons/commas inside)
        let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
        if compact.len() < 12
            || !compact
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_'))
        {
            break;
        }
        if let Some(dec) = decode_base64_tolerant(t) {
            let dt = dec.trim().trim_start_matches('\u{feff}').to_string();
            if looks_like_structured_sub(&dt) {
                current = dt;
                decoded_any = true;
                break;
            }
            // Allow one more pass for double-encoded base64
            let dcompact: String = dt.chars().filter(|c| !c.is_whitespace()).collect();
            if !dcompact.is_empty()
                && dcompact
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_'))
            {
                current = dt;
                decoded_any = true;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    (current, decoded_any)
}

pub fn deduplicate_node_names(nodes: &mut [ProxyNode]) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for node in nodes.iter_mut() {
        let base = node.name.trim().to_string();
        let next_count = seen.get(&base).copied().unwrap_or(0) + 1;
        seen.insert(base.clone(), next_count);
        if next_count > 1 {
            let mut n = next_count;
            let mut candidate = format!("{base} ({n})");
            while seen.contains_key(&candidate) {
                n += 1;
                candidate = format!("{base} ({n})");
            }
            seen.insert(base, n);
            seen.insert(candidate.clone(), 1);
            node.name = candidate.clone();
            if let Some(Value::Object(ref mut map)) = node.raw_clash_config {
                map.insert("name".into(), Value::String(candidate));
            }
        } else {
            node.name = base;
        }
    }
}

pub fn resolve_proxy_groups(
    raw_groups: &[Map<String, Value>],
    nodes: &[ProxyNode],
    provider_node_map: &HashMap<String, Vec<String>>,
    subscription_id: Option<&str>,
) -> Vec<ProxyGroup> {
    let all_node_names: Vec<String> = nodes.iter().map(|n| n.name.clone()).collect();
    let mut groups = Vec::new();

    for obj in raw_groups {
        let g_name = obj
            .get("name")
            .and_then(value_to_string)
            .unwrap_or_default();
        if g_name.is_empty() {
            continue;
        }
        let g_type = obj
            .get("type")
            .and_then(value_to_string)
            .unwrap_or_else(|| "select".into())
            .to_ascii_lowercase();

        let mut members: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let push_unique = |name: String, out: &mut Vec<String>, set: &mut HashSet<String>| {
            if !name.is_empty() && set.insert(name.clone()) {
                out.push(name);
            }
        };

        // Explicit proxies
        if let Some(arr) = obj.get("proxies").and_then(|v| v.as_array()) {
            for x in arr {
                if let Some(s) = value_to_string(x) {
                    push_unique(s, &mut members, &mut seen);
                }
            }
        }

        // Dynamic candidate pool from `use` providers and `include-all` / `include-all-proxies`
        let mut dynamic_candidates: Vec<String> = Vec::new();
        if let Some(uses) = obj.get("use").and_then(|v| v.as_array()) {
            for u in uses {
                if let Some(pname) = value_to_string(u) {
                    if let Some(pnodes) = provider_node_map.get(&pname) {
                        dynamic_candidates.extend(pnodes.iter().cloned());
                    }
                }
            }
        }
        let include_all = obj
            .get("include-all")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            || obj
                .get("include-all-proxies")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
        if include_all {
            dynamic_candidates.extend(all_node_names.iter().cloned());
        }

        if !dynamic_candidates.is_empty() {
            let filter_re = obj
                .get("filter")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .and_then(|pat| Regex::new(pat).ok());
            let exclude_re = obj
                .get("exclude-filter")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .and_then(|pat| Regex::new(pat).ok());

            for cand in dynamic_candidates {
                if let Some(ref re) = filter_re {
                    if !re.is_match(&cand) {
                        continue;
                    }
                }
                if let Some(ref ere) = exclude_re {
                    if ere.is_match(&cand) {
                        continue;
                    }
                }
                push_unique(cand, &mut members, &mut seen);
            }
        }

        if members.is_empty() {
            continue;
        }
        let selected = members.first().cloned().unwrap_or_default();
        groups.push(ProxyGroup {
            name: g_name,
            group_type: g_type,
            selected,
            all: members,
            subscription_id: subscription_id.map(String::from),
        });
    }

    if groups.is_empty() && !all_node_names.is_empty() {
        let selected = all_node_names.first().cloned().unwrap_or_default();
        groups.push(ProxyGroup {
            name: "🚀 节点选择".into(),
            group_type: "select".into(),
            selected,
            all: all_node_names,
            subscription_id: subscription_id.map(String::from),
        });
    }

    groups
}

pub fn parse_subscription_content(
    content: &str,
    subscription_id: Option<&str>,
) -> Result<ParsedSubscription, String> {
    let trimmed = content.trim().trim_start_matches('\u{feff}');
    if trimmed.is_empty() {
        return Err("订阅内容为空".into());
    }

    // 0. Pre-decode up to 2 Base64 layers BEFORE format detection
    let (decoded_text, was_b64) = pre_decode_base64_layers(trimmed);
    let body = decoded_text.trim();

    // 1. JSON formats (Sing-box, SIP008, Clash JSON)
    if body.starts_with('{') || body.starts_with('[') {
        if let Ok(json_val) = serde_json::from_str::<Value>(body) {
            if let Some(res) = parse_json_subscription(&json_val, subscription_id, was_b64) {
                return Ok(res);
            }
        }
    }

    // 2. Clash / Mihomo YAML format (full parse with YAML anchor/merge expansion)
    if let Ok(mut yaml_val) = serde_yaml::from_str::<serde_yaml::Value>(body) {
        let _ = yaml_val.apply_merge();
        if let Some(root) = yaml_val.as_mapping() {
            let proxies_key = serde_yaml::Value::String("proxies".into());
            let providers_key = serde_yaml::Value::String("proxy-providers".into());
            let has_proxies = root.get(&proxies_key).and_then(|v| v.as_sequence()).is_some();
            let has_providers = root.get(&providers_key).and_then(|v| v.as_mapping()).is_some();
            if has_proxies || has_providers {
                let mut parsed = parse_clash_yaml(root, subscription_id)?;
                if was_b64 {
                    parsed.format_label = format!("Base64 {}", parsed.format_label);
                }
                return Ok(parsed);
            }
        }
    }

    // 3. Tolerant Clash YAML fallback (when full file has duplicate keys or minor glitches)
    if body.contains("\nproxies:")
        || body.starts_with("proxies:")
        || body.contains("\nproxy-providers:")
        || body.starts_with("proxy-providers:")
    {
        if let Ok(mut parsed) = parse_clash_yaml_tolerant(body, subscription_id) {
            if !parsed.nodes.is_empty() || !parsed.provider_urls.is_empty() {
                if was_b64 {
                    parsed.format_label = format!("Base64 {} (容错)", parsed.format_label);
                } else {
                    parsed.format_label = format!("{} (容错)", parsed.format_label);
                }
                return Ok(parsed);
            }
        }
    }

    // 4. URI list / mixed lines / Surge / Quantumult X / standalone Base64 chunks
    let mut nodes = Vec::new();
    let mut skipped_count = 0usize;
    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if let Some(node) = parse_any_node_line(line, subscription_id) {
            nodes.push(node);
        } else if !line.contains("://") && line.len() >= 16 {
            if let Some(chunk) = decode_base64_tolerant(line) {
                if chunk.contains("://") {
                    for sub_line in chunk.lines() {
                        let sl = sub_line.trim();
                        if sl.is_empty() || sl.starts_with('#') {
                            continue;
                        }
                        if let Some(n) = parse_any_node_line(sl, subscription_id) {
                            nodes.push(n);
                        } else {
                            skipped_count += 1;
                        }
                    }
                    continue;
                }
            }
            skipped_count += 1;
        } else {
            skipped_count += 1;
        }
    }

    if nodes.is_empty() {
        return Err("未解析到任何有效代理节点（支持 Clash YAML / proxy-providers / Sing-box JSON / SIP008 / Base64 或明文 VMess·VLESS·Trojan·SS·SSR·Hysteria/HY2·TUIC·WireGuard·AnyTLS·SOCKS5·HTTP 链接）".into());
    }

    deduplicate_node_names(&mut nodes);
    let all_names: Vec<String> = nodes.iter().map(|n| n.name.clone()).collect();
    let default_selected = all_names.first().cloned().unwrap_or_default();
    let groups = vec![ProxyGroup {
        name: "🚀 节点选择".into(),
        group_type: "select".into(),
        selected: default_selected,
        all: all_names,
        subscription_id: subscription_id.map(String::from),
    }];

    Ok(ParsedSubscription {
        nodes,
        groups,
        rules: vec![],
        format_label: if was_b64 {
            "Base64 URI".into()
        } else {
            "URI 列表".into()
        },
        skipped_count,
        provider_urls: vec![],
        raw_groups: vec![],
    })
}

fn parse_any_node_line(line: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let trimmed = line.trim();
    if trimmed.contains("://") {
        if let Some(n) = parse_share_uri(trimmed, subscription_id) {
            return Some(n);
        }
    }
    // Inline Clash flow object: "- { name: ..., type: ..., server: ..., port: ... }" or "{ ... }"
    let flow_candidate = trimmed
        .strip_prefix('-')
        .map(str::trim)
        .unwrap_or(trimmed);
    if flow_candidate.starts_with('{')
        && flow_candidate.ends_with('}')
        && flow_candidate.contains("server")
        && flow_candidate.contains("type")
    {
        if let Ok(yv) = serde_yaml::from_str::<serde_yaml::Value>(flow_candidate) {
            if let Ok(jv) = serde_json::to_value(yv) {
                if let Some(obj) = jv.as_object() {
                    return parse_clash_node_object(obj, subscription_id);
                }
            }
        }
    }
    // Surge single-line proxy format: "Name = ss, host, port, ..."
    if let Some(n) = parse_surge_line(trimmed, subscription_id) {
        return Some(n);
    }
    // Quantumult X single-line proxy format: "shadowsocks=host:port, method=..., password=..., tag=..."
    if let Some(n) = parse_quanx_line(trimmed, subscription_id) {
        return Some(n);
    }
    None
}

fn parse_json_subscription(
    val: &Value,
    subscription_id: Option<&str>,
    was_b64: bool,
) -> Option<ParsedSubscription> {
    // A. Sing-box JSON (`outbounds` array)
    if let Some(outbounds) = val.get("outbounds").and_then(|v| v.as_array()) {
        let mut nodes = Vec::new();
        let mut raw_groups = Vec::new();
        let mut skipped = 0usize;

        for ob in outbounds {
            let Some(obj) = ob.as_object() else {
                continue;
            };
            let otype = obj
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let tag = obj
                .get("tag")
                .and_then(value_to_string)
                .unwrap_or_default();
            if tag.is_empty() {
                continue;
            }
            match otype.as_str() {
                "direct" | "block" | "dns" => continue,
                "selector" | "urltest" => {
                    let members: Vec<Value> = obj
                        .get("outbounds")
                        .and_then(|v| v.as_array())
                        .cloned()
                        .unwrap_or_default();
                    if !members.is_empty() {
                        let mut g = Map::new();
                        g.insert("name".into(), Value::String(tag));
                        g.insert(
                            "type".into(),
                            Value::String(if otype == "urltest" { "url-test" } else { "select" }.into()),
                        );
                        g.insert("proxies".into(), Value::Array(members));
                        raw_groups.push(g);
                    }
                }
                _ => {
                    if let Some(node) = parse_singbox_outbound(obj, &tag, &otype, subscription_id) {
                        nodes.push(node);
                    } else {
                        skipped += 1;
                    }
                }
            }
        }

        if !nodes.is_empty() {
            deduplicate_node_names(&mut nodes);
            let groups = resolve_proxy_groups(&raw_groups, &nodes, &HashMap::new(), subscription_id);
            return Some(ParsedSubscription {
                nodes,
                groups,
                rules: vec![],
                format_label: if was_b64 {
                    "Base64 Sing-box JSON".into()
                } else {
                    "Sing-box JSON".into()
                },
                skipped_count: skipped,
                provider_urls: vec![],
                raw_groups,
            });
        }
    }

    // B. Clash JSON (`proxies` array)
    if let Some(proxies_arr) = val.get("proxies").and_then(|v| v.as_array()) {
        let mut nodes = Vec::new();
        let mut skipped = 0usize;
        for item in proxies_arr {
            if let Some(obj) = item.as_object() {
                if let Some(n) = parse_clash_node_object(obj, subscription_id) {
                    nodes.push(n);
                } else {
                    skipped += 1;
                }
            }
        }
        if !nodes.is_empty() {
            deduplicate_node_names(&mut nodes);
            let mut raw_groups = Vec::new();
            if let Some(gs) = val.get("proxy-groups").and_then(|v| v.as_array()) {
                for g in gs {
                    if let Some(obj) = g.as_object() {
                        raw_groups.push(obj.clone());
                    }
                }
            }
            let groups = resolve_proxy_groups(&raw_groups, &nodes, &HashMap::new(), subscription_id);
            let rules = val
                .get("rules")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|r| r.as_str().map(String::from)).collect())
                .unwrap_or_default();
            return Some(ParsedSubscription {
                nodes,
                groups,
                rules,
                format_label: if was_b64 { "Base64 Clash JSON".into() } else { "Clash JSON".into() },
                skipped_count: skipped,
                provider_urls: vec![],
                raw_groups,
            });
        }
    }

    // C. SIP008 Shadowsocks JSON (`servers` array or top-level array)
    let servers_opt = val
        .get("servers")
        .and_then(|v| v.as_array())
        .or_else(|| val.as_array());
    if let Some(servers) = servers_opt {
        let mut nodes = Vec::new();
        for s in servers {
            let Some(obj) = s.as_object() else {
                continue;
            };
            let server = obj
                .get("server")
                .and_then(value_to_string)
                .unwrap_or_default();
            let port = obj
                .get("server_port")
                .or_else(|| obj.get("port"))
                .and_then(extract_first_port)
                .unwrap_or(0);
            let password = obj
                .get("password")
                .and_then(value_to_string)
                .unwrap_or_default();
            let method = obj
                .get("method")
                .and_then(value_to_string)
                .unwrap_or_else(|| "aes-256-gcm".into());
            if server.is_empty() || port == 0 || password.is_empty() {
                continue;
            }
            let name = obj
                .get("remarks")
                .or_else(|| obj.get("name"))
                .and_then(value_to_string)
                .unwrap_or_else(|| format!("{server}:{port}"));
            let mut clash = json!({
                "name": name,
                "type": "ss",
                "server": server,
                "port": port,
                "cipher": method,
                "password": password,
                "udp": true
            });
            if let Some(plugin) = obj.get("plugin").and_then(value_to_string) {
                if let Some(m) = clash.as_object_mut() {
                    m.insert("plugin".into(), Value::String(plugin));
                }
            }
            nodes.push(ProxyNode {
                id: format!("node-{}", Uuid::new_v4().simple()),
                subscription_id: subscription_id.map(String::from),
                region: infer_region(&name),
                name,
                protocol: "ss".into(),
                server,
                port,
                username: Some(method),
                password: Some(password),
                raw_clash_config: Some(clash),
                latency_ms: None,
                last_error: None,
            });
        }
        if !nodes.is_empty() {
            deduplicate_node_names(&mut nodes);
            let all_names: Vec<String> = nodes.iter().map(|n| n.name.clone()).collect();
            let selected = all_names.first().cloned().unwrap_or_default();
            return Some(ParsedSubscription {
                nodes,
                groups: vec![ProxyGroup {
                    name: "🚀 节点选择".into(),
                    group_type: "select".into(),
                    selected,
                    all: all_names,
                    subscription_id: subscription_id.map(String::from),
                }],
                rules: vec![],
                format_label: if was_b64 { "Base64 SIP008 JSON".into() } else { "SIP008 JSON".into() },
                skipped_count: 0,
                provider_urls: vec![],
                raw_groups: vec![],
            });
        }
    }

    None
}

fn parse_singbox_outbound(
    obj: &Map<String, Value>,
    tag: &str,
    otype: &str,
    subscription_id: Option<&str>,
) -> Option<ProxyNode> {
    let proto = normalize_protocol(otype);
    if !matches!(
        proto.as_str(),
        "ss" | "vmess" | "vless" | "trojan" | "hysteria" | "hysteria2" | "tuic" | "socks5" | "http" | "wireguard" | "anytls" | "ssh"
    ) {
        return None;
    }
    let server = obj
        .get("server")
        .or_else(|| {
            obj.get("peers")
                .and_then(|p| p.as_array())
                .and_then(|a| a.first())
                .and_then(|p| p.get("server"))
        })
        .and_then(value_to_string)?;

    let mut ports_str: Option<String> = None;
    let port = obj
        .get("server_port")
        .or_else(|| obj.get("port"))
        .and_then(extract_first_port)
        .or_else(|| {
            obj.get("server_ports")
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    let parts: Vec<String> = arr.iter().filter_map(value_to_string).collect();
                    if !parts.is_empty() {
                        ports_str = Some(parts.join(",").replace(':', "-"));
                    }
                    parts.first().and_then(|s| first_port_from_str(&s.replace(':', "-")))
                })
        })
        .or_else(|| {
            obj.get("peers")
                .and_then(|p| p.as_array())
                .and_then(|a| a.first())
                .and_then(|p| p.get("server_port").or_else(|| p.get("port")))
                .and_then(extract_first_port)
        })?;

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(tag.to_string()));
    clash.insert("type".into(), Value::String(proto.clone()));
    clash.insert("server".into(), Value::String(server.clone()));
    clash.insert("port".into(), json!(port));
    clash.insert("udp".into(), Value::Bool(true));
    if let Some(ps) = ports_str {
        clash.insert("ports".into(), Value::String(ps));
    }

    let uuid = obj.get("uuid").and_then(value_to_string);
    let password = obj.get("password").and_then(value_to_string);
    let method = obj.get("method").and_then(value_to_string);
    let username = obj.get("username").and_then(value_to_string);

    if let Some(ref u) = uuid {
        clash.insert("uuid".into(), Value::String(u.clone()));
    }
    if let Some(ref p) = password {
        clash.insert("password".into(), Value::String(p.clone()));
    }
    if let Some(ref m) = method {
        clash.insert("cipher".into(), Value::String(m.clone()));
    }
    if let Some(ref un) = username {
        clash.insert("username".into(), Value::String(un.clone()));
    }
    if let Some(tls) = obj.get("tls").and_then(|v| v.as_object()) {
        if tls.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false) {
            clash.insert("tls".into(), Value::Bool(true));
            if let Some(sni) = tls.get("server_name").and_then(value_to_string) {
                clash.insert("servername".into(), Value::String(sni));
            }
            if tls.get("insecure").and_then(|v| v.as_bool()).unwrap_or(false) {
                clash.insert("skip-cert-verify".into(), Value::Bool(true));
            }
            if let Some(reality) = tls.get("reality").and_then(|v| v.as_object()) {
                if reality.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false) {
                    let pbk = reality.get("public_key").and_then(value_to_string).unwrap_or_default();
                    let sid = reality.get("short_id").and_then(value_to_string).unwrap_or_default();
                    clash.insert("reality-opts".into(), json!({ "public-key": pbk, "short-id": sid }));
                }
            }
        }
    }
    if let Some(tr) = obj.get("transport").and_then(|v| v.as_object()) {
        if let Some(ttype) = tr.get("type").and_then(value_to_string) {
            clash.insert("network".into(), Value::String(ttype.clone()));
            if ttype == "ws" {
                let mut ws = Map::new();
                ws.insert(
                    "path".into(),
                    Value::String(tr.get("path").and_then(value_to_string).unwrap_or_else(|| "/".into())),
                );
                if let Some(hdrs) = tr.get("headers") {
                    ws.insert("headers".into(), hdrs.clone());
                }
                clash.insert("ws-opts".into(), Value::Object(ws));
            } else if ttype == "grpc" {
                if let Some(sn) = tr.get("service_name").and_then(value_to_string) {
                    clash.insert("grpc-opts".into(), json!({ "grpc-service-name": sn }));
                }
            }
        }
    }

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(tag),
        name: tag.to_string(),
        protocol: proto,
        server,
        port,
        username: uuid.or(method).or(username),
        password,
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_clash_node_object(
    obj: &Map<String, Value>,
    subscription_id: Option<&str>,
) -> Option<ProxyNode> {
    let raw_proto = obj.get("type").and_then(value_to_string)?;
    let proto = normalize_protocol(&raw_proto);
    let server = obj
        .get("server")
        .or_else(|| {
            obj.get("peers")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|p| p.get("server"))
        })
        .and_then(value_to_string)?;
    let port = obj
        .get("port")
        .and_then(extract_first_port)
        .or_else(|| obj.get("ports").and_then(extract_first_port))
        .or_else(|| {
            obj.get("peers")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|p| p.get("port"))
                .and_then(extract_first_port)
        })?;
    if proto.is_empty() || server.is_empty() || port == 0 {
        return None;
    }

    let name = obj
        .get("name")
        .and_then(value_to_string)
        .unwrap_or_else(|| format!("{server}:{port}"));
    let username = obj
        .get("username")
        .or_else(|| obj.get("uuid"))
        .or_else(|| obj.get("cipher"))
        .and_then(value_to_string);
    let password = obj
        .get("password")
        .or_else(|| obj.get("auth-str"))
        .or_else(|| obj.get("auth_str"))
        .or_else(|| obj.get("token"))
        .and_then(value_to_string);

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: proto,
        server,
        port,
        username,
        password,
        raw_clash_config: Some(Value::Object(obj.clone())),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_clash_yaml(
    root: &serde_yaml::Mapping,
    subscription_id: Option<&str>,
) -> Result<ParsedSubscription, String> {
    let mut nodes = Vec::new();
    let mut skipped_count = 0usize;
    let proxies_key = serde_yaml::Value::String("proxies".into());
    if let Some(proxies_seq) = root.get(&proxies_key).and_then(|v| v.as_sequence()) {
        for item in proxies_seq {
            let Ok(json_val) = serde_json::to_value(item) else {
                skipped_count += 1;
                continue;
            };
            let Some(obj) = json_val.as_object() else {
                skipped_count += 1;
                continue;
            };
            if let Some(node) = parse_clash_node_object(obj, subscription_id) {
                nodes.push(node);
            } else {
                skipped_count += 1;
            }
        }
    }

    deduplicate_node_names(&mut nodes);

    // Extract HTTP(S) proxy-providers URLs
    let mut provider_urls = Vec::new();
    let providers_key = serde_yaml::Value::String("proxy-providers".into());
    if let Some(pmap) = root.get(&providers_key).and_then(|v| v.as_mapping()) {
        for (k, v) in pmap {
            let pname = match serde_json::to_value(k).ok().as_ref().and_then(value_to_string) {
                Some(s) => s,
                None => continue,
            };
            if let Ok(jv) = serde_json::to_value(v) {
                if let Some(url) = jv
                    .get("url")
                    .and_then(|u| u.as_str())
                    .map(str::trim)
                    .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
                {
                    provider_urls.push((pname, url.to_string()));
                }
            }
        }
    }

    if nodes.is_empty() && provider_urls.is_empty() {
        return Err("Clash YAML 中未包含有效 proxies 节点或 proxy-providers 订阅源".into());
    }

    let mut raw_groups = Vec::new();
    let groups_key = serde_yaml::Value::String("proxy-groups".into());
    if let Some(gs) = root.get(&groups_key).and_then(|v| v.as_sequence()) {
        for g in gs {
            if let Ok(jv) = serde_json::to_value(g) {
                if let Some(obj) = jv.as_object() {
                    raw_groups.push(obj.clone());
                }
            }
        }
    }

    let groups = resolve_proxy_groups(&raw_groups, &nodes, &HashMap::new(), subscription_id);

    let rules_key = serde_yaml::Value::String("rules".into());
    let rules = root
        .get(&rules_key)
        .and_then(|v| v.as_sequence())
        .map(|seq| {
            seq.iter()
                .filter_map(|r| r.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let format_label = if !provider_urls.is_empty() {
        format!("Clash YAML (+{} Providers)", provider_urls.len())
    } else {
        "Clash YAML".into()
    };

    Ok(ParsedSubscription {
        nodes,
        groups,
        rules,
        format_label,
        skipped_count,
        provider_urls,
        raw_groups,
    })
}

fn extract_top_level_yaml_section(content: &str, key_name: &str) -> Option<String> {
    let target = format!("{key_name}:");
    let lines: Vec<&str> = content.lines().collect();
    let start_idx = lines.iter().position(|l| {
        let trimmed = l.trim_start();
        !l.starts_with(' ') && !l.starts_with('\t') && trimmed.starts_with(&target)
    })?;
    let mut out = vec![lines[start_idx]];
    for line in &lines[start_idx + 1..] {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            out.push(*line);
            continue;
        }
        // A non-indented non-list line starts a new top-level key
        if !line.starts_with(' ') && !line.starts_with('\t') && !trimmed.starts_with('-') {
            break;
        }
        out.push(*line);
    }
    Some(out.join("\n"))
}

fn split_yaml_list_items(section: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut item_indent: Option<usize> = None;

    let mut lines = section.lines();
    let _header = lines.next();

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        let is_dash = trimmed.starts_with("- ") || trimmed == "-";
        if is_dash {
            match item_indent {
                None => {
                    item_indent = Some(indent);
                    current.push(line.to_string());
                }
                Some(base) if indent <= base => {
                    if !current.is_empty() {
                        items.push(current.join("\n"));
                        current.clear();
                    }
                    item_indent = Some(indent);
                    current.push(line.to_string());
                }
                Some(_) => {
                    current.push(line.to_string());
                }
            }
        } else if !current.is_empty() {
            current.push(line.to_string());
        }
    }
    if !current.is_empty() {
        items.push(current.join("\n"));
    }
    items
}

fn dedup_yaml_item_keys(item: &str) -> String {
    let mut seen_keys = HashSet::new();
    let mut out = Vec::new();
    let lines: Vec<&str> = item.lines().collect();
    for (idx, line) in lines.iter().enumerate() {
        let content = if idx == 0 {
            line.trim_start().strip_prefix('-').unwrap_or(line).trim_start()
        } else {
            line.trim_start()
        };
        let indent = line.len() - line.trim_start().len();
        if (idx == 0 || indent <= 4) && content.contains(':') && !content.starts_with('{') {
            if let Some((k, _)) = content.split_once(':') {
                let key = k.trim().to_string();
                if !key.is_empty() && !key.contains(' ') {
                    if !seen_keys.insert(key) {
                        continue;
                    }
                }
            }
        }
        out.push(*line);
    }
    out.join("\n")
}

fn parse_clash_yaml_tolerant(
    content: &str,
    subscription_id: Option<&str>,
) -> Result<ParsedSubscription, String> {
    let mut nodes = Vec::new();
    let mut skipped_count = 0usize;

    if let Some(sec) = extract_top_level_yaml_section(content, "proxies") {
        for raw_item in split_yaml_list_items(&sec) {
            let candidate = format!("proxies:\n{raw_item}");
            let parsed_item = serde_yaml::from_str::<serde_yaml::Value>(&candidate).or_else(|_| {
                let dedup = dedup_yaml_item_keys(&raw_item);
                serde_yaml::from_str::<serde_yaml::Value>(&format!("proxies:\n{dedup}"))
            });
            if let Ok(yv) = parsed_item {
                if let Some(first) = yv.get("proxies").and_then(|v| v.as_sequence()).and_then(|s| s.first()) {
                    if let Ok(jv) = serde_json::to_value(first) {
                        if let Some(obj) = jv.as_object() {
                            if let Some(node) = parse_clash_node_object(obj, subscription_id) {
                                nodes.push(node);
                                continue;
                            }
                        }
                    }
                }
            }
            skipped_count += 1;
        }
    }

    deduplicate_node_names(&mut nodes);

    let mut provider_urls = Vec::new();
    if let Some(psec) = extract_top_level_yaml_section(content, "proxy-providers") {
        if let Ok(yv) = serde_yaml::from_str::<serde_yaml::Value>(&psec) {
            if let Some(pmap) = yv.get("proxy-providers").and_then(|v| v.as_mapping()) {
                for (k, v) in pmap {
                    let Some(pname) = serde_json::to_value(k).ok().as_ref().and_then(value_to_string) else {
                        continue;
                    };
                    if let Ok(jv) = serde_json::to_value(v) {
                        if let Some(url) = jv
                            .get("url")
                            .and_then(|u| u.as_str())
                            .map(str::trim)
                            .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
                        {
                            provider_urls.push((pname, url.to_string()));
                        }
                    }
                }
            }
        }
    }

    let mut raw_groups = Vec::new();
    if let Some(gsec) = extract_top_level_yaml_section(content, "proxy-groups") {
        for raw_item in split_yaml_list_items(&gsec) {
            if let Ok(yv) = serde_yaml::from_str::<serde_yaml::Value>(&format!("proxy-groups:\n{raw_item}")) {
                if let Some(first) = yv
                    .get("proxy-groups")
                    .and_then(|v| v.as_sequence())
                    .and_then(|s| s.first())
                {
                    if let Ok(jv) = serde_json::to_value(first) {
                        if let Some(obj) = jv.as_object() {
                            raw_groups.push(obj.clone());
                        }
                    }
                }
            }
        }
    }

    let groups = resolve_proxy_groups(&raw_groups, &nodes, &HashMap::new(), subscription_id);
    Ok(ParsedSubscription {
        nodes,
        groups,
        rules: vec![],
        format_label: if !provider_urls.is_empty() {
            format!("Clash YAML (+{} Providers)", provider_urls.len())
        } else {
            "Clash YAML".into()
        },
        skipped_count,
        provider_urls,
        raw_groups,
    })
}

struct GenericUriParts {
    scheme: String,
    userinfo: Option<String>,
    host: String,
    port: u16,
    ports_raw: Option<String>,
    path: String,
    query: HashMap<String, String>,
    fragment: Option<String>,
}

fn split_host_port_or_range(authority: &str, default_port: u16) -> Option<(String, u16, Option<String>)> {
    let trimmed = authority.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (host, port_part) = if let Some(rest) = trimmed.strip_prefix('[') {
        let (h, after) = rest.split_once(']')?;
        let p = after.strip_prefix(':');
        (h.to_string(), p)
    } else if let Some((h, p)) = trimmed.rsplit_once(':') {
        // Ensure ':' isn't part of a bare IPv6 address
        if h.contains(':') {
            (trimmed.to_string(), None)
        } else {
            (h.to_string(), Some(p))
        }
    } else {
        (trimmed.to_string(), None)
    };

    if host.is_empty() {
        return None;
    }

    match port_part {
        None => Some((host, default_port, None)),
        Some(ps) => {
            let p_trim = ps.trim();
            if p_trim.is_empty() {
                return Some((host, default_port, None));
            }
            if let Ok(exact) = p_trim.parse::<u16>() {
                if exact > 0 {
                    return Some((host, exact, None));
                }
                return None;
            }
            // Port-hopping range/list, e.g. "443,20000-30000"
            let first = first_port_from_str(p_trim)?;
            Some((host, first, Some(p_trim.to_string())))
        }
    }
}

fn split_generic_uri(uri: &str, default_port: u16) -> Option<GenericUriParts> {
    let (scheme_raw, after_scheme) = uri.trim().split_once("://")?;
    let scheme = scheme_raw.to_ascii_lowercase();

    let (without_frag, fragment) = match after_scheme.split_once('#') {
        Some((l, r)) => (l, Some(percent_decode(r))),
        None => (after_scheme, None),
    };
    let (without_query, query_str) = match without_frag.split_once('?') {
        Some((l, r)) => (l, Some(r)),
        None => (without_frag, None),
    };

    let (userinfo, host_and_path) = match without_query.rsplit_once('@') {
        Some((u, hp)) => (Some(u.to_string()), hp),
        None => (None, without_query),
    };
    let (authority, path) = match host_and_path.split_once('/') {
        Some((a, p)) => (a, format!("/{p}")),
        None => (host_and_path, String::new()),
    };

    let (host, port, ports_raw) = split_host_port_or_range(authority, default_port)?;
    let mut query = HashMap::new();
    if let Some(qs) = query_str {
        for (k, v) in url::form_urlencoded::parse(qs.as_bytes()) {
            query.insert(k.into_owned(), v.into_owned());
        }
    }

    Some(GenericUriParts {
        scheme,
        userinfo,
        host,
        port,
        ports_raw,
        path,
        query,
        fragment,
    })
}

fn parse_share_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let lower = uri.to_ascii_lowercase();
    if lower.starts_with("vmess://") {
        parse_vmess_uri(uri, subscription_id)
    } else if lower.starts_with("vless://") {
        parse_vless_uri(uri, subscription_id)
    } else if lower.starts_with("trojan://") || lower.starts_with("trojan-go://") {
        parse_trojan_uri(uri, subscription_id)
    } else if lower.starts_with("ss://") {
        parse_ss_uri(uri, subscription_id)
    } else if lower.starts_with("ssr://") {
        parse_ssr_uri(uri, subscription_id)
    } else if lower.starts_with("hysteria2://") || lower.starts_with("hy2://") {
        parse_hy2_uri(uri, subscription_id)
    } else if lower.starts_with("hysteria://") || lower.starts_with("hy://") {
        parse_hy1_uri(uri, subscription_id)
    } else if lower.starts_with("tuic://") {
        parse_tuic_uri(uri, subscription_id)
    } else if lower.starts_with("wireguard://") || lower.starts_with("wg://") {
        parse_wireguard_uri(uri, subscription_id)
    } else if lower.starts_with("anytls://") {
        parse_anytls_uri(uri, subscription_id)
    } else if lower.starts_with("snell://") {
        parse_snell_uri(uri, subscription_id)
    } else if lower.starts_with("juicity://") {
        parse_juicity_uri(uri, subscription_id)
    } else if lower.starts_with("ssh://") {
        parse_ssh_uri(uri, subscription_id)
    } else if lower.starts_with("socks5://")
        || lower.starts_with("socks5h://")
        || lower.starts_with("socks://")
        || lower.starts_with("http://")
        || lower.starts_with("https://")
    {
        parse_standard_proxy_uri(uri, subscription_id)
    } else {
        None
    }
}

fn parse_vmess_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let after = uri.splitn(2, "://").nth(1)?.trim();
    let (body, frag) = match after.split_once('#') {
        Some((b, f)) => (b.trim(), Some(percent_decode(f))),
        None => (after, None),
    };

    // (a) v2rayN Base64 JSON format
    if let Some(decoded) = decode_base64_tolerant(body) {
        if let Ok(v) = serde_json::from_str::<Value>(&decoded) {
            let server = v.get("add")?.as_str()?.trim().to_string();
            let port = v.get("port").and_then(extract_first_port)?;
            let uuid = v.get("id")?.as_str()?.trim().to_string();
            let aid = v
                .get("aid")
                .and_then(|a| a.as_u64().or_else(|| a.as_str().and_then(|s| s.parse().ok())))
                .unwrap_or(0);
            let cipher = v
                .get("scy")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("auto");
            let net = v
                .get("net")
                .and_then(|x| x.as_str())
                .unwrap_or("tcp")
                .to_ascii_lowercase();
            let host = v.get("host").and_then(|x| x.as_str()).unwrap_or("");
            let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("");
            let tls_on = v
                .get("tls")
                .and_then(|x| x.as_str())
                .map(|s| s.eq_ignore_ascii_case("tls") || s == "1" || s.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            let sni = v
                .get("sni")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(host);
            let name = v
                .get("ps")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .or(frag.clone())
                .unwrap_or_else(|| format!("{server}:{port}"));

            let mut clash = Map::new();
            clash.insert("name".into(), Value::String(name.clone()));
            clash.insert("type".into(), Value::String("vmess".into()));
            clash.insert("server".into(), Value::String(server.clone()));
            clash.insert("port".into(), json!(port));
            clash.insert("uuid".into(), Value::String(uuid.clone()));
            clash.insert("alterId".into(), json!(aid));
            clash.insert("cipher".into(), Value::String(cipher.into()));
            clash.insert("udp".into(), Value::Bool(true));
            if tls_on {
                clash.insert("tls".into(), Value::Bool(true));
                if !sni.is_empty() {
                    clash.insert("servername".into(), Value::String(sni.into()));
                }
            }
            if let Some(fp) = v.get("fp").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                clash.insert("client-fingerprint".into(), Value::String(fp.into()));
            }
            apply_clash_transport(&mut clash, &net, host, path, path);

            return Some(ProxyNode {
                id: format!("node-{}", Uuid::new_v4().simple()),
                subscription_id: subscription_id.map(String::from),
                region: infer_region(&name),
                name,
                protocol: "vmess".into(),
                server,
                port,
                username: Some(uuid),
                password: None,
                raw_clash_config: Some(Value::Object(clash)),
                latency_ms: None,
                last_error: None,
            });
        }

        // (b) Shadowrocket Base64 format: "method:uuid@host:port?remarks=...&obfs=...&tls=1"
        if decoded.contains('@') {
            let synthetic = format!("vmess://{decoded}{}", frag.as_deref().map(|f| format!("#{f}")).unwrap_or_default());
            if let Some(node) = parse_vmess_url_style(&synthetic, subscription_id) {
                return Some(node);
            }
        }
    }

    // (c) URL-style: "vmess://[method:]uuid@host:port?remarks=...#name"
    parse_vmess_url_style(uri, subscription_id)
}

fn parse_vmess_url_style(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 443)?;
    let userinfo = percent_decode(parts.userinfo.as_deref()?);
    let (cipher, uuid) = match userinfo.split_once(':') {
        Some((m, u)) => (m.to_string(), u.to_string()),
        None => ("auto".to_string(), userinfo),
    };
    if uuid.is_empty() {
        return None;
    }
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .or_else(|| parts.query.get("remarks").cloned().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));
    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("vmess".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    clash.insert("uuid".into(), Value::String(uuid.clone()));
    clash.insert("alterId".into(), json!(0));
    clash.insert("cipher".into(), Value::String(cipher));
    clash.insert("udp".into(), Value::Bool(true));

    if parts
        .query
        .get("tls")
        .map(|s| s == "1" || s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("tls"))
        .unwrap_or(false)
    {
        clash.insert("tls".into(), Value::Bool(true));
    }
    if let Some(sni) = parts
        .query
        .get("sni")
        .or_else(|| parts.query.get("peer"))
        .filter(|s| !s.is_empty())
    {
        clash.insert("servername".into(), Value::String(sni.clone()));
    }
    let net = parts
        .query
        .get("type")
        .or_else(|| parts.query.get("obfs"))
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let host = parts
        .query
        .get("host")
        .or_else(|| parts.query.get("obfsParam"))
        .map(String::as_str)
        .unwrap_or("");
    let path = parts.query.get("path").map(String::as_str).unwrap_or("");
    let sn = parts.query.get("serviceName").map(String::as_str).unwrap_or(path);
    apply_clash_transport(&mut clash, &net, host, path, sn);

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "vmess".into(),
        server: parts.host,
        port: parts.port,
        username: Some(uuid),
        password: None,
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn apply_clash_transport(
    clash: &mut Map<String, Value>,
    net: &str,
    host: &str,
    path: &str,
    service_name: &str,
) {
    match net {
        "ws" | "websocket" => {
            clash.insert("network".into(), Value::String("ws".into()));
            let mut ws = Map::new();
            ws.insert(
                "path".into(),
                Value::String(if path.is_empty() { "/" } else { path }.into()),
            );
            if !host.is_empty() {
                ws.insert("headers".into(), json!({ "Host": host }));
            }
            clash.insert("ws-opts".into(), Value::Object(ws));
        }
        "grpc" => {
            clash.insert("network".into(), Value::String("grpc".into()));
            clash.insert("grpc-opts".into(), json!({ "grpc-service-name": service_name }));
        }
        "h2" | "http" => {
            clash.insert("network".into(), Value::String("h2".into()));
            let mut h2 = Map::new();
            h2.insert(
                "path".into(),
                Value::String(if path.is_empty() { "/" } else { path }.into()),
            );
            if !host.is_empty() {
                h2.insert("host".into(), json!([host]));
            }
            clash.insert("h2-opts".into(), Value::Object(h2));
        }
        "httpupgrade" | "xhttp" => {
            clash.insert("network".into(), Value::String("ws".into()));
            let mut ws = Map::new();
            ws.insert(
                "path".into(),
                Value::String(if path.is_empty() { "/" } else { path }.into()),
            );
            if !host.is_empty() {
                ws.insert("headers".into(), json!({ "Host": host }));
            }
            if net == "httpupgrade" {
                ws.insert("v2ray-http-upgrade".into(), Value::Bool(true));
            }
            clash.insert("ws-opts".into(), Value::Object(ws));
        }
        _ => {}
    }
}

fn parse_vless_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 443)?;
    let uuid = percent_decode(parts.userinfo.as_deref()?);
    if uuid.is_empty() {
        return None;
    }
    let q = &parts.query;
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));

    let security = q.get("security").map(|s| s.to_ascii_lowercase()).unwrap_or_default();
    let net = q.get("type").map(|s| s.to_ascii_lowercase()).unwrap_or_else(|| "tcp".into());
    let sni = q.get("sni").or_else(|| q.get("peer")).cloned().unwrap_or_default();
    let fp = q.get("fp").cloned().unwrap_or_default();
    let flow = q.get("flow").cloned().unwrap_or_default();
    let pbk = q.get("pbk").cloned().unwrap_or_default();
    let sid = q.get("sid").cloned().unwrap_or_default();
    let path = q.get("path").cloned().unwrap_or_default();
    let host = q.get("host").cloned().unwrap_or_default();
    let service_name = q.get("serviceName").cloned().unwrap_or_default();

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("vless".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    clash.insert("uuid".into(), Value::String(uuid.clone()));
    clash.insert("udp".into(), Value::Bool(true));
    if !flow.is_empty() {
        clash.insert("flow".into(), Value::String(flow));
    }
    if security == "tls" || security == "reality" {
        clash.insert("tls".into(), Value::Bool(true));
        if !sni.is_empty() {
            clash.insert("servername".into(), Value::String(sni));
        }
        if !fp.is_empty() {
            clash.insert("client-fingerprint".into(), Value::String(fp));
        }
    }
    if q.get("allowInsecure")
        .or_else(|| q.get("insecure"))
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        clash.insert("skip-cert-verify".into(), Value::Bool(true));
    }
    if let Some(alpn) = q.get("alpn") {
        let arr: Vec<String> = alpn.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        if !arr.is_empty() {
            clash.insert("alpn".into(), json!(arr));
        }
    }
    if security == "reality" && !pbk.is_empty() {
        clash.insert("reality-opts".into(), json!({ "public-key": pbk, "short-id": sid }));
    }
    apply_clash_transport(&mut clash, &net, &host, &path, &service_name);

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "vless".into(),
        server: parts.host,
        port: parts.port,
        username: Some(uuid),
        password: None,
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_trojan_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 443)?;
    let password = percent_decode(parts.userinfo.as_deref()?);
    if password.is_empty() {
        return None;
    }
    let q = &parts.query;
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));

    let sni = q.get("sni").or_else(|| q.get("peer")).cloned().unwrap_or_default();
    let net = q.get("type").map(|s| s.to_ascii_lowercase()).unwrap_or_default();
    let insecure = q
        .get("allowInsecure")
        .or_else(|| q.get("insecure"))
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("trojan".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    clash.insert("password".into(), Value::String(password.clone()));
    clash.insert("udp".into(), Value::Bool(true));
    if !sni.is_empty() {
        clash.insert("sni".into(), Value::String(sni));
    }
    if insecure {
        clash.insert("skip-cert-verify".into(), Value::Bool(true));
    }
    if let Some(fp) = q.get("fp").filter(|s| !s.is_empty()) {
        clash.insert("client-fingerprint".into(), Value::String(fp.clone()));
    }
    if let Some(alpn) = q.get("alpn") {
        let arr: Vec<String> = alpn.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        if !arr.is_empty() {
            clash.insert("alpn".into(), json!(arr));
        }
    }
    let host = q.get("host").map(String::as_str).unwrap_or("");
    let path = q.get("path").map(String::as_str).unwrap_or("");
    let sn = q.get("serviceName").map(String::as_str).unwrap_or(path);
    apply_clash_transport(&mut clash, &net, host, path, sn);

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "trojan".into(),
        server: parts.host,
        port: parts.port,
        username: None,
        password: Some(password),
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_ss_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let rest = uri.splitn(2, "://").nth(1)?.trim();
    let (main_part, frag) = match rest.split_once('#') {
        Some((m, f)) => (m, Some(percent_decode(f))),
        None => (rest, None),
    };
    let (main_no_query, query_str) = match main_part.split_once('?') {
        Some((l, r)) => (l, Some(r)),
        None => (main_part, None),
    };

    let (method, password, server, port) =
        if let Some((userinfo_raw, host_and_path)) = main_no_query.rsplit_once('@') {
            let userinfo = percent_decode(userinfo_raw);
            let decoded_userinfo = if userinfo.contains(':') {
                userinfo
            } else {
                decode_base64_tolerant(&userinfo)?
            };
            let (m, p) = decoded_userinfo.split_once(':')?;
            let authority = host_and_path.split('/').next().unwrap_or(host_and_path);
            let (h, pt, _) = split_host_port_or_range(authority, 8388)?;
            (m.to_string(), p.to_string(), h, pt)
        } else {
            let stripped = main_no_query.trim_end_matches('/');
            let decoded = decode_base64_tolerant(stripped)?;
            let (userinfo, host_and_path) = decoded.rsplit_once('@')?;
            let (m, p) = userinfo.split_once(':')?;
            let authority = host_and_path.split('/').next().unwrap_or(host_and_path);
            let (h, pt, _) = split_host_port_or_range(authority, 8388)?;
            (m.to_string(), p.to_string(), h, pt)
        };

    let name = frag
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{server}:{port}"));

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("ss".into()));
    clash.insert("server".into(), Value::String(server.clone()));
    clash.insert("port".into(), json!(port));
    clash.insert("cipher".into(), Value::String(method.clone()));
    clash.insert("password".into(), Value::String(password.clone()));
    clash.insert("udp".into(), Value::Bool(true));

    if let Some(qs) = query_str {
        for (k, v) in url::form_urlencoded::parse(qs.as_bytes()) {
            if k == "plugin" && !v.trim().is_empty() {
                let mut segs = v.split(';');
                let raw_plugin = segs.next().unwrap_or("").trim();
                let plugin_name = if raw_plugin == "simple-obfs" {
                    "obfs"
                } else {
                    raw_plugin
                };
                clash.insert("plugin".into(), Value::String(plugin_name.into()));
                let mut opts = Map::new();
                for opt in segs {
                    if let Some((ok, ov)) = opt.split_once('=') {
                        let mapped_key = match ok.trim() {
                            "obfs" => "mode",
                            "obfs-host" => "host",
                            other => other,
                        };
                        opts.insert(mapped_key.into(), Value::String(ov.trim().into()));
                    }
                }
                if !opts.is_empty() {
                    clash.insert("plugin-opts".into(), Value::Object(opts));
                }
            }
        }
    }

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "ss".into(),
        server,
        port,
        username: Some(method),
        password: Some(password),
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_ssr_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let body = uri.splitn(2, "://").nth(1)?.trim();
    let decoded = decode_base64_tolerant(body)?;
    let (main_part, query_str) = match decoded.split_once("/?") {
        Some((m, q)) => (m, Some(q)),
        None => match decoded.split_once('?') {
            Some((m, q)) => (m, Some(q)),
            None => (decoded.as_str(), None),
        },
    };
    let fields: Vec<&str> = main_part.split(':').collect();
    if fields.len() < 6 {
        return None;
    }
    let port_idx = fields.len() - 5;
    let server = fields[..port_idx].join(":").trim_matches(['[', ']']).to_string();
    let port = fields[port_idx].parse::<u16>().ok()?;
    let protocol = fields[port_idx + 1].to_string();
    let cipher = fields[port_idx + 2].to_string();
    let obfs = fields[port_idx + 3].to_string();
    let password = decode_base64_tolerant(fields[port_idx + 4]).unwrap_or_else(|| fields[port_idx + 4].to_string());

    let mut q = HashMap::new();
    if let Some(qs) = query_str {
        for kv in qs.split('&') {
            if let Some((k, v)) = kv.split_once('=') {
                q.insert(k.to_string(), v.to_string());
            }
        }
    }
    let remarks = q
        .get("remarks")
        .and_then(|v| decode_base64_tolerant(v))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{server}:{port}"));
    let obfs_param = q.get("obfsparam").and_then(|v| decode_base64_tolerant(v)).unwrap_or_default();
    let proto_param = q.get("protoparam").and_then(|v| decode_base64_tolerant(v)).unwrap_or_default();

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(remarks.clone()));
    clash.insert("type".into(), Value::String("ssr".into()));
    clash.insert("server".into(), Value::String(server.clone()));
    clash.insert("port".into(), json!(port));
    clash.insert("cipher".into(), Value::String(cipher.clone()));
    clash.insert("password".into(), Value::String(password.clone()));
    clash.insert("protocol".into(), Value::String(protocol));
    clash.insert("obfs".into(), Value::String(obfs));
    clash.insert("udp".into(), Value::Bool(true));
    if !obfs_param.is_empty() {
        clash.insert("obfs-param".into(), Value::String(obfs_param));
    }
    if !proto_param.is_empty() {
        clash.insert("protocol-param".into(), Value::String(proto_param));
    }

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&remarks),
        name: remarks,
        protocol: "ssr".into(),
        server,
        port,
        username: Some(cipher),
        password: Some(password),
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_hy2_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 443)?;
    let password = parts.userinfo.as_deref().map(percent_decode).unwrap_or_default();
    let q = &parts.query;
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("hysteria2".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    clash.insert("password".into(), Value::String(password.clone()));
    if let Some(ports) = parts.ports_raw.or_else(|| q.get("mport").cloned()) {
        if !ports.trim().is_empty() {
            clash.insert("ports".into(), Value::String(ports));
        }
    }
    if let Some(sni) = q.get("sni").filter(|s| !s.is_empty()) {
        clash.insert("sni".into(), Value::String(sni.clone()));
    }
    if let Some(obfs) = q.get("obfs").filter(|s| !s.is_empty()) {
        clash.insert("obfs".into(), Value::String(obfs.clone()));
    }
    if let Some(obfs_pw) = q.get("obfs-password").filter(|s| !s.is_empty()) {
        clash.insert("obfs-password".into(), Value::String(obfs_pw.clone()));
    }
    if let Some(alpn) = q.get("alpn") {
        let arr: Vec<String> = alpn.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        if !arr.is_empty() {
            clash.insert("alpn".into(), json!(arr));
        }
    }
    if let Some(fp) = q.get("pinSHA256").filter(|s| !s.is_empty()) {
        clash.insert("fingerprint".into(), Value::String(fp.clone()));
    }
    if q.get("insecure").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false) {
        clash.insert("skip-cert-verify".into(), Value::Bool(true));
    }

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "hysteria2".into(),
        server: parts.host,
        port: parts.port,
        username: None,
        password: if password.is_empty() { None } else { Some(password) },
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_hy1_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 443)?;
    let q = &parts.query;
    let auth = q
        .get("auth")
        .cloned()
        .or_else(|| parts.userinfo.as_deref().map(percent_decode))
        .unwrap_or_default();
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("hysteria".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    if let Some(ports) = parts.ports_raw.or_else(|| q.get("mport").cloned()) {
        clash.insert("ports".into(), Value::String(ports));
    }
    if !auth.is_empty() {
        clash.insert("auth-str".into(), Value::String(auth.clone()));
    }
    if let Some(peer) = q.get("peer").or_else(|| q.get("sni")).filter(|s| !s.is_empty()) {
        clash.insert("sni".into(), Value::String(peer.clone()));
    }
    if let Some(obfs) = q.get("obfsParam").or_else(|| q.get("obfs")).filter(|s| !s.is_empty()) {
        clash.insert("obfs".into(), Value::String(obfs.clone()));
    }
    if let Some(up) = q.get("upmbps").filter(|s| !s.is_empty()) {
        clash.insert("up".into(), Value::String(up.clone()));
    }
    if let Some(down) = q.get("downmbps").filter(|s| !s.is_empty()) {
        clash.insert("down".into(), Value::String(down.clone()));
    }
    if let Some(proto) = q.get("protocol").filter(|s| !s.is_empty()) {
        clash.insert("protocol".into(), Value::String(proto.clone()));
    }
    if q.get("insecure").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false) {
        clash.insert("skip-cert-verify".into(), Value::Bool(true));
    }

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "hysteria".into(),
        server: parts.host,
        port: parts.port,
        username: None,
        password: if auth.is_empty() { None } else { Some(auth) },
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_tuic_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 443)?;
    let userinfo = parts.userinfo.as_deref().map(percent_decode).unwrap_or_default();
    let (uuid_or_token, password) = match userinfo.split_once(':') {
        Some((u, p)) => (u.to_string(), p.to_string()),
        None => (userinfo, String::new()),
    };
    let q = &parts.query;
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("tuic".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    if !password.is_empty() {
        clash.insert("uuid".into(), Value::String(uuid_or_token.clone()));
        clash.insert("password".into(), Value::String(password.clone()));
    } else if !uuid_or_token.is_empty() {
        clash.insert("token".into(), Value::String(uuid_or_token.clone()));
    }
    if let Some(sni) = q.get("sni").filter(|s| !s.is_empty()) {
        clash.insert("sni".into(), Value::String(sni.clone()));
    }
    if let Some(cc) = q.get("congestion_control").filter(|s| !s.is_empty()) {
        clash.insert("congestion-controller".into(), Value::String(cc.clone()));
    }
    if let Some(alpn) = q.get("alpn") {
        let arr: Vec<String> = alpn.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        if !arr.is_empty() {
            clash.insert("alpn".into(), json!(arr));
        }
    }

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "tuic".into(),
        server: parts.host,
        port: parts.port,
        username: if uuid_or_token.is_empty() { None } else { Some(uuid_or_token) },
        password: if password.is_empty() { None } else { Some(password) },
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_wireguard_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 51820)?;
    let priv_key = parts.userinfo.as_deref().map(percent_decode).unwrap_or_default();
    let q = &parts.query;
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("wireguard".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    clash.insert("udp".into(), Value::Bool(true));
    if !priv_key.is_empty() {
        clash.insert("private-key".into(), Value::String(priv_key.clone()));
    }
    if let Some(pk) = q.get("publickey").or_else(|| q.get("public-key")) {
        clash.insert("public-key".into(), Value::String(pk.clone()));
    }
    if let Some(addr) = q.get("address") {
        for a in addr.split(',') {
            let clean = a.trim().split('/').next().unwrap_or("").trim();
            if clean.contains(':') {
                clash.insert("ipv6".into(), Value::String(clean.into()));
            } else if !clean.is_empty() {
                clash.insert("ip".into(), Value::String(clean.into()));
            }
        }
    }

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "wireguard".into(),
        server: parts.host,
        port: parts.port,
        username: None,
        password: if priv_key.is_empty() { None } else { Some(priv_key) },
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_anytls_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 443)?;
    let password = parts.userinfo.as_deref().map(percent_decode).unwrap_or_default();
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));
    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("anytls".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    clash.insert("password".into(), Value::String(password.clone()));
    clash.insert("udp".into(), Value::Bool(true));
    if let Some(sni) = parts.query.get("sni").filter(|s| !s.is_empty()) {
        clash.insert("sni".into(), Value::String(sni.clone()));
    }
    if parts
        .query
        .get("insecure")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        clash.insert("skip-cert-verify".into(), Value::Bool(true));
    }
    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "anytls".into(),
        server: parts.host,
        port: parts.port,
        username: None,
        password: if password.is_empty() { None } else { Some(password) },
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_snell_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 443)?;
    let psk = parts.userinfo.as_deref().map(percent_decode).unwrap_or_default();
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));
    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("snell".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    clash.insert("psk".into(), Value::String(psk.clone()));
    if let Some(ver) = parts.query.get("version").and_then(|s| s.parse::<u64>().ok()) {
        clash.insert("version".into(), json!(ver));
    }
    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "snell".into(),
        server: parts.host,
        port: parts.port,
        username: None,
        password: if psk.is_empty() { None } else { Some(psk) },
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_juicity_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 443)?;
    let userinfo = parts.userinfo.as_deref().map(percent_decode).unwrap_or_default();
    let (uuid, password) = userinfo.split_once(':').unwrap_or((&userinfo, ""));
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));
    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("juicity".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    clash.insert("uuid".into(), Value::String(uuid.into()));
    clash.insert("password".into(), Value::String(password.into()));
    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "juicity".into(),
        server: parts.host,
        port: parts.port,
        username: Some(uuid.into()),
        password: Some(password.into()),
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_ssh_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 22)?;
    let userinfo = parts.userinfo.as_deref().map(percent_decode).unwrap_or_default();
    let (username, password) = userinfo.split_once(':').unwrap_or((&userinfo, ""));
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, parts.port));
    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String("ssh".into()));
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(parts.port));
    clash.insert("username".into(), Value::String(username.into()));
    if !password.is_empty() {
        clash.insert("password".into(), Value::String(password.into()));
    }
    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: "ssh".into(),
        server: parts.host,
        port: parts.port,
        username: Some(username.into()),
        password: if password.is_empty() { None } else { Some(password.into()) },
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_standard_proxy_uri(uri: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let parts = split_generic_uri(uri, 0)?;
    let proto = normalize_protocol(&parts.scheme);
    let has_explicit_port = parts.port > 0;
    let has_userinfo = parts.userinfo.as_deref().map(|s| !s.is_empty()).unwrap_or(false);

    // Avoid misparsing notice/docs URLs like "https://t.me/channel" as HTTP proxy nodes
    if matches!(proto.as_str(), "http" | "https") {
        let empty_path = parts.path.is_empty() || parts.path == "/";
        if !empty_path || (!has_explicit_port && !has_userinfo) {
            return None;
        }
    }

    let port = if has_explicit_port {
        parts.port
    } else {
        match proto.as_str() {
            "https" => 443,
            "socks5" => 1080,
            _ => 8080,
        }
    };

    let (username, password) = match parts.userinfo.as_deref() {
        Some(ui) if !ui.is_empty() => match ui.split_once(':') {
            Some((u, p)) => (Some(percent_decode(u)), Some(percent_decode(p))),
            None => (Some(percent_decode(ui)), None),
        },
        _ => (None, None),
    };
    let name = parts
        .fragment
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}:{}", parts.host, port));

    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert(
        "type".into(),
        Value::String(if proto == "https" { "http" } else { &proto }.into()),
    );
    clash.insert("server".into(), Value::String(parts.host.clone()));
    clash.insert("port".into(), json!(port));
    if proto == "https" {
        clash.insert("tls".into(), Value::Bool(true));
    }
    if let Some(ref u) = username {
        clash.insert("username".into(), Value::String(u.clone()));
    }
    if let Some(ref p) = password {
        clash.insert("password".into(), Value::String(p.clone()));
    }

    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: proto,
        server: parts.host,
        port,
        username,
        password,
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_surge_line(line: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let (raw_name, rhs) = line.split_once('=')?;
    let name = raw_name.trim().to_string();
    let fields: Vec<&str> = rhs.split(',').map(str::trim).collect();
    if name.is_empty() || fields.len() < 3 {
        return None;
    }
    let proto = normalize_protocol(fields[0]);
    if !matches!(proto.as_str(), "ss" | "vmess" | "trojan" | "socks5" | "http" | "https" | "hysteria2") {
        return None;
    }
    let server = fields[1].to_string();
    let port = fields[2].parse::<u16>().ok()?;
    let mut kv = HashMap::new();
    for f in &fields[3..] {
        if let Some((k, v)) = f.split_once('=') {
            kv.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String(proto.clone()));
    clash.insert("server".into(), Value::String(server.clone()));
    clash.insert("port".into(), json!(port));
    if let Some(pw) = kv.get("password") {
        clash.insert("password".into(), Value::String(pw.clone()));
    }
    if let Some(m) = kv.get("encrypt-method") {
        clash.insert("cipher".into(), Value::String(m.clone()));
    }
    if let Some(u) = kv.get("username") {
        if proto == "vmess" {
            clash.insert("uuid".into(), Value::String(u.clone()));
        } else {
            clash.insert("username".into(), Value::String(u.clone()));
        }
    }
    if let Some(sni) = kv.get("sni") {
        clash.insert("sni".into(), Value::String(sni.clone()));
    }
    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: proto,
        server,
        port,
        username: kv.get("encrypt-method").or_else(|| kv.get("username")).cloned(),
        password: kv.get("password").cloned(),
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn parse_quanx_line(line: &str, subscription_id: Option<&str>) -> Option<ProxyNode> {
    let (raw_proto, rhs) = line.split_once('=')?;
    let proto = normalize_protocol(raw_proto);
    if !matches!(proto.as_str(), "ss" | "ssr" | "vmess" | "trojan" | "socks5" | "http") {
        return None;
    }
    let fields: Vec<&str> = rhs.split(',').map(str::trim).collect();
    let (server, port, _) = split_host_port_or_range(fields.first()?, 0)?;
    if port == 0 {
        return None;
    }
    let mut kv = HashMap::new();
    for f in &fields[1..] {
        if let Some((k, v)) = f.split_once('=') {
            kv.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let name = kv
        .get("tag")
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{server}:{port}"));
    let mut clash = Map::new();
    clash.insert("name".into(), Value::String(name.clone()));
    clash.insert("type".into(), Value::String(proto.clone()));
    clash.insert("server".into(), Value::String(server.clone()));
    clash.insert("port".into(), json!(port));
    if let Some(m) = kv.get("method") {
        clash.insert("cipher".into(), Value::String(m.clone()));
    }
    if let Some(pw) = kv.get("password") {
        if proto == "vmess" {
            clash.insert("uuid".into(), Value::String(pw.clone()));
        } else {
            clash.insert("password".into(), Value::String(pw.clone()));
        }
    }
    Some(ProxyNode {
        id: format!("node-{}", Uuid::new_v4().simple()),
        subscription_id: subscription_id.map(String::from),
        region: infer_region(&name),
        name,
        protocol: proto,
        server,
        port,
        username: kv.get("method").cloned(),
        password: kv.get("password").cloned(),
        raw_clash_config: Some(Value::Object(clash)),
        latency_ms: None,
        last_error: None,
    })
}

fn resolve_user_agent(ua_preset: Option<&str>) -> (&'static str, bool) {
    match ua_preset.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        None | Some("auto") | Some("mihomo") => ("clash-verge/v2.2.3 mihomo/1.19.0", true),
        Some("v2ray") => ("v2rayN/6.60", false),
        Some("clash") => ("ClashForWindows/0.20.39", false),
        Some("shadowrocket") => ("Shadowrocket/2094", false),
        Some(_) => ("", false),
    }
}

async fn fetch_text_with_ua(
    url: &str,
    ua: &str,
    proxy_url: Option<&str>,
    timeout_secs: u64,
) -> Result<(String, SubscriptionUsage), String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(ua);
    if let Some(p) = proxy_url {
        let proxy = reqwest::Proxy::all(p).map_err(|e| format!("代理配置无效: {e}"))?;
        builder = builder.proxy(proxy);
    } else {
        builder = builder.no_proxy();
    }
    let client = builder
        .build()
        .map_err(|e| format!("创建订阅下载客户端失败: {e}"))?;

    let resp = client
        .get(url.trim())
        .send()
        .await
        .map_err(|e| format!("订阅下载失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("订阅服务器返回 HTTP {}", resp.status()));
    }
    let usage = resp
        .headers()
        .get("subscription-userinfo")
        .and_then(|v| v.to_str().ok())
        .map(parse_subscription_userinfo)
        .unwrap_or_default();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("读取订阅内容失败: {e}"))?;
    Ok((body, usage))
}

async fn fetch_text_resilient(
    url: &str,
    ua: &str,
    preferred_proxy: Option<&str>,
    fallback_proxy: Option<&str>,
    fallback_to_direct: bool,
    timeout_secs: u64,
) -> Result<(String, SubscriptionUsage), String> {
    match fetch_text_with_ua(url, ua, preferred_proxy, timeout_secs).await {
        Ok(ok) => Ok(ok),
        Err(first_err) => {
            if preferred_proxy.is_some() && fallback_to_direct {
                if let Ok(ok) = fetch_text_with_ua(url, ua, None, timeout_secs).await {
                    return Ok(ok);
                }
            } else if preferred_proxy.is_none() {
                if let Some(fp) = fallback_proxy {
                    if let Ok(ok) = fetch_text_with_ua(url, ua, Some(fp), timeout_secs).await {
                        return Ok(ok);
                    }
                }
            }
            Err(first_err)
        }
    }
}

pub async fn fetch_subscription_url(
    url: &str,
    outbound_proxy_url: Option<&str>,
) -> Result<(String, SubscriptionUsage), String> {
    fetch_text_with_ua(url, "clash-verge/v2.2.3 mihomo/1.19.0", outbound_proxy_url, 20).await
}

pub async fn fetch_and_parse_subscription_url(
    url: &str,
    subscription_id: &str,
    user_agent_preset: Option<&str>,
    preferred_proxy: Option<&str>,
    fallback_proxy: Option<&str>,
    fallback_to_direct: bool,
) -> Result<(ParsedSubscription, SubscriptionUsage), String> {
    let (mapped_ua, allow_fallback_ua) = resolve_user_agent(user_agent_preset);
    let primary_ua = if mapped_ua.is_empty() {
        user_agent_preset.unwrap_or("clash-verge/v2.2.3 mihomo/1.19.0").trim()
    } else {
        mapped_ua
    };

    let primary_attempt = fetch_text_resilient(
        url,
        primary_ua,
        preferred_proxy,
        fallback_proxy,
        fallback_to_direct,
        20,
    )
    .await;

    let (mut parsed, usage) = match primary_attempt {
        Ok((body, u)) => match parse_subscription_content(&body, Some(subscription_id)) {
            Ok(p) if !p.nodes.is_empty() || !p.provider_urls.is_empty() => (p, u),
            primary_parse_err => {
                if allow_fallback_ua {
                    match fetch_text_resilient(
                        url,
                        "v2rayN/6.60",
                        preferred_proxy,
                        fallback_proxy,
                        fallback_to_direct,
                        20,
                    )
                    .await
                    {
                        Ok((body2, u2)) => {
                            let p2 = parse_subscription_content(&body2, Some(subscription_id))?;
                            (p2, if u2.total.is_some() { u2 } else { u })
                        }
                        Err(_) => return Err(primary_parse_err.err().unwrap_or_else(|| "解析失败".into())),
                    }
                } else {
                    return Err(primary_parse_err.err().unwrap_or_else(|| "解析失败".into()));
                }
            }
        },
        Err(err1) => {
            if allow_fallback_ua {
                let (body2, u2) = fetch_text_resilient(
                    url,
                    "v2rayN/6.60",
                    preferred_proxy,
                    fallback_proxy,
                    fallback_to_direct,
                    20,
                )
                .await
                .map_err(|_| err1)?;
                let p2 = parse_subscription_content(&body2, Some(subscription_id))?;
                (p2, u2)
            } else {
                return Err(err1);
            }
        }
    };

    // Fetch Clash proxy-providers in parallel (up to 10 providers, 15s each)
    if !parsed.provider_urls.is_empty() {
        let mut set = JoinSet::new();
        for (pname, purl) in parsed.provider_urls.iter().take(10).cloned() {
            let ua_s = primary_ua.to_string();
            let pref = preferred_proxy.map(String::from);
            let fall = fallback_proxy.map(String::from);
            let sub_id_s = subscription_id.to_string();
            set.spawn(async move {
                let fetched = fetch_text_resilient(
                    &purl,
                    &ua_s,
                    pref.as_deref(),
                    fall.as_deref(),
                    fallback_to_direct,
                    15,
                )
                .await;
                match fetched {
                    Ok((text, _)) => match parse_subscription_content(&text, Some(&sub_id_s)) {
                        Ok(sub_p) => Ok((pname, sub_p.nodes)),
                        Err(e) => Err((pname, e)),
                    },
                    Err(e) => Err((pname, e)),
                }
            });
        }

        let mut fetched_providers = 0usize;
        let mut provider_node_map: HashMap<String, Vec<String>> = HashMap::new();
        while let Some(res) = set.join_next().await {
            if let Ok(Ok((pname, pnodes))) = res {
                if !pnodes.is_empty() {
                    fetched_providers += 1;
                    let names: Vec<String> = pnodes.iter().map(|n| n.name.clone()).collect();
                    provider_node_map.insert(pname, names);
                    parsed.nodes.extend(pnodes);
                }
            }
        }

        if fetched_providers > 0 {
            deduplicate_node_names(&mut parsed.nodes);
            // Re-resolve group members with fetched providers & include-all / filter rules
            parsed.groups = resolve_proxy_groups(
                &parsed.raw_groups,
                &parsed.nodes,
                &provider_node_map,
                Some(subscription_id),
            );
            parsed.format_label = format!("Clash YAML + {fetched_providers} Providers");
        }
    }

    if parsed.nodes.is_empty() {
        return Err("订阅解析完成但未获取到任何有效节点（如包含 proxy-providers，请检查 provider 链接是否可访问）".into());
    }

    Ok((parsed, usage))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use http_body_util::Full;
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper::{Request, Response, StatusCode};
    use hyper_util::rt::TokioIo;
    use tokio::net::TcpListener;

    #[test]
    fn parses_clash_yaml_with_groups() {
        let yaml = r#"
proxies:
  - name: "🇭🇰 香港 IEPL 01"
    type: vless
    server: hk.example.com
    port: 443
    uuid: 11111111-2222-3333-4444-555555555555
    tls: true
  - name: "🇯🇵 Tokyo Premium"
    type: trojan
    server: jp.example.com
    port: 443
    password: secret
proxy-groups:
  - name: "Proxy"
    type: select
    proxies:
      - "🇭🇰 香港 IEPL 01"
      - "🇯🇵 Tokyo Premium"
      - DIRECT
rules:
  - "MATCH,Proxy"
"#;
        let parsed = parse_subscription_content(yaml, Some("sub-1")).unwrap();
        assert_eq!(parsed.nodes.len(), 2);
        assert_eq!(parsed.nodes[0].region, "HK");
        assert_eq!(parsed.nodes[0].protocol, "vless");
        assert_eq!(parsed.nodes[1].region, "JP");
        assert_eq!(parsed.nodes[1].protocol, "trojan");
        assert_eq!(parsed.groups.len(), 1);
        assert_eq!(parsed.groups[0].name, "Proxy");
        assert_eq!(parsed.groups[0].all.len(), 3);
        assert_eq!(parsed.rules.len(), 1);
    }

    #[test]
    fn parses_base64_multi_protocol_bundle() {
        let vmess_json = r#"{"v":"2","ps":"🇸🇬 新加坡-01","add":"sg.example.com","port":"443","id":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee","aid":"0","net":"ws","host":"cdn.sg.example.com","path":"/ws","tls":"tls"}"#;
        let vmess_b64 = base64::engine::general_purpose::STANDARD.encode(vmess_json);
        let ss_user = base64::engine::general_purpose::STANDARD.encode("aes-256-gcm:pw123");
        let ssr_pass = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("ssrpw");
        let ssr_rem = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("JP-SSR");
        let ssr_body = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!(
            "ssr.example.com:8388:origin:aes-256-cfb:plain:{ssr_pass}/?remarks={ssr_rem}"
        ));
        let sr_vmess = base64::engine::general_purpose::STANDARD.encode(
            "aes-128-gcm:11111111-2222-3333-4444-555555555555@sr.example.com:443?remarks=SR-VMess&obfs=websocket&path=/ws&tls=1",
        );

        let raw_bundle = [
            format!("vmess://{vmess_b64}#FallbackName"),
            format!("vmess://{sr_vmess}"),
            "vless://11111111-2222-3333-4444-555555555555@us.example.com:443?security=reality&sni=example.com&pbk=pubkey123&sid=abcd&fp=chrome#US%20San%20Jose".to_string(),
            "trojan-go://mypass@tw.example.com:8443?sni=tw.example.com#%E5%8F%B0%E6%B9%BE-01".to_string(),
            format!("ss://{ss_user}@hk.example.com:8388/?plugin=simple-obfs%3Bobfs%3Dhttp%3Bobfs-host%3Dbing.com#HK-SS"),
            format!("ssr://{ssr_body}"),
            "hy2://hy2pass@de.example.com:443,20000-30000?sni=de.example.com&insecure=1#DE-HY2".to_string(),
            "hysteria://hy1.example.com:443?auth=tok&peer=hy1.example.com&mport=10000-20000#HY1".to_string(),
            "wireguard://privkey=@wg.example.com:51820?publickey=pub&address=10.0.0.2/32#WG-01".to_string(),
            "anytls://anypw@any.example.com:443?sni=any.example.com#ANY-01".to_string(),
            "socks5://u:p@127.0.0.1:1080#LocalSocks".to_string(),
            "https://t.me/not_a_proxy".to_string(),
        ]
        .join("\n");
        let encoded_bundle = base64::engine::general_purpose::STANDARD.encode(raw_bundle);
        let parsed = parse_subscription_content(&encoded_bundle, Some("sub-b64")).unwrap();
        assert_eq!(parsed.nodes.len(), 11);
        assert_eq!(parsed.nodes[0].protocol, "vmess");
        assert_eq!(parsed.nodes[0].region, "SG");
        assert_eq!(parsed.nodes[1].name, "SR-VMess");
        assert_eq!(parsed.nodes[2].protocol, "vless");
        assert_eq!(parsed.nodes[2].region, "US");
        assert_eq!(parsed.nodes[2].name, "US San Jose");
        assert_eq!(parsed.nodes[3].protocol, "trojan");
        assert_eq!(parsed.nodes[3].region, "TW");
        assert_eq!(parsed.nodes[4].protocol, "ss");
        assert_eq!(parsed.nodes[4].raw_clash_config.as_ref().unwrap()["plugin"], "obfs");
        assert_eq!(parsed.nodes[5].protocol, "ssr");
        assert_eq!(parsed.nodes[5].name, "JP-SSR");
        assert_eq!(parsed.nodes[6].protocol, "hysteria2");
        assert_eq!(parsed.nodes[6].port, 443);
        assert_eq!(parsed.nodes[6].raw_clash_config.as_ref().unwrap()["ports"], "443,20000-30000");
        assert_eq!(parsed.nodes[7].protocol, "hysteria");
        assert_eq!(parsed.nodes[8].protocol, "wireguard");
        assert_eq!(parsed.nodes[9].protocol, "anytls");
        assert_eq!(parsed.nodes[10].protocol, "socks5");
        assert_eq!(parsed.format_label, "Base64 URI");
    }

    #[test]
    fn parses_clash_anchors_ports_numeric_names_and_tolerant_fallback() {
        let yaml_anchors = r#"
x-base: &base
  type: hysteria2
  password: pw
  sni: example.com
proxies:
  - name: 101
    <<: *base
    server: hop.example.com
    ports: "20000-30000"
  - name: "Dup"
    type: trojan
    server: a.example.com
    port: 443
    password: p1
  - name: "Dup"
    type: trojan
    server: b.example.com
    port: 443
    password: p2
proxy-groups:
  - name: "HK Only"
    type: select
    include-all: true
    filter: "(?=.*HK)"
"#;
        let p = parse_subscription_content(yaml_anchors, Some("s")).unwrap();
        assert_eq!(p.nodes.len(), 3);
        assert_eq!(p.nodes[0].name, "101");
        assert_eq!(p.nodes[0].port, 20000);
        assert_eq!(p.nodes[1].name, "Dup");
        assert_eq!(p.nodes[2].name, "Dup (2)");
        // PCRE lookahead falls back gracefully instead of dropping all nodes
        assert_eq!(p.groups[0].all.len(), 3);

        // Duplicate top-level key breaks strict serde_yaml, triggers tolerant fallback
        let broken_yaml = r#"
dns:
  enable: true
  enable: false
proxies:
  - { name: "Good-1", type: ss, server: 1.example.com, port: 8388, cipher: aes-256-gcm, password: p }
  - name: "Good-2"
    type: vless
    server: 2.example.com
    port: 443
    uuid: 11111111-2222-3333-4444-555555555555
"#;
        let p2 = parse_subscription_content(broken_yaml, Some("s2")).unwrap();
        assert_eq!(p2.nodes.len(), 2);
        assert_eq!(p2.nodes[0].name, "Good-1");
        assert_eq!(p2.nodes[1].name, "Good-2");
    }

    #[test]
    fn parses_b64_yaml_singbox_and_sip008_json() {
        let yaml = "proxies:\n  - name: B64-Node\n    type: socks5\n    server: 1.2.3.4\n    port: 1080\n";
        let b64_yaml = base64::engine::general_purpose::STANDARD.encode(yaml);
        let py = parse_subscription_content(&b64_yaml, None).unwrap();
        assert_eq!(py.nodes.len(), 1);
        assert!(py.format_label.contains("Clash YAML"));

        let singbox = r#"{
          "outbounds": [
            { "type": "direct", "tag": "DIRECT" },
            { "type": "vless", "tag": "SB-HK", "server": "hk.sb.test", "server_port": 443, "uuid": "11111111-2222-3333-4444-555555555555" },
            { "type": "hysteria2", "tag": "SB-HY2", "server": "us.sb.test", "server_ports": ["20000:30000"], "password": "pw" },
            { "type": "selector", "tag": "Proxy", "outbounds": ["SB-HK", "SB-HY2"] }
          ]
        }"#;
        let ps = parse_subscription_content(singbox, None).unwrap();
        assert_eq!(ps.nodes.len(), 2);
        assert_eq!(ps.nodes[1].port, 20000);
        assert_eq!(ps.groups[0].name, "Proxy");

        let sip008 = r#"{"servers":[{"server":"ss.test","server_port":8388,"password":"pw","method":"chacha20-ietf-poly1305","remarks":"SIP-01"}]}"#;
        let pj = parse_subscription_content(sip008, None).unwrap();
        assert_eq!(pj.nodes.len(), 1);
        assert_eq!(pj.nodes[0].name, "SIP-01");
    }

    #[tokio::test]
    async fn fetches_clash_proxy_providers_and_resolves_groups() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let io = TokioIo::new(stream);
                    let addr_s = addr.to_string();
                    let svc = service_fn(move |req: Request<hyper::body::Incoming>| {
                        let a = addr_s.clone();
                        async move {
                            let body = match req.uri().path() {
                                "/sub" => format!(
                                    "proxy-providers:\n  ProvA:\n    type: http\n    url: http://{a}/provA\nproxy-groups:\n  - name: Main\n    type: select\n    use:\n      - ProvA\n"
                                ),
                                "/provA" => "proxies:\n  - name: Prov-HK-01\n    type: trojan\n    server: p1.test\n    port: 443\n    password: pw\n  - name: Prov-JP-02\n    type: ss\n    server: p2.test\n    port: 8388\n    cipher: aes-256-gcm\n    password: pw\n".to_string(),
                                _ => String::new(),
                            };
                            Ok::<_, std::convert::Infallible>(
                                Response::builder()
                                    .status(StatusCode::OK)
                                    .body(Full::new(Bytes::from(body)))
                                    .unwrap(),
                            )
                        }
                    });
                    let _ = http1::Builder::new().serve_connection(io, svc).await;
                });
            }
        });

        let (parsed, _) = fetch_and_parse_subscription_url(
            &format!("http://{addr}/sub"),
            "sub-prov",
            Some("auto"),
            None,
            None,
            true,
        )
        .await
        .unwrap();

        assert_eq!(parsed.nodes.len(), 2);
        assert!(parsed.format_label.contains("1 Providers"));
        assert_eq!(parsed.groups.len(), 1);
        assert_eq!(parsed.groups[0].name, "Main");
        assert_eq!(parsed.groups[0].all.len(), 2);

        server.abort();
    }

    #[test]
    fn parses_userinfo_and_regions() {
        let u = parse_subscription_userinfo("upload=1024; download=2048; total=10240; expire=1900000000");
        assert_eq!(u.upload, Some(1024));
        assert_eq!(u.download, Some(2048));
        assert_eq!(u.total, Some(10240));
        assert_eq!(u.expire, Some(1900000000));

        assert_eq!(infer_region("香港 BGP 01"), "HK");
        assert_eq!(infer_region("狮城专线"), "SG");
        assert_eq!(infer_region("UK-London-02"), "UK");
        assert_eq!(infer_region("Custom Node"), "OTHER");
    }
}
