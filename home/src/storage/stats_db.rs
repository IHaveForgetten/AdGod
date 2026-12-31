use chrono::{Local, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HourlyPoint {
    pub bucket_hour: i64,
    pub total_requests: u64,
    pub ads_blocked: u64,
    pub trackers_blocked: u64,
    pub threats_blocked: u64,
    pub dns_blocked: u64,
    pub bytes_saved: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyStatRow {
    pub company: String,
    pub category: String,
    pub total_requests: u64,
    pub blocked_requests: u64,
    pub bytes_saved: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatRow {
    pub app_name: String,
    pub app_path: String,
    pub total_requests: u64,
    pub blocked_requests: u64,
    pub bytes_saved: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainStatRow {
    pub domain: String,
    pub total_requests: u64,
    pub blocked_requests: u64,
    pub bytes_saved: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewStats {
    pub total_requests: u64,
    pub ads_blocked: u64,
    pub trackers_blocked: u64,
    pub threats_blocked: u64,
    pub dns_blocked: u64,
    pub bytes_saved: u64,
    pub timeline: Vec<HourlyPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsBundle {
    pub range: String,
    pub avg_processing_ms: f64,
    pub overview: OverviewStats,
    pub companies: Vec<CompanyStatRow>,
    pub apps: Vec<AppStatRow>,
    pub clients: Vec<AppStatRow>,
    pub domains: Vec<DomainStatRow>,
    pub top_queried_domains: Vec<DomainStatRow>,
    pub top_blocked_domains: Vec<DomainStatRow>,
}

#[derive(Debug, Clone, Copy)]
pub enum StatKind {
    Allowed,
    AdBlocked,
    TrackerBlocked,
    ThreatBlocked,
    DnsBlocked,
}

#[derive(Default)]
struct HourlyDelta {
    total_requests: u64,
    ads_blocked: u64,
    trackers_blocked: u64,
    threats_blocked: u64,
    dns_blocked: u64,
    bytes_saved: u64,
    proc_ms_sum: f64,
    proc_count: u64,
}

#[derive(Default)]
struct EntityDelta {
    category: String,
    extra: String,
    total_requests: u64,
    blocked_requests: u64,
    bytes_saved: u64,
}

#[derive(Default)]
struct PendingBatch {
    hourly: HashMap<i64, HourlyDelta>,
    companies: HashMap<(i64, String), EntityDelta>,
    clients: HashMap<(i64, String), EntityDelta>,
    domains: HashMap<(i64, String), EntityDelta>,
    pending_events: usize,
}

#[derive(Clone)]
pub struct StatsDb {
    conn: Arc<Mutex<Connection>>,
    pending: Arc<Mutex<PendingBatch>>,
}

impl StatsDb {
    pub fn open(path: &Path) -> Result<Self, rusqlite::Error> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS hourly_stats (
                 bucket_hour INTEGER PRIMARY KEY,
                 total_requests INTEGER NOT NULL DEFAULT 0,
                 ads_blocked INTEGER NOT NULL DEFAULT 0,
                 trackers_blocked INTEGER NOT NULL DEFAULT 0,
                 threats_blocked INTEGER NOT NULL DEFAULT 0,
                 dns_blocked INTEGER NOT NULL DEFAULT 0,
                 bytes_saved INTEGER NOT NULL DEFAULT 0,
                 proc_ms_sum REAL NOT NULL DEFAULT 0,
                 proc_count INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS company_stats (
                 bucket_hour INTEGER NOT NULL,
                 company TEXT NOT NULL,
                 category TEXT NOT NULL,
                 total_requests INTEGER NOT NULL DEFAULT 0,
                 blocked_requests INTEGER NOT NULL DEFAULT 0,
                 bytes_saved INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (bucket_hour, company)
             );
             CREATE TABLE IF NOT EXISTS client_stats (
                 bucket_hour INTEGER NOT NULL,
                 client_name TEXT NOT NULL,
                 client_ip TEXT NOT NULL,
                 total_requests INTEGER NOT NULL DEFAULT 0,
                 blocked_requests INTEGER NOT NULL DEFAULT 0,
                 bytes_saved INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (bucket_hour, client_name)
             );
             CREATE TABLE IF NOT EXISTS domain_stats (
                 bucket_hour INTEGER NOT NULL,
                 domain TEXT NOT NULL,
                 total_requests INTEGER NOT NULL DEFAULT 0,
                 blocked_requests INTEGER NOT NULL DEFAULT 0,
                 bytes_saved INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (bucket_hour, domain)
             );",
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            pending: Arc::new(Mutex::new(PendingBatch::default())),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        kind: StatKind,
        company: &str,
        category: &str,
        client_name: &str,
        client_ip: &str,
        domain: &str,
        bytes_saved: u64,
        elapsed_ms: f64,
    ) {
        let bucket = Utc::now().timestamp().div_euclid(3600);
        let clean_domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
        let clean_company = {
            let c = company.trim();
            if c.is_empty() { "Other / Direct" } else { c }
        };
        let clean_category = {
            let c = category.trim();
            if c.is_empty() { "General" } else { c }
        };
        let clean_client = {
            let a = client_name.trim();
            if a.is_empty() {
                if client_ip.trim().is_empty() {
                    "Unknown Client"
                } else {
                    client_ip.trim()
                }
            } else {
                a
            }
        };
        let (ad, tr, th, dns, blocked) = match kind {
            StatKind::Allowed => (0u64, 0u64, 0u64, 0u64, 0u64),
            StatKind::AdBlocked => (1, 0, 0, 0, 1),
            StatKind::TrackerBlocked => (0, 1, 0, 0, 1),
            StatKind::ThreatBlocked => (0, 0, 1, 0, 1),
            StatKind::DnsBlocked => (0, 0, 0, 1, 1),
        };

        let should_flush = {
            let Ok(mut p) = self.pending.lock() else {
                return;
            };
            let h = p.hourly.entry(bucket).or_default();
            h.total_requests += 1;
            h.ads_blocked += ad;
            h.trackers_blocked += tr;
            h.threats_blocked += th;
            h.dns_blocked += dns;
            h.bytes_saved += bytes_saved;
            h.proc_ms_sum += elapsed_ms.max(0.0);
            h.proc_count += 1;

            let c = p
                .companies
                .entry((bucket, clean_company.to_string()))
                .or_default();
            if blocked > 0 && !matches!(clean_category, "General" | "Search" | "") {
                c.category = clean_category.to_string();
            } else if c.category.is_empty() || c.category == "General" {
                c.category = clean_category.to_string();
            }
            c.total_requests += 1;
            c.blocked_requests += blocked;
            c.bytes_saved += bytes_saved;

            let cl = p
                .clients
                .entry((bucket, clean_client.to_string()))
                .or_default();
            cl.extra = client_ip.trim().to_string();
            cl.total_requests += 1;
            cl.blocked_requests += blocked;
            cl.bytes_saved += bytes_saved;

            if !clean_domain.is_empty() {
                let d = p.domains.entry((bucket, clean_domain)).or_default();
                d.total_requests += 1;
                d.blocked_requests += blocked;
                d.bytes_saved += bytes_saved;
            }

            p.pending_events += 1;
            p.pending_events >= 256
        };

        if should_flush {
            self.flush();
        }
    }

    pub fn flush(&self) {
        let batch = {
            let Ok(mut p) = self.pending.lock() else {
                return;
            };
            if p.pending_events == 0 {
                return;
            }
            std::mem::take(&mut *p)
        };

        let Ok(mut conn) = self.conn.lock() else {
            return;
        };
        let Ok(tx) = conn.transaction() else {
            return;
        };

        for (bucket, h) in batch.hourly {
            let _ = tx.execute(
                "INSERT INTO hourly_stats (bucket_hour, total_requests, ads_blocked, trackers_blocked, threats_blocked, dns_blocked, bytes_saved, proc_ms_sum, proc_count)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(bucket_hour) DO UPDATE SET
                   total_requests = total_requests + ?2,
                   ads_blocked = ads_blocked + ?3,
                   trackers_blocked = trackers_blocked + ?4,
                   threats_blocked = threats_blocked + ?5,
                   dns_blocked = dns_blocked + ?6,
                   bytes_saved = bytes_saved + ?7,
                   proc_ms_sum = proc_ms_sum + ?8,
                   proc_count = proc_count + ?9",
                params![
                    bucket,
                    h.total_requests as i64,
                    h.ads_blocked as i64,
                    h.trackers_blocked as i64,
                    h.threats_blocked as i64,
                    h.dns_blocked as i64,
                    h.bytes_saved as i64,
                    h.proc_ms_sum,
                    h.proc_count as i64
                ],
            );
        }

        for ((bucket, company), c) in batch.companies {
            let _ = tx.execute(
                "INSERT INTO company_stats (bucket_hour, company, category, total_requests, blocked_requests, bytes_saved)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(bucket_hour, company) DO UPDATE SET
                   category = CASE
                     WHEN ?5 > 0 AND ?3 NOT IN ('General', 'Search', '') THEN ?3
                     WHEN company_stats.category IN ('General', '') AND ?3 <> '' THEN ?3
                     ELSE company_stats.category
                   END,
                   total_requests = total_requests + ?4,
                   blocked_requests = blocked_requests + ?5,
                   bytes_saved = bytes_saved + ?6",
                params![
                    bucket,
                    company,
                    c.category,
                    c.total_requests as i64,
                    c.blocked_requests as i64,
                    c.bytes_saved as i64
                ],
            );
        }

        for ((bucket, client_name), cl) in batch.clients {
            let _ = tx.execute(
                "INSERT INTO client_stats (bucket_hour, client_name, client_ip, total_requests, blocked_requests, bytes_saved)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(bucket_hour, client_name) DO UPDATE SET
                   client_ip = CASE WHEN ?3 <> '' THEN ?3 ELSE client_stats.client_ip END,
                   total_requests = total_requests + ?4,
                   blocked_requests = blocked_requests + ?5,
                   bytes_saved = bytes_saved + ?6",
                params![
                    bucket,
                    client_name,
                    cl.extra,
                    cl.total_requests as i64,
                    cl.blocked_requests as i64,
                    cl.bytes_saved as i64
                ],
            );
        }

        for ((bucket, domain), d) in batch.domains {
            let _ = tx.execute(
                "INSERT INTO domain_stats (bucket_hour, domain, total_requests, blocked_requests, bytes_saved)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(bucket_hour, domain) DO UPDATE SET
                   total_requests = total_requests + ?3,
                   blocked_requests = blocked_requests + ?4,
                   bytes_saved = bytes_saved + ?5",
                params![
                    bucket,
                    domain,
                    d.total_requests as i64,
                    d.blocked_requests as i64,
                    d.bytes_saved as i64
                ],
            );
        }

        let _ = tx.commit();
    }

    pub fn prune_older_than_days(&self, days: u64) {
        if days == 0 {
            return;
        }
        let cutoff = Utc::now().timestamp().div_euclid(3600) - (days as i64 * 24);
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute("DELETE FROM hourly_stats WHERE bucket_hour < ?1", params![cutoff]);
            let _ = conn.execute("DELETE FROM company_stats WHERE bucket_hour < ?1", params![cutoff]);
            let _ = conn.execute("DELETE FROM client_stats WHERE bucket_hour < ?1", params![cutoff]);
            let _ = conn.execute("DELETE FROM domain_stats WHERE bucket_hour < ?1", params![cutoff]);
        }
    }

    pub fn query_bundle(&self, range: &str) -> StatisticsBundle {
        // Ensure recent buffered metrics are visible immediately
        self.flush();

        let now_hour = Utc::now().timestamp().div_euclid(3600);
        let local_offset_hours = (Local::now().offset().local_minus_utc() as i64).div_euclid(3600);
        let local_day_start = |h: i64| -> i64 {
            (h + local_offset_hours).div_euclid(24) * 24 - local_offset_hours
        };
        let today_start = local_day_start(now_hour);
        let (normalized_range, min_hour) = match range {
            "24h" => ("24h", now_hour - 23),
            "7d" => ("7d", today_start - 6 * 24),
            "30d" => ("30d", today_start - 29 * 24),
            "all" => ("all", 0),
            _ => ("24h", now_hour - 23),
        };

        let mut raw_points = Vec::new();
        let mut total_requests = 0u64;
        let mut ads_blocked = 0u64;
        let mut trackers_blocked = 0u64;
        let mut threats_blocked = 0u64;
        let mut dns_blocked = 0u64;
        let mut bytes_saved = 0u64;
        let mut proc_ms_sum = 0.0f64;
        let mut proc_count = 0u64;
        let mut companies = Vec::new();
        let mut clients = Vec::new();
        let mut domains = Vec::new();
        let mut top_queried_domains = Vec::new();
        let mut top_blocked_domains = Vec::new();

        if let Ok(conn) = self.conn.lock() {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT bucket_hour, total_requests, ads_blocked, trackers_blocked, threats_blocked, dns_blocked, bytes_saved, proc_ms_sum, proc_count
                 FROM hourly_stats WHERE bucket_hour >= ?1 ORDER BY bucket_hour ASC",
            ) {
                if let Ok(rows) = stmt.query_map(params![min_hour], |r| {
                    Ok((
                        HourlyPoint {
                            bucket_hour: r.get(0)?,
                            total_requests: r.get::<_, i64>(1)? as u64,
                            ads_blocked: r.get::<_, i64>(2)? as u64,
                            trackers_blocked: r.get::<_, i64>(3)? as u64,
                            threats_blocked: r.get::<_, i64>(4)? as u64,
                            dns_blocked: r.get::<_, i64>(5)? as u64,
                            bytes_saved: r.get::<_, i64>(6)? as u64,
                        },
                        r.get::<_, f64>(7)?,
                        r.get::<_, i64>(8)? as u64,
                    ))
                }) {
                    for (p, ms, cnt) in rows.flatten() {
                        total_requests += p.total_requests;
                        ads_blocked += p.ads_blocked;
                        trackers_blocked += p.trackers_blocked;
                        threats_blocked += p.threats_blocked;
                        dns_blocked += p.dns_blocked;
                        bytes_saved += p.bytes_saved;
                        proc_ms_sum += ms;
                        proc_count += cnt;
                        raw_points.push(p);
                    }
                }
            }

            if let Ok(mut stmt) = conn.prepare(
                "SELECT company,
                        COALESCE(
                            NULLIF(MAX(CASE WHEN blocked_requests > 0 AND category NOT IN ('General', 'Search', '') THEN category END), ''),
                            NULLIF(MAX(CASE WHEN category NOT IN ('General', '') THEN category END), ''),
                            MAX(category)
                        ) AS resolved_category,
                        SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
                 FROM company_stats WHERE bucket_hour >= ?1 AND company <> ''
                 GROUP BY company ORDER BY SUM(blocked_requests) DESC, SUM(total_requests) DESC LIMIT 40",
            ) {
                if let Ok(rows) = stmt.query_map(params![min_hour], |r| {
                    Ok(CompanyStatRow {
                        company: r.get(0)?,
                        category: r.get(1)?,
                        total_requests: r.get::<_, i64>(2)? as u64,
                        blocked_requests: r.get::<_, i64>(3)? as u64,
                        bytes_saved: r.get::<_, i64>(4)? as u64,
                    })
                }) {
                    companies = rows.flatten().collect();
                }
            }

            if let Ok(mut stmt) = conn.prepare(
                "SELECT client_name, MAX(client_ip), SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
                 FROM client_stats WHERE bucket_hour >= ?1 AND client_name <> ''
                 GROUP BY client_name ORDER BY SUM(total_requests) DESC LIMIT 40",
            ) {
                if let Ok(rows) = stmt.query_map(params![min_hour], |r| {
                    Ok(AppStatRow {
                        app_name: r.get(0)?,
                        app_path: r.get(1)?,
                        total_requests: r.get::<_, i64>(2)? as u64,
                        blocked_requests: r.get::<_, i64>(3)? as u64,
                        bytes_saved: r.get::<_, i64>(4)? as u64,
                    })
                }) {
                    clients = rows.flatten().collect();
                }
            }

            if let Ok(mut stmt) = conn.prepare(
                "SELECT domain, SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
                 FROM domain_stats WHERE bucket_hour >= ?1 AND domain <> ''
                 GROUP BY domain ORDER BY SUM(blocked_requests) DESC, SUM(total_requests) DESC LIMIT 60",
            ) {
                if let Ok(rows) = stmt.query_map(params![min_hour], |r| {
                    Ok(DomainStatRow {
                        domain: r.get(0)?,
                        total_requests: r.get::<_, i64>(1)? as u64,
                        blocked_requests: r.get::<_, i64>(2)? as u64,
                        bytes_saved: r.get::<_, i64>(3)? as u64,
                    })
                }) {
                    domains = rows.flatten().collect();
                }
            }

            if let Ok(mut stmt) = conn.prepare(
                "SELECT domain, SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
                 FROM domain_stats WHERE bucket_hour >= ?1 AND domain <> ''
                 GROUP BY domain ORDER BY SUM(total_requests) DESC LIMIT 20",
            ) {
                if let Ok(rows) = stmt.query_map(params![min_hour], |r| {
                    Ok(DomainStatRow {
                        domain: r.get(0)?,
                        total_requests: r.get::<_, i64>(1)? as u64,
                        blocked_requests: r.get::<_, i64>(2)? as u64,
                        bytes_saved: r.get::<_, i64>(3)? as u64,
                    })
                }) {
                    top_queried_domains = rows.flatten().collect();
                }
            }

            if let Ok(mut stmt) = conn.prepare(
                "SELECT domain, SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
                 FROM domain_stats WHERE bucket_hour >= ?1 AND domain <> ''
                 GROUP BY domain HAVING SUM(blocked_requests) > 0
                 ORDER BY SUM(blocked_requests) DESC, SUM(total_requests) DESC LIMIT 20",
            ) {
                if let Ok(rows) = stmt.query_map(params![min_hour], |r| {
                    Ok(DomainStatRow {
                        domain: r.get(0)?,
                        total_requests: r.get::<_, i64>(1)? as u64,
                        blocked_requests: r.get::<_, i64>(2)? as u64,
                        bytes_saved: r.get::<_, i64>(3)? as u64,
                    })
                }) {
                    top_blocked_domains = rows.flatten().collect();
                }
            }
        }

        let timeline =
            build_continuous_timeline(normalized_range, now_hour, local_day_start, &raw_points);
        let avg_processing_ms = if proc_count > 0 {
            ((proc_ms_sum / proc_count as f64) * 100.0).round() / 100.0
        } else {
            0.0
        };

        StatisticsBundle {
            range: normalized_range.to_string(),
            avg_processing_ms,
            overview: OverviewStats {
                total_requests,
                ads_blocked,
                trackers_blocked,
                threats_blocked,
                dns_blocked,
                bytes_saved,
                timeline,
            },
            companies,
            apps: clients.clone(),
            clients,
            domains,
            top_queried_domains,
            top_blocked_domains,
        }
    }

    pub fn clear(&self) {
        if let Ok(mut p) = self.pending.lock() {
            *p = PendingBatch::default();
        }
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch(
                "DELETE FROM hourly_stats;
                 DELETE FROM company_stats;
                 DELETE FROM client_stats;
                 DELETE FROM domain_stats;",
            );
        }
    }
}

fn build_continuous_timeline(
    range: &str,
    now_hour: i64,
    local_day_start: impl Fn(i64) -> i64,
    raw_points: &[HourlyPoint],
) -> Vec<HourlyPoint> {
    let make_empty = |bucket_hour: i64| HourlyPoint {
        bucket_hour,
        total_requests: 0,
        ads_blocked: 0,
        trackers_blocked: 0,
        threats_blocked: 0,
        dns_blocked: 0,
        bytes_saved: 0,
    };
    let merge = |dst: &mut HourlyPoint, src: &HourlyPoint| {
        dst.total_requests += src.total_requests;
        dst.ads_blocked += src.ads_blocked;
        dst.trackers_blocked += src.trackers_blocked;
        dst.threats_blocked += src.threats_blocked;
        dst.dns_blocked += src.dns_blocked;
        dst.bytes_saved += src.bytes_saved;
    };

    let (start_key, end_key, step, use_daily) = match range {
        "24h" => (now_hour - 23, now_hour, 1i64, false),
        "7d" => {
            let end = local_day_start(now_hour);
            (end - 6 * 24, end, 24i64, true)
        }
        "30d" => {
            let end = local_day_start(now_hour);
            (end - 29 * 24, end, 24i64, true)
        }
        "all" => {
            let (Some(first), Some(last)) = (raw_points.first(), raw_points.last()) else {
                return Vec::new();
            };
            let max_h = now_hour.max(last.bucket_hour);
            if max_h - first.bucket_hour > 48 {
                (
                    local_day_start(first.bucket_hour),
                    local_day_start(max_h),
                    24i64,
                    true,
                )
            } else {
                (first.bucket_hour, max_h, 1i64, false)
            }
        }
        _ => (now_hour - 23, now_hour, 1i64, false),
    };

    let mut buckets: HashMap<i64, HourlyPoint> = HashMap::new();
    for p in raw_points {
        let key = if use_daily {
            local_day_start(p.bucket_hour)
        } else {
            p.bucket_hour
        };
        let entry = buckets.entry(key).or_insert_with(|| make_empty(key));
        merge(entry, p);
    }

    let mut timeline = Vec::new();
    let mut k = start_key;
    let final_end = raw_points
        .last()
        .map(|p| {
            let pk = if use_daily {
                local_day_start(p.bucket_hour)
            } else {
                p.bucket_hour
            };
            end_key.max(pk)
        })
        .unwrap_or(end_key);
    while k <= final_end {
        timeline.push(buckets.remove(&k).unwrap_or_else(|| make_empty(k)));
        k += step;
    }
    timeline
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn batched_stats_satisfy_protocol_invariants() {
        let path = std::env::temp_dir().join(format!("adgod_home_stats_{}.db", Uuid::new_v4()));
        let db = StatsDb::open(&path).unwrap();

        db.record(StatKind::Allowed, "Google", "Search", "PC", "192.168.1.2", "  ", 0, 1.5);
        db.record(StatKind::AdBlocked, "Google", "Advertising", "PC", "192.168.1.2", "doubleclick.net.", 256, 0.2);
        db.record(StatKind::TrackerBlocked, "Microsoft", "Analytics", "Phone", "192.168.1.3", "clarity.ms", 256, 0.3);
        db.record(StatKind::ThreatBlocked, "Other / Direct", "General", "Phone", "192.168.1.3", "test-malware.adgod.local", 256, 0.1);
        db.record(StatKind::DnsBlocked, "ByteDance", "Advertising", "TV", "192.168.1.4", "ad.toutiao.com", 256, 0.4);

        let b24 = db.query_bundle("24h");
        let ov = &b24.overview;
        assert_eq!(ov.total_requests, 5);
        assert_eq!(ov.ads_blocked, 1);
        assert_eq!(ov.trackers_blocked, 1);
        assert_eq!(ov.threats_blocked, 1);
        assert_eq!(ov.dns_blocked, 1);
        let total_blocked = ov.ads_blocked + ov.trackers_blocked + ov.threats_blocked + ov.dns_blocked;
        assert_eq!(total_blocked, 4);
        assert_eq!(ov.timeline.len(), 24);
        assert_eq!(ov.timeline.iter().map(|p| p.total_requests).sum::<u64>(), ov.total_requests);
        assert_eq!(ov.timeline.iter().map(|p| p.ads_blocked).sum::<u64>(), ov.ads_blocked);
        assert_eq!(ov.timeline.iter().map(|p| p.trackers_blocked).sum::<u64>(), ov.trackers_blocked);
        assert_eq!(ov.timeline.iter().map(|p| p.threats_blocked).sum::<u64>(), ov.threats_blocked);
        assert_eq!(ov.timeline.iter().map(|p| p.dns_blocked).sum::<u64>(), ov.dns_blocked);
        assert!(b24.domains.iter().all(|d| !d.domain.is_empty()));
        assert_eq!(b24.top_blocked_domains.len(), 4);
        assert!(b24.avg_processing_ms > 0.0);

        let b7 = db.query_bundle("7d");
        assert_eq!(b7.overview.timeline.len(), 7);
        assert_eq!(b7.overview.timeline.iter().map(|p| p.total_requests).sum::<u64>(), 5);

        let b30 = db.query_bundle("30d");
        assert_eq!(b30.overview.timeline.len(), 30);

        let old_hour = Utc::now().timestamp().div_euclid(3600) - 72;
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO hourly_stats (bucket_hour, total_requests, ads_blocked, trackers_blocked, threats_blocked, dns_blocked, bytes_saved, proc_ms_sum, proc_count)
                 VALUES (?1, 3, 1, 0, 0, 0, 256, 3.0, 3)",
                params![old_hour],
            ).unwrap();
        }
        let ball = db.query_bundle("all");
        assert_eq!(ball.overview.total_requests, 8);
        assert!(ball.overview.timeline.len() >= 4 && ball.overview.timeline.len() <= 5);
        assert_eq!(ball.overview.timeline.iter().map(|p| p.total_requests).sum::<u64>(), 8);

        db.clear();
        let cleared = db.query_bundle("all");
        assert_eq!(cleared.overview.total_requests, 0);
        assert!(cleared.overview.timeline.is_empty());

        drop(db);
        let _ = std::fs::remove_file(path);
    }
}
