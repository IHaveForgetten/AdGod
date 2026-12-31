use arc_swap::ArcSwap;
use dashmap::DashMap;
use ipnet::IpNet;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Instant;

struct RateLimiterConfig {
    qps: u32,
    whitelist_ips: Vec<IpAddr>,
    whitelist_nets: Vec<IpNet>,
}

struct Bucket {
    tokens: f64,
    last: Instant,
}

#[derive(Clone)]
pub struct RateLimiter {
    cfg: Arc<ArcSwap<RateLimiterConfig>>,
    buckets: Arc<DashMap<IpAddr, Bucket>>,
}

impl RateLimiter {
    pub fn new(qps: u32, whitelist: &[String]) -> Self {
        Self {
            cfg: Arc::new(ArcSwap::from_pointee(Self::build_cfg(qps, whitelist))),
            buckets: Arc::new(DashMap::new()),
        }
    }

    pub fn reload(&self, qps: u32, whitelist: &[String]) {
        self.cfg.store(Arc::new(Self::build_cfg(qps, whitelist)));
    }

    fn build_cfg(qps: u32, whitelist: &[String]) -> RateLimiterConfig {
        let mut whitelist_ips = Vec::new();
        let mut whitelist_nets = Vec::new();
        for item in whitelist {
            let s = item.trim();
            if let Ok(ip) = s.parse::<IpAddr>() {
                whitelist_ips.push(ip);
            } else if let Ok(net) = s.parse::<IpNet>() {
                whitelist_nets.push(net);
            }
        }
        RateLimiterConfig {
            qps,
            whitelist_ips,
            whitelist_nets,
        }
    }

    /// Returns true if the query is allowed, false if rate-limited.
    pub fn allow(&self, ip: IpAddr) -> bool {
        let cfg = self.cfg.load();
        if cfg.qps == 0 {
            return true;
        }
        if cfg.whitelist_ips.contains(&ip) || cfg.whitelist_nets.iter().any(|n| n.contains(&ip)) {
            return true;
        }

        // Prevent unbounded memory growth on hostile scans
        if self.buckets.len() > 8192 {
            let now = Instant::now();
            self.buckets
                .retain(|_, b| now.duration_since(b.last).as_secs() < 60);
        }

        let rate = cfg.qps as f64;
        let burst = (rate * 2.0).max(5.0);
        let now = Instant::now();
        let mut entry = self.buckets.entry(ip).or_insert_with(|| Bucket {
            tokens: burst,
            last: now,
        });
        let elapsed = now.duration_since(entry.last).as_secs_f64();
        entry.last = now;
        entry.tokens = (entry.tokens + elapsed * rate).min(burst);
        if entry.tokens >= 1.0 {
            entry.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_enforces_limit_and_respects_whitelist() {
        let rl = RateLimiter::new(2, &["192.168.1.10".into(), "10.0.0.0/8".into()]);
        let limited: IpAddr = "192.168.1.20".parse().unwrap();
        let wl_ip: IpAddr = "192.168.1.10".parse().unwrap();
        let wl_net: IpAddr = "10.1.2.3".parse().unwrap();

        let mut allowed_count = 0;
        for _ in 0..10 {
            if rl.allow(limited) {
                allowed_count += 1;
            }
        }
        assert!(allowed_count <= 5 && allowed_count >= 2);

        for _ in 0..20 {
            assert!(rl.allow(wl_ip));
            assert!(rl.allow(wl_net));
        }

        rl.reload(0, &[]);
        assert!(rl.allow(limited));
    }
}
