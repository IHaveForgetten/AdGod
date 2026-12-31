use crate::config::models::DnsRewrite;
use arc_swap::ArcSwap;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RewriteAnswer {
    Ip(IpAddr),
    Cname(String),
}

struct RewriteTable {
    exact: HashMap<String, Vec<RewriteAnswer>>,
    wildcards: Vec<(String, Vec<RewriteAnswer>)>, // suffix without leading "*."
}

#[derive(Clone)]
pub struct RewriteEngine {
    inner: Arc<ArcSwap<RewriteTable>>,
}

impl RewriteEngine {
    pub fn new(rewrites: &[DnsRewrite]) -> Self {
        Self {
            inner: Arc::new(ArcSwap::from_pointee(Self::compile(rewrites))),
        }
    }

    pub fn reload(&self, rewrites: &[DnsRewrite]) {
        self.inner.store(Arc::new(Self::compile(rewrites)));
    }

    fn parse_answer(raw: &str) -> Option<RewriteAnswer> {
        let t = raw.trim().trim_end_matches('.');
        if t.is_empty() {
            return None;
        }
        if let Ok(ip) = t.parse::<IpAddr>() {
            Some(RewriteAnswer::Ip(ip))
        } else {
            Some(RewriteAnswer::Cname(t.to_ascii_lowercase()))
        }
    }

    fn compile(rewrites: &[DnsRewrite]) -> RewriteTable {
        let mut exact: HashMap<String, Vec<RewriteAnswer>> = HashMap::new();
        let mut wildcard_map: HashMap<String, Vec<RewriteAnswer>> = HashMap::new();

        for rw in rewrites {
            if !rw.enabled {
                continue;
            }
            let dom = rw.domain.trim().trim_end_matches('.').to_ascii_lowercase();
            let Some(ans) = Self::parse_answer(&rw.answer) else {
                continue;
            };
            if let Some(suffix) = dom.strip_prefix("*.") {
                if !suffix.is_empty() {
                    wildcard_map
                        .entry(suffix.to_string())
                        .or_default()
                        .push(ans);
                }
            } else if !dom.is_empty() {
                exact.entry(dom).or_default().push(ans);
            }
        }

        // Longest suffix first so *.sub.lan wins over *.lan
        let mut wildcards: Vec<(String, Vec<RewriteAnswer>)> = wildcard_map.into_iter().collect();
        wildcards.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

        RewriteTable { exact, wildcards }
    }

    pub fn lookup(&self, domain: &str) -> Option<(String, Vec<RewriteAnswer>)> {
        let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();
        let table = self.inner.load();
        if let Some(answers) = table.exact.get(&clean) {
            return Some((clean, answers.clone()));
        }
        for (suffix, answers) in &table.wildcards {
            if clean == *suffix || clean.ends_with(&format!(".{suffix}")) {
                return Some((format!("*.{suffix}"), answers.clone()));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_exact_and_wildcard_longest_match() {
        let engine = RewriteEngine::new(&[
            DnsRewrite {
                domain: "nas.lan".into(),
                answer: "192.168.1.50".into(),
                enabled: true,
            },
            DnsRewrite {
                domain: "*.lan".into(),
                answer: "192.168.1.1".into(),
                enabled: true,
            },
            DnsRewrite {
                domain: "*.dev.lan".into(),
                answer: "192.168.1.99".into(),
                enabled: true,
            },
            DnsRewrite {
                domain: "alias.home".into(),
                answer: "nas.lan".into(),
                enabled: true,
            },
            DnsRewrite {
                domain: "disabled.lan".into(),
                answer: "10.0.0.1".into(),
                enabled: false,
            },
        ]);

        assert_eq!(
            engine.lookup("nas.lan").unwrap().1,
            vec![RewriteAnswer::Ip("192.168.1.50".parse().unwrap())]
        );
        assert_eq!(
            engine.lookup("app.dev.lan").unwrap(),
            (
                "*.dev.lan".to_string(),
                vec![RewriteAnswer::Ip("192.168.1.99".parse().unwrap())]
            )
        );
        assert_eq!(
            engine.lookup("router.lan").unwrap().1,
            vec![RewriteAnswer::Ip("192.168.1.1".parse().unwrap())]
        );
        assert_eq!(
            engine.lookup("alias.home").unwrap().1,
            vec![RewriteAnswer::Cname("nas.lan".into())]
        );
        assert_eq!(
            engine.lookup("disabled.lan").unwrap().1,
            vec![RewriteAnswer::Ip("192.168.1.1".parse().unwrap())]
        );
    }
}
