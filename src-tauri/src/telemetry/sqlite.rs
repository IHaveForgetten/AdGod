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
    pub overview: OverviewStats,
    pub companies: Vec<CompanyStatRow>,
    pub apps: Vec<AppStatRow>,
    pub domains: Vec<DomainStatRow>,
}

pub enum StatKind {
    Allowed,
    AdBlocked,
    TrackerBlocked,
    ThreatBlocked,
    DnsBlocked,
}

#[derive(Clone)]
pub struct StatsDb {
    conn: Arc<Mutex<Connection>>,
}

impl StatsDb {
    pub fn open(path: &Path) -> Result<Self, rusqlite::Error> {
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
                 bytes_saved INTEGER NOT NULL DEFAULT 0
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
             CREATE TABLE IF NOT EXISTS app_stats (
                 bucket_hour INTEGER NOT NULL,
                 app_name TEXT NOT NULL,
                 app_path TEXT NOT NULL,
                 total_requests INTEGER NOT NULL DEFAULT 0,
                 blocked_requests INTEGER NOT NULL DEFAULT 0,
                 bytes_saved INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (bucket_hour, app_name)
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
        })
    }

    pub fn record(
        &self,
        kind: StatKind,
        company: &str,
        category: &str,
        app_name: &str,
        app_path: &str,
        domain: &str,
        bytes_saved: u64,
    ) {
        let bucket = Utc::now().timestamp() / 3600;
        let clean_domain = domain
            .trim()
            .trim_end_matches('.')
            .to_ascii_lowercase();
        let clean_company = {
            let c = company.trim();
            if c.is_empty() { "Other" } else { c }
        };
        let clean_category = {
            let c = category.trim();
            if c.is_empty() { "General" } else { c }
        };
        let clean_app = {
            let a = app_name.trim();
            if a.is_empty() { "Unknown App" } else { a }
        };
        let (ad, tr, th, dns, blocked) = match kind {
            StatKind::Allowed => (0u64, 0u64, 0u64, 0u64, 0u64),
            StatKind::AdBlocked => (1, 0, 0, 0, 1),
            StatKind::TrackerBlocked => (0, 1, 0, 0, 1),
            StatKind::ThreatBlocked => (0, 0, 1, 0, 1),
            StatKind::DnsBlocked => (0, 0, 0, 1, 1),
        };
        let Ok(conn) = self.conn.lock() else {
            return;
        };
        let _ = conn.execute(
            "INSERT INTO hourly_stats (bucket_hour, total_requests, ads_blocked, trackers_blocked, threats_blocked, dns_blocked, bytes_saved)
             VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(bucket_hour) DO UPDATE SET
               total_requests = total_requests + 1,
               ads_blocked = ads_blocked + ?2,
               trackers_blocked = trackers_blocked + ?3,
               threats_blocked = threats_blocked + ?4,
               dns_blocked = dns_blocked + ?5,
               bytes_saved = bytes_saved + ?6",
            params![bucket, ad as i64, tr as i64, th as i64, dns as i64, bytes_saved as i64],
        );

        let _ = conn.execute(
            "INSERT INTO company_stats (bucket_hour, company, category, total_requests, blocked_requests, bytes_saved)
             VALUES (?1, ?2, ?3, 1, ?4, ?5)
             ON CONFLICT(bucket_hour, company) DO UPDATE SET
               category = CASE
                 WHEN ?4 > 0 AND ?3 NOT IN ('General', 'Search', '') THEN ?3
                 WHEN company_stats.category IN ('General', '') AND ?3 <> '' THEN ?3
                 ELSE company_stats.category
               END,
               total_requests = total_requests + 1,
               blocked_requests = blocked_requests + ?4,
               bytes_saved = bytes_saved + ?5",
            params![bucket, clean_company, clean_category, blocked as i64, bytes_saved as i64],
        );

        let _ = conn.execute(
            "INSERT INTO app_stats (bucket_hour, app_name, app_path, total_requests, blocked_requests, bytes_saved)
             VALUES (?1, ?2, ?3, 1, ?4, ?5)
             ON CONFLICT(bucket_hour, app_name) DO UPDATE SET
               total_requests = total_requests + 1,
               blocked_requests = blocked_requests + ?4,
               bytes_saved = bytes_saved + ?5",
            params![bucket, clean_app, app_path.trim(), blocked as i64, bytes_saved as i64],
        );

        if !clean_domain.is_empty() {
            let _ = conn.execute(
                "INSERT INTO domain_stats (bucket_hour, domain, total_requests, blocked_requests, bytes_saved)
                 VALUES (?1, ?2, 1, ?3, ?4)
                 ON CONFLICT(bucket_hour, domain) DO UPDATE SET
                   total_requests = total_requests + 1,
                   blocked_requests = blocked_requests + ?3,
                   bytes_saved = bytes_saved + ?4",
                params![bucket, clean_domain, blocked as i64, bytes_saved as i64],
            );
        }
    }

    pub fn query_bundle(&self, range: &str) -> StatisticsBundle {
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
        let mut companies = Vec::new();
        let mut apps = Vec::new();
        let mut domains = Vec::new();

        if let Ok(conn) = self.conn.lock() {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT bucket_hour, total_requests, ads_blocked, trackers_blocked, threats_blocked, dns_blocked, bytes_saved
                 FROM hourly_stats WHERE bucket_hour >= ?1 ORDER BY bucket_hour ASC",
            ) {
                if let Ok(rows) = stmt.query_map(params![min_hour], |r| {
                    Ok(HourlyPoint {
                        bucket_hour: r.get(0)?,
                        total_requests: r.get::<_, i64>(1)? as u64,
                        ads_blocked: r.get::<_, i64>(2)? as u64,
                        trackers_blocked: r.get::<_, i64>(3)? as u64,
                        threats_blocked: r.get::<_, i64>(4)? as u64,
                        dns_blocked: r.get::<_, i64>(5)? as u64,
                        bytes_saved: r.get::<_, i64>(6)? as u64,
                    })
                }) {
                    for p in rows.flatten() {
                        total_requests += p.total_requests;
                        ads_blocked += p.ads_blocked;
                        trackers_blocked += p.trackers_blocked;
                        threats_blocked += p.threats_blocked;
                        dns_blocked += p.dns_blocked;
                        bytes_saved += p.bytes_saved;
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
                "SELECT app_name, MAX(app_path), SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
                 FROM app_stats WHERE bucket_hour >= ?1 AND app_name <> ''
                 GROUP BY app_name ORDER BY SUM(total_requests) DESC LIMIT 40",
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
                    apps = rows.flatten().collect();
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
        }

        let timeline = build_continuous_timeline(
            normalized_range,
            now_hour,
            local_day_start,
            &raw_points,
        );

        StatisticsBundle {
            range: normalized_range.to_string(),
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
            apps,
            domains,
        }
    }

    pub fn clear(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch(
                "DELETE FROM hourly_stats;
                 DELETE FROM company_stats;
                 DELETE FROM app_stats;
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
                (local_day_start(first.bucket_hour), local_day_start(max_h), 24i64, true)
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
            let pk = if use_daily { local_day_start(p.bucket_hour) } else { p.bucket_hour };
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

    fn temp_db() -> (StatsDb, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("adgod_stats_test_{}.db", Uuid::new_v4()));
        let db = StatsDb::open(&path).unwrap();
        (db, path)
    }

    #[test]
    fn skips_empty_domain_updates_company_category_and_fills_timeline() {
        let (db, path) = temp_db();

        db.record(StatKind::Allowed, "Microsoft", "Search", "Edge", "msedge.exe", "  ", 0);
        db.record(StatKind::TrackerBlocked, "Microsoft", "Tracker", "Edge", "msedge.exe", "Telemetry.MSN.com.", 512);
        db.record(StatKind::AdBlocked, "", "", "", "", "ads.example.com", 1024);

        let b24 = db.query_bundle("24h");
        assert_eq!(b24.overview.total_requests, 3);
        assert_eq!(b24.overview.ads_blocked, 1);
        assert_eq!(b24.overview.trackers_blocked, 1);
        assert_eq!(b24.overview.bytes_saved, 1536);
        assert_eq!(b24.overview.timeline.len(), 24);
        let sum_req: u64 = b24.overview.timeline.iter().map(|p| p.total_requests).sum();
        let sum_ads: u64 = b24.overview.timeline.iter().map(|p| p.ads_blocked).sum();
        assert_eq!(sum_req, b24.overview.total_requests);
        assert_eq!(sum_ads, b24.overview.ads_blocked);

        assert!(b24.domains.iter().all(|d| !d.domain.is_empty()));
        assert!(b24.domains.iter().any(|d| d.domain == "telemetry.msn.com"));

        let ms = b24.companies.iter().find(|c| c.company == "Microsoft").unwrap();
        assert_eq!(ms.category, "Tracker");
        assert_eq!(ms.total_requests, 2);
        assert_eq!(ms.blocked_requests, 1);

        let b7 = db.query_bundle("7d");
        assert_eq!(b7.overview.timeline.len(), 7);
        assert_eq!(
            b7.overview.timeline.iter().map(|p| p.total_requests).sum::<u64>(),
            3
        );
        let b30 = db.query_bundle("30d");
        assert_eq!(b30.overview.timeline.len(), 30);

        // Insert a row 72h ago to confirm "all" uses daily bucketing when span > 48h
        let old_hour = Utc::now().timestamp().div_euclid(3600) - 72;
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO hourly_stats (bucket_hour, total_requests, ads_blocked, trackers_blocked, threats_blocked, dns_blocked, bytes_saved)
                 VALUES (?1, 4, 2, 0, 0, 0, 200)",
                params![old_hour],
            )
            .unwrap();
        }
        let ball = db.query_bundle("all");
        assert_eq!(ball.overview.total_requests, 7);
        assert!(ball.overview.timeline.len() >= 4 && ball.overview.timeline.len() <= 5);
        assert_eq!(
            ball.overview.timeline.iter().map(|p| p.total_requests).sum::<u64>(),
            7
        );

        db.clear();
        let cleared = db.query_bundle("all");
        assert_eq!(cleared.overview.total_requests, 0);
        assert!(cleared.overview.timeline.is_empty());
        assert!(cleared.companies.is_empty());
        assert!(cleared.domains.is_empty());

        drop(db);
        let _ = std::fs::remove_file(path);
    }
}
