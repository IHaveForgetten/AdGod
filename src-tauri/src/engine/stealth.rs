use crate::config::models::StealthSettings;
use hyper::header::{HeaderMap, HeaderValue, COOKIE, DNT, REFERER, SET_COOKIE, USER_AGENT};
use std::collections::HashSet;
use url::Url;

const SEARCH_HOSTS: &[&str] = &[
    "google.com",
    "bing.com",
    "baidu.com",
    "duckduckgo.com",
    "yahoo.com",
    "yandex.ru",
    "sogou.com",
    "so.com",
];

fn is_search_engine(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    SEARCH_HOSTS
        .iter()
        .any(|s| lower == *s || lower.ends_with(&format!(".{s}")))
}

fn registrable_root(host: &str) -> String {
    let clean = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let parts: Vec<&str> = clean.split('.').collect();
    if parts.len() >= 2 {
        format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1])
    } else {
        clean
    }
}

pub fn is_third_party(req_host: &str, source_host: &str) -> bool {
    if source_host.is_empty() || req_host.is_empty() {
        return false;
    }
    registrable_root(req_host) != registrable_root(source_host)
}

pub fn apply_request_stealth(
    full_url: &mut String,
    headers: &mut HeaderMap,
    req_host: &str,
    source_host: &str,
    cfg: &StealthSettings,
) -> Vec<String> {
    let mut actions = Vec::new();
    if !cfg.enabled {
        return actions;
    }

    // 1. Strip tracking URL query parameters
    if cfg.strip_tracking_params && !cfg.tracking_params.is_empty() {
        if let Ok(mut parsed) = Url::parse(full_url) {
            if parsed.query().is_some() {
                let deny: HashSet<String> = cfg
                    .tracking_params
                    .iter()
                    .map(|p| p.trim().to_ascii_lowercase())
                    .filter(|p| !p.is_empty())
                    .collect();
                let mut kept: Vec<(String, String)> = Vec::new();
                let mut stripped: Vec<String> = Vec::new();
                for (k, v) in parsed.query_pairs() {
                    let kl = k.to_ascii_lowercase();
                    if deny.contains(&kl) {
                        stripped.push(k.into_owned());
                    } else {
                        kept.push((k.into_owned(), v.into_owned()));
                    }
                }
                if !stripped.is_empty() {
                    if kept.is_empty() {
                        parsed.set_query(None);
                    } else {
                        let mut qp = parsed.query_pairs_mut();
                        qp.clear();
                        for (k, v) in kept {
                            qp.append_pair(&k, &v);
                        }
                    }
                    *full_url = parsed.to_string();
                    actions.push(format!(
                        "Stripped {} tracking param(s): {}",
                        stripped.len(),
                        stripped.join(", ")
                    ));
                }
            }
        }
    }

    // 2. Send DNT & Sec-GPC signals
    if cfg.send_dnt {
        headers.insert(DNT, HeaderValue::from_static("1"));
        headers.insert(
            hyper::header::HeaderName::from_static("sec-gpc"),
            HeaderValue::from_static("1"),
        );
        actions.push("Added DNT & Sec-GPC headers".into());
    }

    // 3. Hide Referer for search queries or third-party requests
    if let Some(ref_val) = headers.get(REFERER).and_then(|v| v.to_str().ok()).map(String::from) {
        if let Ok(ref_url) = Url::parse(&ref_val) {
            let ref_host = ref_url.host_str().unwrap_or("");
            if cfg.hide_search_queries && is_search_engine(ref_host) {
                headers.remove(REFERER);
                actions.push("Hidden search query Referer".into());
            } else if cfg.hide_referer && is_third_party(req_host, ref_host) {
                if let Ok(origin_only) = HeaderValue::from_str(&format!(
                    "{}://{}/",
                    ref_url.scheme(),
                    ref_host
                )) {
                    headers.insert(REFERER, origin_only);
                    actions.push("Trimmed 3rd-party Referer to origin".into());
                }
            }
        }
    }

    // 4. Strip X-Client-Data (Chrome telemetry header)
    if cfg.strip_x_client_data && headers.remove("x-client-data").is_some() {
        actions.push("Removed X-Client-Data header".into());
    }

    // 5. Spoof User-Agent
    if cfg.spoof_user_agent && !cfg.custom_user_agent.trim().is_empty() {
        if let Ok(ua) = HeaderValue::from_str(cfg.custom_user_agent.trim()) {
            headers.insert(USER_AGENT, ua);
            actions.push("Spoofed User-Agent".into());
        }
    }

    // 6. Strip outgoing Cookie header on strict third-party subresources when TTL == 0
    if cfg.self_destruct_third_party_cookies
        && cfg.third_party_cookie_ttl_minutes == 0
        && is_third_party(req_host, source_host)
        && headers.remove(COOKIE).is_some()
    {
        actions.push("Blocked 3rd-party outgoing Cookie".into());
    }

    actions
}

pub fn apply_response_stealth(
    headers: &mut HeaderMap,
    req_host: &str,
    source_host: &str,
    cfg: &StealthSettings,
) -> Vec<String> {
    let mut actions = Vec::new();
    if !cfg.enabled || !cfg.self_destruct_third_party_cookies {
        return actions;
    }
    if !is_third_party(req_host, source_host) {
        return actions;
    }
    let existing: Vec<HeaderValue> = headers.get_all(SET_COOKIE).iter().cloned().collect();
    if existing.is_empty() {
        return actions;
    }

    if cfg.third_party_cookie_ttl_minutes == 0 {
        headers.remove(SET_COOKIE);
        actions.push(format!("Removed {} 3rd-party Set-Cookie header(s)", existing.len()));
    } else {
        let max_age = cfg.third_party_cookie_ttl_minutes.saturating_mul(60);
        headers.remove(SET_COOKIE);
        for val in existing.iter() {
            if let Ok(s) = val.to_str() {
                let parts: Vec<&str> = s
                    .split(';')
                    .filter(|p| {
                        let pl = p.trim().to_ascii_lowercase();
                        !pl.starts_with("max-age=") && !pl.starts_with("expires=")
                    })
                    .collect();
                let updated = format!("{}; Max-Age={}", parts.join(";"), max_age);
                if let Ok(hv) = HeaderValue::from_str(&updated) {
                    headers.append(SET_COOKIE, hv);
                }
            }
        }
        actions.push(format!(
            "Limited 3rd-party Set-Cookie TTL to {} min",
            cfg.third_party_cookie_ttl_minutes
        ));
    }

    actions
}

pub fn webrtc_blocker_script() -> &'static str {
    r#"(function(){
  try {
    var noop = function() {
      throw new DOMException('WebRTC blocked by AdGod Stealth Mode', 'SecurityError');
    };
    if (typeof window !== 'undefined') {
      ['RTCPeerConnection', 'webkitRTCPeerConnection', 'mozRTCPeerConnection'].forEach(function(k) {
        if (k in window) {
          try {
            Object.defineProperty(window, k, { value: noop, writable: false, configurable: false });
          } catch (e) { window[k] = noop; }
        }
      });
    }
  } catch (e) {}
})();"#
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tracking_params_and_headers() {
        let cfg = StealthSettings::default();
        let mut url = "https://example.com/page?id=42&utm_source=google&fbclid=abc&spm=1.2".into();
        let mut headers = HeaderMap::new();
        headers.insert(REFERER, HeaderValue::from_static("https://www.google.com/search?q=secret"));
        headers.insert("x-client-data", HeaderValue::from_static("telemetry"));
        headers.insert(COOKIE, HeaderValue::from_static("sid=123"));

        let actions = apply_request_stealth(&mut url, &mut headers, "example.com", "other.org", &cfg);
        assert_eq!(url, "https://example.com/page?id=42");
        assert!(headers.get(DNT).is_some());
        assert!(headers.get("sec-gpc").is_some());
        assert!(headers.get(REFERER).is_none());
        assert!(headers.get("x-client-data").is_none());
        assert!(headers.get(COOKIE).is_none());
        assert!(actions.len() >= 4);
    }

    #[test]
    fn clamps_third_party_set_cookie() {
        let mut cfg = StealthSettings::default();
        cfg.third_party_cookie_ttl_minutes = 5;
        let mut headers = HeaderMap::new();
        headers.append(
            SET_COOKIE,
            HeaderValue::from_static("track=1; Max-Age=31536000; Path=/"),
        );
        let actions = apply_response_stealth(&mut headers, "tracker.net", "site.com", &cfg);
        assert_eq!(actions.len(), 1);
        let out = headers.get(SET_COOKIE).unwrap().to_str().unwrap();
        assert!(out.contains("Max-Age=300"));
        assert!(!out.contains("31536000"));
    }
}
