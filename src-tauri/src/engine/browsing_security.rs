use arc_swap::ArcSwap;
use chrono::Utc;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use uuid::Uuid;

pub const STARTER_THREATS: &str = include_str!("../../assets/starter_threats.txt");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TempBypassEntry {
    pub domain: String,
    pub expires_at_ms: i64,
}

#[derive(Clone)]
pub struct BrowsingSecurityEngine {
    threats: Arc<ArcSwap<HashSet<String>>>,
    temp_bypasses: Arc<DashMap<String, i64>>,
    pending_tokens: Arc<DashMap<String, (String, i64)>>,
}

impl BrowsingSecurityEngine {
    pub fn new(data_dir: &Path) -> Self {
        let domains = Self::load_domains(data_dir);
        Self {
            threats: Arc::new(ArcSwap::from_pointee(domains)),
            temp_bypasses: Arc::new(DashMap::new()),
            pending_tokens: Arc::new(DashMap::new()),
        }
    }

    fn parse_threat_text(text: &str, set: &mut HashSet<String>) {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
                continue;
            }
            // Handle hosts format "127.0.0.1 domain.com" or plain domain
            let candidate = if let Some(rest) = trimmed.strip_prefix("127.0.0.1 ") {
                rest.trim()
            } else if let Some(rest) = trimmed.strip_prefix("0.0.0.0 ") {
                rest.trim()
            } else {
                trimmed
            };
            let host_only = candidate
                .split('/')
                .next()
                .unwrap_or("")
                .trim()
                .trim_start_matches("||")
                .trim_end_matches('^')
                .to_ascii_lowercase();
            if host_only.contains('.') && host_only != "localhost" {
                set.insert(host_only);
            }
        }
    }

    fn load_domains(data_dir: &Path) -> HashSet<String> {
        let mut set = HashSet::new();
        Self::parse_threat_text(STARTER_THREATS, &mut set);
        let custom_file = data_dir.join("filters").join("threats.txt");
        if let Ok(content) = fs::read_to_string(custom_file) {
            Self::parse_threat_text(&content, &mut set);
        }
        set
    }

    pub fn reload(&self, data_dir: &Path) -> usize {
        let domains = Self::load_domains(data_dir);
        let count = domains.len();
        self.threats.store(Arc::new(domains));
        count
    }

    pub fn threat_count(&self) -> usize {
        self.threats.load().len()
    }

    pub fn is_threat(&self, host: &str) -> bool {
        let clean = host.trim().trim_end_matches('.').to_ascii_lowercase();
        let now = Utc::now().timestamp_millis();

        // Check temporary bypass
        if let Some(exp) = self.temp_bypasses.get(&clean) {
            if *exp > now {
                return false;
            }
            drop(exp);
            self.temp_bypasses.remove(&clean);
        }

        let set = self.threats.load();
        if set.contains(&clean) {
            return true;
        }
        let mut remaining = clean.as_str();
        while let Some(pos) = remaining.find('.') {
            remaining = &remaining[pos + 1..];
            if set.contains(remaining) {
                return true;
            }
        }
        false
    }

    pub fn create_bypass_token(&self, domain: &str) -> String {
        let token = Uuid::new_v4().to_string();
        let exp = Utc::now().timestamp_millis() + 5 * 60 * 1000; // token valid 5 min
        self.pending_tokens
            .insert(token.clone(), (domain.to_ascii_lowercase(), exp));
        token
    }

    pub fn redeem_bypass_token(&self, token: &str) -> Option<String> {
        let (_, (domain, exp)) = self.pending_tokens.remove(token)?;
        let now = Utc::now().timestamp_millis();
        if exp < now {
            return None;
        }
        let allow_until = now + 15 * 60 * 1000; // allow domain for 15 min
        self.temp_bypasses.insert(domain.clone(), allow_until);
        Some(domain)
    }

    pub fn list_bypasses(&self) -> Vec<TempBypassEntry> {
        let now = Utc::now().timestamp_millis();
        self.temp_bypasses.retain(|_, exp| *exp > now);
        self.temp_bypasses
            .iter()
            .map(|e| TempBypassEntry {
                domain: e.key().clone(),
                expires_at_ms: *e.value(),
            })
            .collect()
    }

    pub fn remove_bypass(&self, domain: &str) {
        self.temp_bypasses.remove(&domain.to_ascii_lowercase());
    }

    pub fn render_warning_html(&self, domain: &str, full_url: &str) -> String {
        let token = self.create_bypass_token(domain);
        let safe_domain = html_escape(domain);
        let safe_url = html_escape(full_url);
        let encoded_target: String = url::form_urlencoded::byte_serialize(full_url.as_bytes()).collect();
        format!(
            r##"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>AdGod 安全警告 - {safe_domain}</title>
<style>
  :root {{ color-scheme: dark light; font-family: "Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI", sans-serif; }}
  body {{
    margin: 0; min-height: 100vh; display: grid; place-items: center;
    background: radial-gradient(circle at top, rgba(229,83,75,0.22), transparent 55%), #141518;
    color: #f3f4f6; padding: 24px;
  }}
  .card {{
    max-width: 560px; width: 100%; border-radius: 16px;
    background: rgba(30, 32, 38, 0.92); border: 1px solid rgba(229, 83, 75, 0.45);
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.45); padding: 36px; text-align: center;
  }}
  .shield {{ width: 76px; height: 76px; margin: 0 auto 18px; display: block; }}
  h1 {{ margin: 0 0 10px; font-size: 24px; font-weight: 600; color: #ff7b72; }}
  p {{ margin: 0 0 14px; line-height: 1.6; color: #c9d1d9; font-size: 14px; }}
  .url {{
    font-family: "Cascadia Mono", Consolas, monospace; font-size: 12px;
    background: rgba(0,0,0,0.35); border-radius: 8px; padding: 10px 12px;
    word-break: break-all; color: #fca5a5; margin: 16px 0 24px;
    border: 1px solid rgba(255,255,255,0.08);
  }}
  .actions {{ display: flex; gap: 12px; justify-content: center; flex-wrap: wrap; }}
  .btn {{
    display: inline-flex; align-items: center; justify-content: center;
    padding: 10px 20px; border-radius: 8px; font-size: 14px; font-weight: 500;
    text-decoration: none; cursor: pointer; border: none;
  }}
  .primary {{ background: #67b279; color: #0b160e; }}
  .primary:hover {{ background: #74c487; }}
  .danger {{ background: transparent; color: #fca5a5; border: 1px solid rgba(229,83,75,0.4); }}
  .danger:hover {{ background: rgba(229,83,75,0.12); }}
  .meta {{ margin-top: 22px; font-size: 12px; color: #8b949e; }}
</style>
</head>
<body>
  <div class="card">
    <svg class="shield" viewBox="0 0 64 64" fill="none">
      <path d="M32 6L10 15v16c0 14.2 9.4 24.4 22 27 12.6-2.6 22-12.8 22-27V15L32 6z" fill="#E5534B"/>
      <path d="M32 20v16M32 42h.02" stroke="#fff" stroke-width="4.5" stroke-linecap="round"/>
    </svg>
    <h1>此网站已被 AdGod 浏览安全拦截</h1>
    <p>检测到目标域名 <strong>{safe_domain}</strong> 位于恶意软件、钓鱼或高危挖矿黑名单中。为了保护您的隐私与设备安全，本次访问已被阻止。</p>
    <div class="url">{safe_url}</div>
    <div class="actions">
      <button class="btn primary" onclick="history.length > 1 ? history.back() : window.close()">返回安全页面</button>
      <a class="btn danger" href="/__adgod_bypass?token={token}&amp;target={encoded_target}">仍然访问（临时放行 15 分钟）</a>
    </div>
    <div class="meta">由 AdGod 浏览安全引擎提供防护</div>
  </div>
</body>
</html>"##
        )
    }
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_threat_and_honors_bypass_token() {
        let tmp = std::env::temp_dir().join(format!("rg_bs_test_{}", Uuid::new_v4()));
        let _ = fs::create_dir_all(tmp.join("filters"));
        let bs = BrowsingSecurityEngine::new(&tmp);
        assert!(bs.threat_count() >= 10);
        assert!(bs.is_threat("test-malware.adgod.local"));
        assert!(bs.is_threat("sub.coinhive.com"));
        assert!(!bs.is_threat("example.com"));

        let html = bs.render_warning_html("test-malware.adgod.local", "http://test-malware.adgod.local/x");
        assert!(html.contains("AdGod"));
        assert!(html.contains("/__adgod_bypass?token="));

        let token = bs.create_bypass_token("test-malware.adgod.local");
        assert_eq!(
            bs.redeem_bypass_token(&token).as_deref(),
            Some("test-malware.adgod.local")
        );
        assert!(!bs.is_threat("test-malware.adgod.local"));
        let _ = fs::remove_dir_all(&tmp);
    }
}
