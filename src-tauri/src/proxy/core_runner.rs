use crate::config::models::{AppSettings, OutboundMode};
use crate::proxy::clash_api::ClashApiClient;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedCoreStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub binary_found: bool,
    pub binary_path: String,
    pub version: Option<String>,
    pub mixed_port: u16,
    pub controller_url: String,
    pub last_error: Option<String>,
}

struct CoreInner {
    child: Option<Child>,
    secret: String,
    mixed_port: u16,
    controller_port: u16,
    binary_path: String,
    version: Option<String>,
    last_error: Option<String>,
}

#[derive(Clone)]
pub struct CoreRunner {
    inner: Arc<Mutex<CoreInner>>,
}

impl Default for CoreRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl CoreRunner {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CoreInner {
                child: None,
                secret: Uuid::new_v4().simple().to_string(),
                mixed_port: 17890,
                controller_port: 19090,
                binary_path: String::new(),
                version: None,
                last_error: None,
            })),
        }
    }

    pub fn resolve_binary_path(data_dir: &Path, configured: &str) -> Option<PathBuf> {
        let trimmed = configured.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.exists() && p.is_file() {
                return Some(p);
            }
        }
        let bin_dir = data_dir.join("bin");
        for name in ["mihomo.exe", "clash-meta.exe", "clash.exe"] {
            let candidate = bin_dir.join(name);
            if candidate.exists() && candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    pub fn generate_runtime_yaml(settings: &AppSettings, secret: &str) -> Result<String, String> {
        let ob = &settings.outbound_proxy;
        let mixed_port = ob.managed_core.mixed_port;
        let controller_port = ob.managed_core.controller_port;
        let mode = match ob.mode {
            OutboundMode::Direct => "direct",
            OutboundMode::Global => "global",
            OutboundMode::AutoChain | OutboundMode::Rules => "rule",
        };

        let mut proxies: Vec<Value> = Vec::new();
        let mut valid_proxy_names: HashSet<String> = HashSet::new();

        for node in &ob.nodes {
            if let Some(raw) = &node.raw_clash_config {
                if let Some(obj) = raw.as_object() {
                    let mut cloned = obj.clone();
                    let name = cloned
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .unwrap_or_else(|| node.name.clone());
                    if valid_proxy_names.contains(&name) {
                        continue;
                    }
                    cloned.insert("name".into(), Value::String(name.clone()));
                    valid_proxy_names.insert(name);
                    proxies.push(Value::Object(cloned));
                }
            } else {
                // Fallback for minimal proxy node entries
                let t = node.protocol.to_ascii_lowercase();
                if matches!(t.as_str(), "http" | "https" | "socks5") {
                    if valid_proxy_names.contains(&node.name) {
                        continue;
                    }
                    let mut obj = serde_json::Map::new();
                    obj.insert("name".into(), Value::String(node.name.clone()));
                    obj.insert(
                        "type".into(),
                        Value::String(if t == "https" { "http" } else { &t }.into()),
                    );
                    obj.insert("server".into(), Value::String(node.server.clone()));
                    obj.insert("port".into(), json!(node.port));
                    if t == "https" {
                        obj.insert("tls".into(), Value::Bool(true));
                    }
                    if let Some(u) = &node.username {
                        obj.insert("username".into(), Value::String(u.clone()));
                    }
                    if let Some(p) = &node.password {
                        obj.insert("password".into(), Value::String(p.clone()));
                    }
                    valid_proxy_names.insert(node.name.clone());
                    proxies.push(Value::Object(obj));
                }
            }
        }

        if proxies.is_empty() {
            return Err("没有可用于生成内核配置的代理节点，请先导入订阅或添加节点".into());
        }

        let all_node_names: Vec<String> = proxies
            .iter()
            .filter_map(|p| p.get("name").and_then(|n| n.as_str()).map(String::from))
            .collect();

        let group_names: HashSet<String> = ob.groups.iter().map(|g| g.name.clone()).collect();
        let mut proxy_groups: Vec<Value> = Vec::new();
        for g in &ob.groups {
            let filtered_all: Vec<String> = g
                .all
                .iter()
                .filter(|item| {
                    valid_proxy_names.contains(*item)
                        || group_names.contains(*item)
                        || matches!(item.as_str(), "DIRECT" | "REJECT")
                })
                .cloned()
                .collect();
            if filtered_all.is_empty() {
                continue;
            }
            let mut g_obj = serde_json::Map::new();
            g_obj.insert("name".into(), Value::String(g.name.clone()));
            g_obj.insert("type".into(), Value::String(g.group_type.clone()));
            g_obj.insert("proxies".into(), json!(filtered_all));
            if matches!(g.group_type.as_str(), "url-test" | "fallback") {
                g_obj.insert(
                    "url".into(),
                    Value::String("http://www.gstatic.com/generate_204".into()),
                );
                g_obj.insert("interval".into(), json!(300));
            }
            proxy_groups.push(Value::Object(g_obj));
        }

        if proxy_groups.is_empty() {
            let mut select_list = vec!["♻️ 自动选择".to_string()];
            select_list.extend(all_node_names.clone());
            select_list.push("DIRECT".to_string());
            proxy_groups.push(json!({
                "name": "🚀 节点选择",
                "type": "select",
                "proxies": select_list,
            }));
            proxy_groups.push(json!({
                "name": "♻️ 自动选择",
                "type": "url-test",
                "url": "http://www.gstatic.com/generate_204",
                "interval": 300,
                "proxies": all_node_names,
            }));
        }

        let primary_group = proxy_groups
            .first()
            .and_then(|g| g.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("DIRECT")
            .to_string();

        let mut rules: Vec<String> = Vec::new();
        if ob.bypass_lan {
            rules.push("IP-CIDR,127.0.0.0/8,DIRECT,no-resolve".into());
            rules.push("IP-CIDR,10.0.0.0/8,DIRECT,no-resolve".into());
            rules.push("IP-CIDR,172.16.0.0/12,DIRECT,no-resolve".into());
            rules.push("IP-CIDR,192.168.0.0/16,DIRECT,no-resolve".into());
            rules.push("DOMAIN-SUFFIX,local,DIRECT".into());
            rules.push("DOMAIN-SUFFIX,lan,DIRECT".into());
        }
        for dom in &ob.direct_domains {
            let clean = dom.trim().trim_start_matches("*.").trim_start_matches('.');
            if !clean.is_empty() {
                rules.push(format!("DOMAIN-SUFFIX,{clean},DIRECT"));
            }
        }
        for dom in &ob.proxy_domains {
            let clean = dom.trim().trim_start_matches("*.").trim_start_matches('.');
            if !clean.is_empty() {
                rules.push(format!("DOMAIN-SUFFIX,{clean},{primary_group}"));
            }
        }
        if ob.bypass_china_cn {
            rules.push("DOMAIN-SUFFIX,cn,DIRECT".into());
        }
        rules.push(format!("MATCH,{primary_group}"));

        let root_json = json!({
            "mixed-port": mixed_port,
            "allow-lan": false,
            "mode": mode,
            "log-level": "warning",
            "external-controller": format!("127.0.0.1:{controller_port}"),
            "secret": secret,
            "proxies": proxies,
            "proxy-groups": proxy_groups,
            "rules": rules,
        });

        serde_yaml::to_string(&root_json).map_err(|e| format!("序列化内核配置失败: {e}"))
    }

    pub async fn start(
        &self,
        data_dir: &Path,
        settings: &AppSettings,
    ) -> Result<ManagedCoreStatus, String> {
        let _ = self.stop();
        let mc = &settings.outbound_proxy.managed_core;
        let bin_path = Self::resolve_binary_path(data_dir, &mc.binary_path).ok_or_else(|| {
            let default_dir = data_dir.join("bin").join("mihomo.exe");
            format!(
                "未找到 mihomo.exe 内核文件，请先点击“选择内核”指定 mihomo.exe 或将其放置到 {}",
                default_dir.display()
            )
        })?;

        let secret = {
            let mut guard = self.inner.lock().map_err(|_| "锁异常".to_string())?;
            guard.mixed_port = mc.mixed_port;
            guard.controller_port = mc.controller_port;
            guard.binary_path = bin_path.to_string_lossy().to_string();
            guard.last_error = None;
            guard.secret.clone()
        };

        let yaml_content = Self::generate_runtime_yaml(settings, &secret)?;
        let cfg_dir = data_dir.join("mihomo");
        fs::create_dir_all(&cfg_dir).map_err(|e| format!("创建内核配置目录失败: {e}"))?;
        let cfg_path = cfg_dir.join("runtime-config.yaml");
        fs::write(&cfg_path, yaml_content).map_err(|e| format!("写入内核配置失败: {e}"))?;

        let mut cmd = Command::new(&bin_path);
        cmd.arg("-d")
            .arg(&cfg_dir)
            .arg("-f")
            .arg(&cfg_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let child = cmd.spawn().map_err(|e| {
            let msg = format!("启动内核失败: {e}");
            if let Ok(mut guard) = self.inner.lock() {
                guard.last_error = Some(msg.clone());
            }
            msg
        })?;

        let controller_url = format!("http://127.0.0.1:{}", mc.controller_port);
        {
            let mut guard = self.inner.lock().map_err(|_| "锁异常".to_string())?;
            guard.child = Some(child);
        }

        let api = ClashApiClient::new(&controller_url, &secret);
        let mut version = None;
        for _ in 0..15 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            if let Ok(v) = api.get_version().await {
                version = Some(v);
                break;
            }
        }

        if let Some(ref v) = version {
            if let Ok(mut guard) = self.inner.lock() {
                guard.version = Some(v.clone());
            }
            // Apply previously selected node automatically if available
            if let Some(sel_id) = &settings.outbound_proxy.selected_node_id {
                if let Some(node) = settings.outbound_proxy.nodes.iter().find(|n| &n.id == sel_id) {
                    let group = settings
                        .outbound_proxy
                        .selected_group_name
                        .clone()
                        .or_else(|| settings.outbound_proxy.groups.first().map(|g| g.name.clone()))
                        .unwrap_or_else(|| "🚀 节点选择".into());
                    let _ = api.select_proxy(&group, &node.name).await;
                }
            }
        } else {
            if let Ok(mut guard) = self.inner.lock() {
                guard.last_error = Some("内核已启动，但控制端口在 3s 内未响应".into());
            }
        }

        Ok(self.status(data_dir, settings))
    }

    pub fn stop(&self) -> Option<u32> {
        if let Ok(mut guard) = self.inner.lock() {
            let pid = guard.child.as_ref().map(|c| c.id());
            if let Some(mut child) = guard.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            guard.version = None;
            return pid;
        }
        None
    }

    pub fn active_controller(&self) -> Option<(String, String, u16)> {
        let mut guard = self.inner.lock().ok()?;
        let running = if let Some(child) = guard.child.as_mut() {
            matches!(child.try_wait(), Ok(None))
        } else {
            false
        };
        if !running {
            guard.child = None;
            return None;
        }
        Some((
            format!("http://127.0.0.1:{}", guard.controller_port),
            guard.secret.clone(),
            guard.mixed_port,
        ))
    }

    pub fn status(&self, data_dir: &Path, settings: &AppSettings) -> ManagedCoreStatus {
        let mc = &settings.outbound_proxy.managed_core;
        let resolved = Self::resolve_binary_path(data_dir, &mc.binary_path);
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => {
                return ManagedCoreStatus {
                    running: false,
                    pid: None,
                    binary_found: resolved.is_some(),
                    binary_path: resolved
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_else(|| mc.binary_path.clone()),
                    version: None,
                    mixed_port: mc.mixed_port,
                    controller_url: format!("http://127.0.0.1:{}", mc.controller_port),
                    last_error: Some("核心状态锁异常".into()),
                };
            }
        };

        let (running, pid) = if let Some(child) = guard.child.as_mut() {
            match child.try_wait() {
                Ok(None) => (true, Some(child.id())),
                _ => {
                    guard.child = None;
                    guard.version = None;
                    (false, None)
                }
            }
        } else {
            (false, None)
        };

        ManagedCoreStatus {
            running,
            pid,
            binary_found: resolved.is_some(),
            binary_path: resolved
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| mc.binary_path.clone()),
            version: guard.version.clone(),
            mixed_port: if running {
                guard.mixed_port
            } else {
                mc.mixed_port
            },
            controller_url: format!(
                "http://127.0.0.1:{}",
                if running {
                    guard.controller_port
                } else {
                    mc.controller_port
                }
            ),
            last_error: guard.last_error.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::models::{ProxyGroup, ProxyNode};

    #[test]
    fn generates_valid_mihomo_runtime_yaml() {
        let mut settings = AppSettings::default();
        settings.outbound_proxy.mode = OutboundMode::Rules;
        settings.outbound_proxy.managed_core.mixed_port = 17890;
        settings.outbound_proxy.managed_core.controller_port = 19090;
        settings.outbound_proxy.nodes.push(ProxyNode {
            id: "n1".into(),
            subscription_id: None,
            name: "HK-01".into(),
            protocol: "vless".into(),
            server: "hk.example.com".into(),
            port: 443,
            region: "HK".into(),
            username: Some("uuid".into()),
            password: None,
            raw_clash_config: Some(json!({
                "name": "HK-01",
                "type": "vless",
                "server": "hk.example.com",
                "port": 443,
                "uuid": "uuid"
            })),
            latency_ms: None,
            last_error: None,
        });
        settings.outbound_proxy.groups.push(ProxyGroup {
            name: "Proxy".into(),
            group_type: "select".into(),
            selected: "HK-01".into(),
            all: vec!["HK-01".into(), "DIRECT".into()],
            subscription_id: None,
        });

        let yaml = CoreRunner::generate_runtime_yaml(&settings, "my-secret").unwrap();
        let parsed: serde_yaml::Value = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(parsed["mixed-port"].as_u64(), Some(17890));
        assert_eq!(parsed["external-controller"].as_str(), Some("127.0.0.1:19090"));
        assert_eq!(parsed["secret"].as_str(), Some("my-secret"));
        assert_eq!(parsed["proxies"].as_sequence().unwrap().len(), 1);
        assert_eq!(parsed["proxy-groups"].as_sequence().unwrap().len(), 1);
        assert!(parsed["rules"].as_sequence().unwrap().iter().any(|r| {
            r.as_str() == Some("MATCH,Proxy")
        }));
    }
}
