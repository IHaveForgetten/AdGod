use crate::config::models::{FilterListEntry, FilteringConfig};
use crate::config::ConfigStore;
use crate::dns::filter::{DnsFilterEngine, STARTER_DNS_FILTERS};
use chrono::Utc;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct FilterStore {
    work_dir: PathBuf,
    filters_dir: PathBuf,
}

impl FilterStore {
    pub fn new(work_dir: &Path) -> Self {
        let filters_dir = work_dir.join("filters");
        let _ = fs::create_dir_all(&filters_dir);
        Self {
            work_dir: work_dir.to_path_buf(),
            filters_dir,
        }
    }

    pub fn work_dir(&self) -> &Path {
        &self.work_dir
    }

    fn cache_path(&self, id: &str, is_whitelist: bool) -> PathBuf {
        let prefix = if is_whitelist { "wl_" } else { "bl_" };
        let safe_id: String = id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        self.filters_dir.join(format!("{prefix}{safe_id}.txt"))
    }

    /// Recompile the in-memory DNS filter engine from all enabled lists + user rules.
    /// Returns updated rule counts per list ID.
    pub fn compile_into(&self, filtering: &FilteringConfig, engine: &DnsFilterEngine) -> (usize, Vec<(String, usize)>) {
        let mut owned_sources: Vec<(String, String)> = Vec::new();
        let mut counts = Vec::new();

        for f in &filtering.filters {
            if !f.enabled {
                continue;
            }
            let content = if f.builtin || f.url.starts_with("builtin://") {
                Some(STARTER_DNS_FILTERS.to_string())
            } else {
                fs::read_to_string(self.cache_path(&f.id, false)).ok()
            };
            if let Some(text) = content {
                let c = DnsFilterEngine::count_rules(&text);
                counts.push((f.id.clone(), c));
                owned_sources.push((f.id.clone(), text));
            }
        }

        for f in &filtering.whitelist_filters {
            if !f.enabled {
                continue;
            }
            let content = fs::read_to_string(self.cache_path(&f.id, true)).ok();
            if let Some(text) = content {
                let c = DnsFilterEngine::count_rules(&text);
                counts.push((format!("whitelist:{}", f.id), c));
                owned_sources.push((format!("whitelist:{}", f.id), text));
            }
        }

        if !filtering.user_rules.is_empty() {
            let joined = filtering.user_rules.join("\n");
            let c = DnsFilterEngine::count_rules(&joined);
            counts.push(("user".to_string(), c));
            owned_sources.push(("user".to_string(), joined));
        }

        if !filtering.synced_allowlist.is_empty() {
            let rules: Vec<String> = filtering
                .synced_allowlist
                .iter()
                .filter_map(|d| normalize_allowlist_domain(d))
                .map(|d| format!("@@||{d}^"))
                .collect();
            if !rules.is_empty() {
                let joined = rules.join("\n");
                let c = DnsFilterEngine::count_rules(&joined);
                counts.push(("synced-allowlist".to_string(), c));
                owned_sources.push(("synced-allowlist".to_string(), joined));
            }
        }

        let refs: Vec<(&str, &str)> = owned_sources
            .iter()
            .map(|(id, text)| (id.as_str(), text.as_str()))
            .collect();
        let total = engine.reload(&refs);
        (total, counts)
    }

    pub fn remove_cached_file(&self, id: &str, is_whitelist: bool) {
        let _ = fs::remove_file(self.cache_path(id, is_whitelist));
    }

    pub async fn refresh_all(
        &self,
        config: &ConfigStore,
        engine: &DnsFilterEngine,
        whitelist_only: bool,
    ) -> Result<(usize, usize), String> {
        let cfg = config.snapshot();
        let proxy_url = {
            let p = cfg.dns.upstream_proxy.trim();
            if p.is_empty() { None } else { Some(p.to_string()) }
        };
        let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(20));
        if let Some(ref p) = proxy_url {
            if let Ok(proxy) = reqwest::Proxy::all(p) {
                builder = builder.proxy(proxy);
            }
        }
        let client = builder
            .user_agent(format!("AdGodHome/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;

        let mut updated_lists = 0usize;
        let mut updated_block: Vec<FilterListEntry> = cfg.filtering.filters.clone();
        let mut updated_wl: Vec<FilterListEntry> = cfg.filtering.whitelist_filters.clone();

        if !whitelist_only {
            for f in &mut updated_block {
                if !f.enabled {
                    continue;
                }
                if f.builtin || f.url.starts_with("builtin://") {
                    f.rules_count = DnsFilterEngine::count_rules(STARTER_DNS_FILTERS);
                    f.last_updated = Some("内置".to_string());
                    f.last_error = None;
                    continue;
                }
                match download_list(&client, &f.url, f.etag.as_deref()).await {
                    Ok(DownloadResult::NotModified) => {
                        f.last_updated = Some(Utc::now().to_rfc3339());
                        f.last_error = None;
                    }
                    Ok(DownloadResult::Content { body, etag }) => {
                        let path = self.cache_path(&f.id, false);
                        if fs::write(&path, body.as_bytes()).is_ok() {
                            f.rules_count = DnsFilterEngine::count_rules(&body);
                            f.etag = etag;
                            f.last_updated = Some(Utc::now().to_rfc3339());
                            f.last_error = None;
                            updated_lists += 1;
                        }
                    }
                    Err(e) => {
                        f.last_error = Some(e);
                    }
                }
            }
        }

        for f in &mut updated_wl {
            if !f.enabled {
                continue;
            }
            match download_list(&client, &f.url, f.etag.as_deref()).await {
                Ok(DownloadResult::NotModified) => {
                    f.last_updated = Some(Utc::now().to_rfc3339());
                    f.last_error = None;
                }
                Ok(DownloadResult::Content { body, etag }) => {
                    let path = self.cache_path(&f.id, true);
                    if fs::write(&path, body.as_bytes()).is_ok() {
                        f.rules_count = DnsFilterEngine::count_rules(&body);
                        f.etag = etag;
                        f.last_updated = Some(Utc::now().to_rfc3339());
                        f.last_error = None;
                        updated_lists += 1;
                    }
                }
                Err(e) => {
                    f.last_error = Some(e);
                }
            }
        }

        let saved = config
            .update(|c| {
                if !whitelist_only {
                    c.filtering.filters = updated_block;
                }
                c.filtering.whitelist_filters = updated_wl;
            })
            .await?;

        let (total_rules, _) = self.compile_into(&saved.filtering, engine);
        Ok((updated_lists, total_rules))
    }
}

pub fn normalize_allowlist_domain(raw: &str) -> Option<String> {
    let mut d = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    while let Some(rest) = d.strip_prefix("*.") {
        d = rest.to_string();
    }
    if d.is_empty()
        || !d.contains('.')
        || d.len() > 253
        || d.starts_with('.')
        || d.contains("..")
        || d.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\' | '^' | '|' | '$' | '*' | '?' | '#')
        })
    {
        return None;
    }
    Some(d)
}

enum DownloadResult {
    NotModified,
    Content { body: String, etag: Option<String> },
}

async fn download_list(
    client: &reqwest::Client,
    url: &str,
    etag: Option<&str>,
) -> Result<DownloadResult, String> {
    let mut req = client.get(url);
    if let Some(tag) = etag {
        if !tag.is_empty() {
            req = req.header("If-None-Match", tag);
        }
    }
    let resp = req.send().await.map_err(|e| format!("Download failed: {e}"))?;
    if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(DownloadResult::NotModified);
    }
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let new_etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let body = resp.text().await.map_err(|e| format!("Read body failed: {e}"))?;
    Ok(DownloadResult::Content {
        body,
        etag: new_etag,
    })
}
