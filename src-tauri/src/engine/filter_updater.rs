use crate::config::models::FilterSubscription;
use crate::engine::adblock_engine::AdblockManager;
use chrono::Utc;
use std::fs;
use std::path::Path;
use std::time::Duration;

fn build_client(proxy_url: Option<&str>) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("AdGod/1.0 (+https://adgod.local)");
    if let Some(p_url) = proxy_url {
        let proxy = reqwest::Proxy::all(p_url).map_err(|e| format!("Invalid proxy URL: {e}"))?;
        builder = builder.proxy(proxy);
    } else {
        // CRITICAL: .no_proxy() avoids routing filter updates back through our own MITM proxy
        builder = builder.no_proxy();
    }
    builder
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))
}

async fn get_text_with_fallback(url: &str, proxy_url: Option<&str>) -> Result<String, String> {
    if let Some(p) = proxy_url {
        if let Ok(client) = build_client(Some(p)) {
            if let Ok(resp) = client.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(text) = resp.text().await {
                        return Ok(text);
                    }
                }
            }
        }
    }
    let client = build_client(None)?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("下载失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP 状态异常: {}", resp.status()));
    }
    resp.text().await.map_err(|e| format!("读取响应失败: {e}"))
}

pub async fn download_subscription(
    sub: &mut FilterSubscription,
    data_dir: &Path,
    proxy_url: Option<&str>,
) -> Result<usize, String> {
    if sub.builtin || sub.url.starts_with("builtin://") {
        let count = AdblockManager::count_rules(crate::engine::adblock_engine::STARTER_FILTERS);
        sub.rule_count = count;
        sub.last_updated = Some("内置".to_string());
        sub.last_error = None;
        return Ok(count);
    }

    let body = get_text_with_fallback(&sub.url, proxy_url)
        .await
        .map_err(|msg| {
            sub.last_error = Some(msg.clone());
            msg
        })?;
    let count = AdblockManager::count_rules(&body);
    let target_dir = data_dir.join("filters");
    fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
    let path = target_dir.join(format!("{}.txt", sub.id));
    fs::write(path, &body).map_err(|e| e.to_string())?;

    sub.rule_count = count;
    sub.last_updated = Some(Utc::now().to_rfc3339());
    sub.last_error = None;
    Ok(count)
}

pub async fn download_text_direct(url: &str, proxy_url: Option<&str>) -> Result<String, String> {
    get_text_with_fallback(url, proxy_url).await
}
