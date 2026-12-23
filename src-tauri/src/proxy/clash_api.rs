use crate::proxy::subscription::infer_region;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClashProxyItem {
    pub name: String,
    pub proxy_type: String,
    pub now: Option<String>,
    pub all: Vec<String>,
    pub udp: bool,
    pub delay_ms: Option<u64>,
    pub region: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClashSyncSnapshot {
    pub connected: bool,
    pub controller_url: String,
    pub version: Option<String>,
    pub mode: String,
    pub mixed_port: Option<u16>,
    pub groups: Vec<ClashProxyItem>,
    pub nodes: Vec<ClashProxyItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeLatencyResult {
    pub key: String,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct ClashApiClient {
    base_url: String,
    secret: String,
    http: reqwest::Client,
}

fn is_group_type(t: &str) -> bool {
    matches!(
        t.to_ascii_lowercase().as_str(),
        "selector" | "urltest" | "url-test" | "fallback" | "loadbalance" | "load-balance" | "relay"
    )
}

fn encode_path_segment(seg: &str) -> String {
    url::form_urlencoded::byte_serialize(seg.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

impl ClashApiClient {
    pub fn normalize_base_url(raw: &str) -> String {
        let trimmed = raw.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            "http://127.0.0.1:9090".to_string()
        } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed.to_string()
        } else {
            format!("http://{trimmed}")
        }
    }

    pub fn new(controller_url: &str, secret: &str) -> Self {
        let http = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(6))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            base_url: Self::normalize_base_url(controller_url),
            secret: secret.trim().to_string(),
            http,
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn apply_auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.secret.is_empty() {
            req
        } else {
            req.bearer_auth(&self.secret)
        }
    }

    pub async fn get_version(&self) -> Result<String, String> {
        let url = format!("{}/version", self.base_url);
        let resp = self
            .apply_auth(self.http.get(&url))
            .send()
            .await
            .map_err(|e| format!("无法连接 Clash API ({url}): {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Clash API /version 返回 {}", resp.status()));
        }
        let val: Value = resp
            .json()
            .await
            .map_err(|e| format!("解析 /version 失败: {e}"))?;
        Ok(val
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string())
    }

    pub async fn get_configs(&self) -> Result<(String, Option<u16>), String> {
        let url = format!("{}/configs", self.base_url);
        let resp = self
            .apply_auth(self.http.get(&url))
            .send()
            .await
            .map_err(|e| format!("请求 /configs 失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Clash API /configs 返回 {}", resp.status()));
        }
        let val: Value = resp
            .json()
            .await
            .map_err(|e| format!("解析 /configs 失败: {e}"))?;
        let mode = val
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or("rule")
            .to_ascii_lowercase();
        let port = val
            .get("mixed-port")
            .and_then(|v| v.as_u64())
            .filter(|&p| p > 0)
            .or_else(|| val.get("port").and_then(|v| v.as_u64()).filter(|&p| p > 0))
            .or_else(|| val.get("socks-port").and_then(|v| v.as_u64()).filter(|&p| p > 0))
            .map(|p| p as u16);
        Ok((mode, port))
    }

    pub async fn set_mode(&self, mode: &str) -> Result<(), String> {
        let url = format!("{}/configs", self.base_url);
        let normalized = match mode.to_ascii_lowercase().as_str() {
            "global" => "global",
            "direct" => "direct",
            _ => "rule",
        };
        let resp = self
            .apply_auth(self.http.patch(&url).json(&json!({ "mode": normalized })))
            .send()
            .await
            .map_err(|e| format!("切换 Clash 模式失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("PATCH /configs 返回 {}", resp.status()));
        }
        Ok(())
    }

    pub async fn fetch_proxies(&self) -> Result<ClashSyncSnapshot, String> {
        let version = self.get_version().await.ok();
        let (mode, mixed_port) = self
            .get_configs()
            .await
            .unwrap_or_else(|_| ("rule".into(), None));

        let url = format!("{}/proxies", self.base_url);
        let resp = self
            .apply_auth(self.http.get(&url))
            .send()
            .await
            .map_err(|e| format!("获取 Clash 节点失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Clash API /proxies 返回 {}", resp.status()));
        }
        let body: Value = resp
            .json()
            .await
            .map_err(|e| format!("解析 /proxies 失败: {e}"))?;
        let map = body
            .get("proxies")
            .and_then(|v| v.as_object())
            .ok_or_else(|| "Clash API 返回缺少 proxies 字段".to_string())?;

        let mut groups = Vec::new();
        let mut nodes = Vec::new();

        for (name, val) in map {
            let proxy_type = val
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown")
                .to_string();
            let now = val.get("now").and_then(|v| v.as_str()).map(String::from);
            let all: Vec<String> = val
                .get("all")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            let udp = val.get("udp").and_then(|v| v.as_bool()).unwrap_or(false);
            let delay_ms = val
                .get("history")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.last())
                .and_then(|item| item.get("delay"))
                .and_then(|d| d.as_u64())
                .filter(|&d| d > 0);
            let region = infer_region(name);

            let item = ClashProxyItem {
                name: name.clone(),
                proxy_type: proxy_type.clone(),
                now,
                all,
                udp,
                delay_ms,
                region,
            };

            if is_group_type(&proxy_type) {
                if name != "GLOBAL" || map.len() <= 2 {
                    groups.push(item);
                } else {
                    groups.push(item);
                }
            } else if !matches!(
                name.as_str(),
                "DIRECT" | "REJECT" | "REJECT-DROP" | "PASS" | "COMPATIBLE"
            ) {
                nodes.push(item);
            }
        }

        // Prioritize Selector groups before URLTest/Fallback, then alphabetical
        groups.sort_by(|a, b| {
            let rank = |t: &str| match t.to_ascii_lowercase().as_str() {
                "selector" => 0,
                "urltest" | "url-test" => 1,
                "fallback" => 2,
                _ => 3,
            };
            let global_rank = |n: &str| if n == "GLOBAL" { 1 } else { 0 };
            global_rank(&a.name)
                .cmp(&global_rank(&b.name))
                .then_with(|| rank(&a.proxy_type).cmp(&rank(&b.proxy_type)))
                .then_with(|| a.name.cmp(&b.name))
        });
        nodes.sort_by(|a, b| a.name.cmp(&b.name));

        Ok(ClashSyncSnapshot {
            connected: true,
            controller_url: self.base_url.clone(),
            version,
            mode,
            mixed_port,
            groups,
            nodes,
        })
    }

    pub async fn select_proxy(&self, group: &str, node: &str) -> Result<(), String> {
        let seg = encode_path_segment(group);
        let url = format!("{}/proxies/{seg}", self.base_url);
        let resp = self
            .apply_auth(self.http.put(&url).json(&json!({ "name": node })))
            .send()
            .await
            .map_err(|e| format!("切换节点失败: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("PUT /proxies/{group} 返回 {status}: {text}"));
        }
        Ok(())
    }

    pub async fn test_delay(&self, proxy_name: &str, timeout_ms: u64) -> Result<u64, String> {
        let seg = encode_path_segment(proxy_name);
        let mut url = Url::parse(&format!("{}/proxies/{seg}/delay", self.base_url))
            .map_err(|e| e.to_string())?;
        url.query_pairs_mut()
            .append_pair("timeout", &timeout_ms.to_string())
            .append_pair("url", "http://www.gstatic.com/generate_204");

        let resp = self
            .apply_auth(self.http.get(url))
            .send()
            .await
            .map_err(|e| format!("节点测速请求失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("测速超时或不可用 ({})", resp.status()));
        }
        let body: Value = resp
            .json()
            .await
            .map_err(|e| format!("解析测速结果失败: {e}"))?;
        body.get("delay")
            .and_then(|v| v.as_u64())
            .filter(|&d| d > 0)
            .ok_or_else(|| "测速未返回有效延迟".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use http_body_util::Full;
    use hyper::body::Incoming;
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper::{Method, Request, Response, StatusCode};
    use hyper_util::rt::TokioIo;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn clash_api_client_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let io = TokioIo::new(stream);
                    let svc = service_fn(|req: Request<Incoming>| async move {
                        let auth = req
                            .headers()
                            .get("authorization")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("");
                        if auth != "Bearer test-secret" {
                            return Ok::<_, std::convert::Infallible>(
                                Response::builder()
                                    .status(StatusCode::UNAUTHORIZED)
                                    .body(Full::new(Bytes::from_static(b"unauthorized")))
                                    .unwrap(),
                            );
                        }
                        let path = req.uri().path();
                        let method = req.method();
                        let (status, body) = match (method, path) {
                            (&Method::GET, "/version") => {
                                (StatusCode::OK, r#"{"version":"v1.19.0"}"#)
                            }
                            (&Method::GET, "/configs") => {
                                (StatusCode::OK, r#"{"mode":"rule","mixed-port":7890}"#)
                            }
                            (&Method::PATCH, "/configs") => (StatusCode::NO_CONTENT, ""),
                            (&Method::GET, "/proxies") => (
                                StatusCode::OK,
                                r#"{"proxies":{"Proxy":{"type":"Selector","now":"HK-01","all":["HK-01","JP-01"],"udp":true},"HK-01":{"type":"Vless","udp":true,"history":[{"delay":42}]},"JP-01":{"type":"Trojan","udp":true,"history":[]}}}"#,
                            ),
                            (&Method::PUT, "/proxies/Proxy") => (StatusCode::NO_CONTENT, ""),
                            (&Method::GET, "/proxies/HK-01/delay") => {
                                (StatusCode::OK, r#"{"delay":39}"#)
                            }
                            _ => (StatusCode::NOT_FOUND, r#"{"message":"not found"}"#),
                        };
                        Ok(Response::builder()
                            .status(status)
                            .header("content-type", "application/json")
                            .body(Full::new(Bytes::from(body)))
                            .unwrap())
                    });
                    let _ = http1::Builder::new().serve_connection(io, svc).await;
                });
            }
        });

        let client = ClashApiClient::new(&format!("http://{addr}"), "test-secret");
        let snap = client.fetch_proxies().await.unwrap();
        assert!(snap.connected);
        assert_eq!(snap.version.as_deref(), Some("v1.19.0"));
        assert_eq!(snap.mode, "rule");
        assert_eq!(snap.mixed_port, Some(7890));
        assert_eq!(snap.groups.len(), 1);
        assert_eq!(snap.groups[0].now.as_deref(), Some("HK-01"));
        assert_eq!(snap.nodes.len(), 2);
        assert_eq!(snap.nodes[0].delay_ms, Some(42));
        assert_eq!(snap.nodes[0].region, "HK");

        client.select_proxy("Proxy", "JP-01").await.unwrap();
        client.set_mode("global").await.unwrap();
        let delay = client.test_delay("HK-01", 3000).await.unwrap();
        assert_eq!(delay, 39);

        server.abort();
    }
}
