use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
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
               total_requests = total_requests + 1,
               blocked_requests = blocked_requests + ?4,
               bytes_saved = bytes_saved + ?5",
            params![bucket, company, category, blocked as i64, bytes_saved as i64],
        );

        let _ = conn.execute(
            "INSERT INTO app_stats (bucket_hour, app_name, app_path, total_requests, blocked_requests, bytes_saved)
             VALUES (?1, ?2, ?3, 1, ?4, ?5)
             ON CONFLICT(bucket_hour, app_name) DO UPDATE SET
               total_requests = total_requests + 1,
               blocked_requests = blocked_requests + ?4,
               bytes_saved = bytes_saved + ?5",
            params![bucket, app_name, app_path, blocked as i64, bytes_saved as i64],
        );

        let _ = conn.execute(
            "INSERT INTO domain_stats (bucket_hour, domain, total_requests, blocked_requests, bytes_saved)
             VALUES (?1, ?2, 1, ?3, ?4)
             ON CONFLICT(bucket_hour, domain) DO UPDATE SET
               total_requests = total_requests + 1,
               blocked_requests = blocked_requests + ?3,
               bytes_saved = bytes_saved + ?4",
            params![bucket, domain, blocked as i64, bytes_saved as i64],
        );
    }

    pub fn query_bundle(&self, range: &str) -> StatisticsBundle {
        let now_hour = Utc::now().timestamp() / 3600;
        let min_hour = match range {
            "24h" => now_hour - 23,
            "7d" => now_hour - (7 * 24 - 1),
            "30d" => now_hour - (30 * 24 - 1),
            _ => 0,
        };

        let mut timeline = Vec::new();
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
                        timeline.push(p);
                    }
                }
            }

            if let Ok(mut stmt) = conn.prepare(
                "SELECT company, MAX(category), SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
                 FROM company_stats WHERE bucket_hour >= ?1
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
                 FROM app_stats WHERE bucket_hour >= ?1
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
                 FROM domain_stats WHERE bucket_hour >= ?1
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

        StatisticsBundle {
            range: range.to_string(),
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
