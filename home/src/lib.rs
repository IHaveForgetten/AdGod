pub mod auth;
pub mod config;
pub mod dns;
pub mod storage;
pub mod tls;
pub mod web;

use crate::auth::AuthManager;
use crate::config::ConfigStore;
use crate::dns::cache::DnsCache;
use crate::dns::client::ClientRegistry;
use crate::dns::filter::DnsFilterEngine;
use crate::dns::listener::DnsServerManager;
use crate::dns::pipeline::DnsPipeline;
use crate::dns::ratelimit::RateLimiter;
use crate::dns::rewrite::RewriteEngine;
use crate::dns::upstream::UpstreamRouter;
use crate::storage::filter_store::FilterStore;
use crate::storage::querylog::QueryLogStore;
use crate::storage::stats_db::StatsDb;
use crate::tls::TlsManager;
use crate::web::AppState;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

pub fn create_app_state(config: ConfigStore, work_dir: &Path) -> Result<AppState, String> {
    let _ = std::fs::create_dir_all(work_dir);
    let snap = config.snapshot();

    let filter_store = Arc::new(FilterStore::new(work_dir));
    let filter_engine = DnsFilterEngine::new();
    filter_store.compile_into(&snap.filtering, &filter_engine);

    let rewrite = RewriteEngine::new(&snap.filtering.rewrites);
    let cache = DnsCache::new(
        snap.dns.cache_enabled,
        snap.dns.cache_size,
        snap.dns.cache_ttl_min,
        snap.dns.cache_ttl_max,
        snap.dns.cache_optimistic,
    );
    let upstream = UpstreamRouter::new(&snap.dns);
    let clients = ClientRegistry::new(&snap.clients);
    let ratelimit = RateLimiter::new(snap.dns.ratelimit, &snap.dns.ratelimit_whitelist);

    let stats_db = StatsDb::open(&work_dir.join("stats.db"))
        .map_err(|e| format!("Failed to open stats.db: {e}"))?;
    let querylog = QueryLogStore::open(work_dir.join("querylog.jsonl"), snap.querylog.size_memory);

    let tls = TlsManager::new();
    let _ = tls.reload_from_config(&snap.tls);

    let pipeline = DnsPipeline {
        config: config.clone(),
        filter: filter_engine,
        rewrite,
        cache,
        upstream,
        clients,
        ratelimit,
        stats_db,
        querylog,
    };

    let dns_server = DnsServerManager::new(pipeline.clone(), tls.clone());
    let auth = AuthManager::new();

    Ok(AppState {
        config,
        pipeline,
        dns_server,
        filter_store,
        tls,
        auth,
        web_reload: Arc::new(Notify::new()),
        webdav_lock: Arc::new(tokio::sync::Mutex::new(())),
    })
}

pub fn spawn_background_tasks(state: AppState, cancel: CancellationToken) {
    // Periodic flash-friendly flush (every 5 seconds)
    let st_flush = state.clone();
    let tok_flush = cancel.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        loop {
            tokio::select! {
                _ = tok_flush.cancelled() => {
                    st_flush.pipeline.stats_db.flush();
                    st_flush.pipeline.querylog.flush();
                    break;
                }
                _ = interval.tick() => {
                    st_flush.pipeline.stats_db.flush();
                    st_flush.pipeline.querylog.flush();
                }
            }
        }
    });

    // Periodic maintenance: ARP refresh, stats retention, querylog rotation, filter auto-update
    let st_maint = state.clone();
    let tok_maint = cancel.clone();
    tokio::spawn(async move {
        let mut arp_tick = tokio::time::interval(Duration::from_secs(60));
        let mut hour_tick = tokio::time::interval(Duration::from_secs(3600));
        let mut hours_elapsed = 0u32;
        loop {
            tokio::select! {
                _ = tok_maint.cancelled() => break,
                _ = arp_tick.tick() => {
                    st_maint.pipeline.clients.refresh_arp();
                }
                _ = hour_tick.tick() => {
                    let cfg = st_maint.config.snapshot();
                    st_maint.pipeline.stats_db.prune_older_than_days(cfg.statistics.interval_days);
                    st_maint.pipeline.querylog.rotate_if_large(8 * 1024 * 1024);
                    hours_elapsed = hours_elapsed.wrapping_add(1);
                    let interval_h = cfg.filtering.filter_update_interval_hours;
                    if interval_h > 0 && hours_elapsed % interval_h == 0 && cfg.initialized {
                        let _ = st_maint
                            .filter_store
                            .refresh_all(&st_maint.config, &st_maint.pipeline.filter, false)
                            .await;
                    }
                }
            }
        }
    });

    // Periodic WebDAV auto-backup (re-entrancy guarded with backoff on error)
    let st_dav = state.clone();
    let tok_dav = cancel.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        // Skip the very first immediate tick at boot to let listeners settle
        tick.tick().await;
        let mut last_failed_attempt: Option<tokio::time::Instant> = None;
        loop {
            tokio::select! {
                _ = tok_dav.cancelled() => break,
                _ = tick.tick() => {
                    let cfg = st_dav.config.snapshot();
                    let now = chrono::Utc::now();
                    if !crate::storage::webdav::should_run_auto_backup(
                        &cfg.webdav,
                        cfg.initialized,
                        now,
                    ) {
                        continue;
                    }
                    if let Some(prev_fail) = last_failed_attempt {
                        if prev_fail.elapsed() < Duration::from_secs(900) {
                            continue;
                        }
                    }
                    match crate::storage::webdav::run_backup_and_persist(&st_dav).await {
                        Ok(res) => {
                            last_failed_attempt = None;
                            tracing::info!(
                                "WebDAV auto-backup completed: {} ({} bytes, pruned {})",
                                res.file_name,
                                res.size_bytes,
                                res.pruned_count
                            );
                        }
                        Err(crate::storage::webdav::WebDavError::Conflict(_)) => {
                            // Another backup is already running; retry next tick
                        }
                        Err(e) => {
                            last_failed_attempt = Some(tokio::time::Instant::now());
                            tracing::warn!("WebDAV auto-backup failed: {}", e.message());
                        }
                    }
                }
            }
        }
    });
}
