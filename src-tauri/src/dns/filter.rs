use crate::config::models::DnsSettings;
use arc_swap::ArcSwap;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

pub const STARTER_DNS_FILTERS: &str = include_str!("../../assets/starter_dns_filters.txt");

#[derive(Default)]
struct DnsFilterRules {
    blocked: HashSet<String>,
    allowed: HashSet<String>,
    rule_count: usize,
}

#[derive(Clone)]
pub struct DnsFilterEngine {
    inner: Arc<ArcSwap<DnsFilterRules>>,
}

impl DnsFilterEngine {
    pub fn new(settings: &DnsSettings, data_dir: &Path) -> Self {
        let rules = Self::compile(settings, data_dir);
        Self {
            inner: Arc::new(ArcSwap::from_pointee(rules)),
        }
    }

    pub fn reload(&self, settings: &DnsSettings, data_dir: &Path) -> usize {
        let rules = Self::compile(settings, data_dir);
        let count = rules.rule_count;
        self.inner.store(Arc::new(rules));
        count
    }

    pub fn rule_count(&self) -> usize {
        self.inner.load().rule_count
    }

    fn parse_line(line: &str, rules: &mut DnsFilterRules) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('#') {
            return;
        }
        if let Some(rest) = trimmed.strip_prefix("@@||") {
            let domain = rest.split('^').next().unwrap_or("").trim().to_ascii_lowercase();
            if domain.contains('.') {
                rules.allowed.insert(domain);
                rules.rule_count += 1;
            }
            return;
        }
        if let Some(rest) = trimmed.strip_prefix("||") {
            let domain = rest.split('^').next().unwrap_or("").trim().to_ascii_lowercase();
            if domain.contains('.') {
                rules.blocked.insert(domain);
                rules.rule_count += 1;
            }
            return;
        }
        if let Some(rest) = trimmed
            .strip_prefix("0.0.0.0 ")
            .or_else(|| trimmed.strip_prefix("127.0.0.1 "))
        {
            let domain = rest
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if domain.contains('.') && domain != "localhost" {
                rules.blocked.insert(domain);
                rules.rule_count += 1;
            }
            return;
        }
        // Plain domain rule
        let plain = trimmed.trim_end_matches('^').to_ascii_lowercase();
        if plain.contains('.') && !plain.contains(' ') && !plain.contains('/') {
            rules.blocked.insert(plain);
            rules.rule_count += 1;
        }
    }

    fn compile(settings: &DnsSettings, data_dir: &Path) -> DnsFilterRules {
        let mut rules = DnsFilterRules::default();
        for list in &settings.dns_filters {
            if !list.enabled {
                continue;
            }
            let text = if list.builtin || list.url.starts_with("builtin://") {
                Some(STARTER_DNS_FILTERS.to_string())
            } else {
                fs::read_to_string(data_dir.join("filters").join(format!("dns_{}.txt", list.id))).ok()
            };
            if let Some(content) = text {
                for line in content.lines() {
                    Self::parse_line(line, &mut rules);
                }
            }
        }
        for line in &settings.dns_user_rules {
            Self::parse_line(line, &mut rules);
        }
        rules
    }

    fn matches_suffix(domain: &str, set: &HashSet<String>) -> Option<String> {
        if set.contains(domain) {
            return Some(domain.to_string());
        }
        let mut rem = domain;
        while let Some(pos) = rem.find('.') {
            rem = &rem[pos + 1..];
            if set.contains(rem) {
                return Some(rem.to_string());
            }
        }
        None
    }

    /// Returns Some(matched_rule) if blocked, None if allowed.
    pub fn check_domain(&self, domain: &str) -> Option<String> {
        let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();
        let rules = self.inner.load();
        if Self::matches_suffix(&clean, &rules.allowed).is_some() {
            return None;
        }
        Self::matches_suffix(&clean, &rules.blocked).map(|m| format!("||{m}^"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn dns_filter_matches_suffix_and_exceptions() {
        let tmp = std::env::temp_dir().join(format!("rg_dns_test_{}", Uuid::new_v4()));
        let _ = fs::create_dir_all(tmp.join("filters"));
        let mut cfg = DnsSettings::default();
        cfg.dns_user_rules.push("@@||safe.doubleclick.net^".into());
        cfg.dns_user_rules.push("0.0.0.0 evil-ads.example".into());
        let engine = DnsFilterEngine::new(&cfg, &tmp);

        assert_eq!(
            engine.check_domain("sub.doubleclick.net").as_deref(),
            Some("||doubleclick.net^")
        );
        assert_eq!(engine.check_domain("safe.doubleclick.net"), None);
        assert_eq!(
            engine.check_domain("evil-ads.example").as_deref(),
            Some("||evil-ads.example^")
        );
        assert_eq!(engine.check_domain("rust-lang.org"), None);
        let _ = fs::remove_dir_all(&tmp);
    }
}
