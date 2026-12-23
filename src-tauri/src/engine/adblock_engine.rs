use crate::config::models::{AppSettings, FilterCategory};
use adblock::engine::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request as AdblockRequest;
use arc_swap::ArcSwap;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

pub const STARTER_FILTERS: &str = include_str!("../../assets/starter_filters.txt");

// Compile-time guarantee that adblock::Engine is Send + Sync (single-thread feature disabled).
const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Engine>();
};

#[derive(Debug, Clone)]
pub struct AdblockDecision {
    pub blocked: bool,
    pub is_tracker: bool,
    pub rule: Option<String>,
    pub filter_list: Option<String>,
    pub exception: Option<String>,
}

struct CompiledAdblock {
    engine: Engine,
    rule_count: usize,
    source_meta: HashMap<usize, (String, bool)>, // source_index -> (filter_list_name, is_privacy)
    domain_cosmetics: Vec<(Vec<String>, String, bool)>, // (domains, selector, is_exception)
    allowlist: Vec<String>,
    allowlist_inverted: bool,
}

#[derive(Clone)]
pub struct AdblockManager {
    inner: Arc<ArcSwap<CompiledAdblock>>,
}

impl AdblockManager {
    pub fn new(settings: &AppSettings, data_dir: &Path) -> Self {
        let compiled = Self::compile(settings, data_dir, true);
        Self {
            inner: Arc::new(ArcSwap::from_pointee(compiled)),
        }
    }

    pub fn new_fast(settings: &AppSettings) -> Self {
        let dummy = Path::new(".");
        let compiled = Self::compile(settings, dummy, false);
        Self {
            inner: Arc::new(ArcSwap::from_pointee(compiled)),
        }
    }

    pub fn has_downloaded_external_filters(settings: &AppSettings, data_dir: &Path) -> bool {
        settings.ad_blocker.subscriptions.iter().any(|sub| {
            sub.enabled
                && !sub.builtin
                && !sub.url.starts_with("builtin://")
                && data_dir
                    .join("filters")
                    .join(format!("{}.txt", sub.id))
                    .exists()
        })
    }

    pub fn reload(&self, settings: &AppSettings, data_dir: &Path) -> usize {
        let compiled = Self::compile(settings, data_dir, true);
        let count = compiled.rule_count;
        self.inner.store(Arc::new(compiled));
        count
    }

    pub fn total_rules(&self) -> usize {
        self.inner.load().rule_count
    }

    pub fn count_rules(text: &str) -> usize {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('!') && !l.starts_with('['))
            .count()
    }

    fn compile(settings: &AppSettings, data_dir: &Path, include_external: bool) -> CompiledAdblock {
        let mut filter_set = FilterSet::new(true);
        let mut source_meta: HashMap<usize, (String, bool)> = HashMap::new();
        let mut domain_cosmetics: Vec<(Vec<String>, String, bool)> = Vec::new();
        let mut total_rules = 0usize;
        let opts = ParseOptions::default();

        for sub in &settings.ad_blocker.subscriptions {
            if !sub.enabled {
                continue;
            }
            let content = if sub.builtin || sub.url.starts_with("builtin://") {
                Some(STARTER_FILTERS.to_string())
            } else if include_external {
                let file_path = data_dir.join("filters").join(format!("{}.txt", sub.id));
                fs::read_to_string(file_path).ok()
            } else {
                None
            };
            let Some(text) = content else {
                continue;
            };
            if sub.builtin || sub.url.starts_with("builtin://") {
                collect_domain_cosmetics(&text, &mut domain_cosmetics);
            }
            total_rules += Self::count_rules(&text);
            let is_privacy = sub.category == FilterCategory::Privacy;
            let rec = filter_set.add_filter_list(text, opts);
            source_meta.insert(rec.source_index, (sub.name.clone(), is_privacy));
        }

        // User rules take highest priority semantics via Adblock Engine exception handling
        let user_text = settings
            .ad_blocker
            .user_rules
            .iter()
            .filter(|u| u.enabled)
            .map(|u| u.rule.trim())
            .filter(|l| !l.is_empty() && !l.starts_with('!'))
            .collect::<Vec<_>>()
            .join("\n");
        if !user_text.is_empty() {
            collect_domain_cosmetics(&user_text, &mut domain_cosmetics);
            total_rules += Self::count_rules(&user_text);
            let rec = filter_set.add_filter_list(user_text, opts);
            source_meta.insert(rec.source_index, ("用户规则".to_string(), false));
        }

        let engine = Engine::new_with_filter_set(filter_set);
        let allowlist = settings
            .ad_blocker
            .allowlist
            .iter()
            .map(|d| d.trim().trim_start_matches("*.").to_ascii_lowercase())
            .filter(|d| !d.is_empty())
            .collect();

        CompiledAdblock {
            engine,
            rule_count: total_rules,
            source_meta,
            domain_cosmetics,
            allowlist,
            allowlist_inverted: settings.ad_blocker.allowlist_inverted,
        }
    }

    fn host_matches_allowlist(host: &str, allowlist: &[String]) -> bool {
        let lower = host.trim().trim_end_matches('.').to_ascii_lowercase();
        allowlist
            .iter()
            .any(|entry| lower == *entry || lower.ends_with(&format!(".{entry}")))
    }

    pub fn is_domain_allowlisted(&self, source_host: &str, req_host: &str) -> bool {
        let state = self.inner.load();
        if state.allowlist.is_empty() && !state.allowlist_inverted {
            return false;
        }
        let target = if !source_host.is_empty() {
            source_host
        } else {
            req_host
        };
        let in_list = Self::host_matches_allowlist(target, &state.allowlist)
            || Self::host_matches_allowlist(req_host, &state.allowlist);
        if state.allowlist_inverted {
            !in_list
        } else {
            in_list
        }
    }

    pub fn check_request(
        &self,
        url: &str,
        source_url: &str,
        request_type: &str,
        method: &str,
        source_host: &str,
        req_host: &str,
    ) -> AdblockDecision {
        let state = self.inner.load();

        // Allowlist check
        if !state.allowlist.is_empty() || state.allowlist_inverted {
            let target = if !source_host.is_empty() {
                source_host
            } else {
                req_host
            };
            let in_list = Self::host_matches_allowlist(target, &state.allowlist)
                || Self::host_matches_allowlist(req_host, &state.allowlist);
            let skip = if state.allowlist_inverted {
                !in_list
            } else {
                in_list
            };
            if skip {
                return AdblockDecision {
                    blocked: false,
                    is_tracker: false,
                    rule: None,
                    filter_list: Some("白名单".to_string()),
                    exception: Some("Allowlisted domain".to_string()),
                };
            }
        }

        let effective_source = if source_url.is_empty() { url } else { source_url };
        let Ok(req) = AdblockRequest::new(url, effective_source, request_type, method) else {
            return AdblockDecision {
                blocked: false,
                is_tracker: false,
                rule: None,
                filter_list: None,
                exception: None,
            };
        };

        let result = state.engine.check_network_request(&req);
        if let Some(exc) = result.exception {
            let exc_raw = exc.raw_line.clone().unwrap_or_else(|| exc.to_string());
            let source = exc
                .source_location
                .as_ref()
                .and_then(|loc| state.source_meta.get(&(loc.source_index as usize)))
                .map(|(n, _)| n.clone());
            return AdblockDecision {
                blocked: false,
                is_tracker: false,
                rule: Some(exc_raw.clone()),
                filter_list: source,
                exception: Some(exc_raw),
            };
        }

        if let Some(flt) = result.filter {
            let rule_raw = flt.raw_line.clone().unwrap_or_else(|| flt.to_string());
            let (filter_list, list_is_privacy) = flt
                .source_location
                .as_ref()
                .and_then(|loc| state.source_meta.get(&(loc.source_index as usize)))
                .cloned()
                .unwrap_or_else(|| ("AdGod 规则引擎".to_string(), false));
            let is_tracker = list_is_privacy || looks_like_tracker(url, Some(&rule_raw));
            return AdblockDecision {
                blocked: true,
                is_tracker,
                rule: Some(rule_raw),
                filter_list: Some(filter_list),
                exception: None,
            };
        }

        AdblockDecision {
            blocked: false,
            is_tracker: false,
            rule: None,
            filter_list: None,
            exception: None,
        }
    }

    pub fn get_cosmetic_css(&self, url: &str) -> (Vec<String>, String) {
        let state = self.inner.load();
        let res = state.engine.url_cosmetic_resources(url);
        let selectors: Vec<String> = res.hide_selectors.into_iter().collect();
        (selectors, res.injected_script)
    }

    pub fn get_domain_cosmetic_selectors(&self, host: &str) -> Vec<String> {
        let clean = host.trim().trim_end_matches('.').to_ascii_lowercase();
        let state = self.inner.load();
        let mut active: Vec<String> = Vec::new();
        let mut exceptions: std::collections::HashSet<String> = std::collections::HashSet::new();

        for (domains, selector, is_exception) in &state.domain_cosmetics {
            let matches_host = domains.is_empty()
                || domains
                    .iter()
                    .any(|d| clean == *d || clean.ends_with(&format!(".{d}")));
            if !matches_host {
                continue;
            }
            if *is_exception {
                exceptions.insert(selector.clone());
            } else if !active.contains(selector) {
                active.push(selector.clone());
            }
        }
        active.retain(|s| !exceptions.contains(s));
        active
    }
}

fn collect_domain_cosmetics(text: &str, out: &mut Vec<(Vec<String>, String, bool)>) {
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('!') {
            continue;
        }
        if let Some(idx) = line.find("#@#") {
            let domains: Vec<String> = line[..idx]
                .split(',')
                .map(|d| d.trim().to_ascii_lowercase())
                .filter(|d| !d.is_empty())
                .collect();
            let selector = line[idx + 3..].trim().to_string();
            if !selector.is_empty() {
                out.push((domains, selector, true));
            }
        } else if let Some(idx) = line.find("##") {
            let domains_raw = line[..idx].trim();
            if domains_raw.is_empty() {
                continue;
            }
            let domains: Vec<String> = domains_raw
                .split(',')
                .map(|d| d.trim().to_ascii_lowercase())
                .filter(|d| !d.is_empty())
                .collect();
            let selector = line[idx + 2..].trim().to_string();
            if !selector.is_empty() {
                out.push((domains, selector, false));
            }
        }
    }
}

fn looks_like_tracker(url: &str, rule: Option<&str>) -> bool {
    let u = url.to_ascii_lowercase();
    let r = rule.unwrap_or("").to_ascii_lowercase();
    const KEYWORDS: &[&str] = &[
        "analytics",
        "tracking",
        "tracker",
        "telemetry",
        "pixel",
        "beacon",
        "hm.baidu",
        "mmstat",
        "umeng",
        "cnzz",
        "hotjar",
        "mixpanel",
        "amplitude",
        "scorecardresearch",
        "clarity.ms",
        "bugly",
        "sentry",
        "growingio",
        "sensorsdata",
        "talkingdata",
    ];
    KEYWORDS.iter().any(|k| u.contains(k) || r.contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::models::UserRuleEntry;
    use uuid::Uuid;

    #[test]
    fn blocks_ads_respects_allowlist_and_hot_reloads() {
        let tmp = std::env::temp_dir().join(format!("rg_ab_test_{}", Uuid::new_v4()));
        let _ = fs::create_dir_all(tmp.join("filters"));
        let mut settings = AppSettings::default();
        let manager = AdblockManager::new(&settings, &tmp);
        assert!(manager.total_rules() > 100);

        // Ad blocked
        let d1 = manager.check_request(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com/",
            "script",
            "GET",
            "example.com",
            "pagead2.googlesyndication.com",
        );
        assert!(d1.blocked);
        assert!(d1.rule.is_some());

        // Tracker blocked and classified
        let d2 = manager.check_request(
            "https://www.google-analytics.com/analytics.js",
            "https://example.com/",
            "script",
            "GET",
            "example.com",
            "www.google-analytics.com",
        );
        assert!(d2.blocked);
        assert!(d2.is_tracker);

        // Normal request allowed
        let d3 = manager.check_request(
            "https://example.com/app.js",
            "https://example.com/",
            "script",
            "GET",
            "example.com",
            "example.com",
        );
        assert!(!d3.blocked);

        // Cosmetic CSS selectors present
        let (sels, _) = manager.get_cosmetic_css("https://example.com/index.html");
        assert!(sels
            .iter()
            .any(|s| s.contains(".ad-banner") || s.contains(".adsbygoogle")));

        // Hot reload with allowlist exception
        settings.ad_blocker.allowlist.push("example.com".into());
        settings.ad_blocker.user_rules.push(UserRuleEntry {
            id: "u1".into(),
            rule: "||custom-blocked.test^".into(),
            enabled: true,
            comment: None,
        });
        manager.reload(&settings, &tmp);

        let d4 = manager.check_request(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com/",
            "script",
            "GET",
            "example.com",
            "pagead2.googlesyndication.com",
        );
        assert!(!d4.blocked);

        let d5 = manager.check_request(
            "https://custom-blocked.test/ad.js",
            "https://other.org/",
            "script",
            "GET",
            "other.org",
            "custom-blocked.test",
        );
        assert!(d5.blocked);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn blocks_huang1111_monetag_ads_and_cosmetic_rules() {
        let tmp = std::env::temp_dir().join(format!("rg_h1111_test_{}", Uuid::new_v4()));
        let _ = fs::create_dir_all(tmp.join("filters"));
        let settings = AppSettings::default();
        let manager = AdblockManager::new(&settings, &tmp);

        let blocked_cases = [
            ("https://nap5k.com/tag.min.js", "script"),
            ("https://n6wxm.com/vignette.min.js", "script"),
            ("https://my.rtmark.net/gid.js", "xmlhttprequest"),
            ("https://ldrws.com/401/12534525?oo=1", "xmlhttprequest"),
            ("https://ldrws.com/500/12534525", "xmlhttprequest"),
            ("https://ldrws.com/impression/abc", "image"),
            ("https://jhnwr.com/400/10209829", "xmlhttprequest"),
            ("https://aichouphaugn.com/www/images/ad.png", "image"),
            // Rotated unknown third-party domains matching generic rules
            ("https://random-ad-cdn.example/vignette.min.js", "script"),
            ("https://rotated-zone.example/tag.min.js", "script"),
            ("https://rotated-zone.example/500/99999999", "xmlhttprequest"),
            ("https://rotated-zone.example/impression/xyz", "image"),
        ];
        for (url, rtype) in blocked_cases {
            let host = url::Url::parse(url).unwrap().host_str().unwrap().to_string();
            let d = manager.check_request(
                url,
                "https://pan.huang1111.cn/login",
                rtype,
                "GET",
                "pan.huang1111.cn",
                &host,
            );
            assert!(d.blocked, "Expected blocked: {url} ({rtype})");
        }

        // Legitimate first-party requests stay allowed
        let ok = manager.check_request(
            "https://pan.huang1111.cn/api/v3/site/config",
            "https://pan.huang1111.cn/login",
            "xmlhttprequest",
            "GET",
            "pan.huang1111.cn",
            "pan.huang1111.cn",
        );
        assert!(!ok.blocked);

        let sels = manager.get_domain_cosmetic_selectors("pan.huang1111.cn");
        assert!(sels.iter().any(|s| s == "html > iframe"));
        assert!(sels.iter().any(|s| s == "body > iframe[style*=\"2147483647\"]"));
        assert!(sels.iter().any(|s| s == "[data-cloudreve-ad-control]"));
        assert!(sels.iter().any(|s| s == "[data-cloudreve-vignette-frame]"));
        assert!(sels.iter().any(|s| s == "[class*=\"cloudreve-ad-region\"]"));
        assert!(sels.iter().any(|s| s == "meta#cloudreve-vignette-original"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
