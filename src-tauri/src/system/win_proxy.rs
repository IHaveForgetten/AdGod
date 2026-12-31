use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProxyBackup {
    pub proxy_enable: u32,
    pub proxy_server: Option<String>,
    pub proxy_override: Option<String>,
}

const DEFAULT_OVERRIDE: &str =
    "localhost;*.localhost;tauri.localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;<local>";

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use windows::Win32::Networking::WinInet::{
        InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
    };
    use winreg::enums::*;
    use winreg::RegKey;

    const INTERNET_SETTINGS_PATH: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

    fn notify_wininet() {
        unsafe {
            let _ = InternetSetOptionW(None, INTERNET_OPTION_SETTINGS_CHANGED, None, 0);
            let _ = InternetSetOptionW(None, INTERNET_OPTION_REFRESH, None, 0);
        }
    }

    pub fn read_current() -> Result<ProxyBackup, String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(INTERNET_SETTINGS_PATH, KEY_READ)
            .map_err(|e| format!("Failed to open Internet Settings: {e}"))?;
        let proxy_enable: u32 = key.get_value("ProxyEnable").unwrap_or(0);
        let proxy_server: Option<String> = key.get_value("ProxyServer").ok();
        let proxy_override: Option<String> = key.get_value("ProxyOverride").ok();
        Ok(ProxyBackup {
            proxy_enable,
            proxy_server,
            proxy_override,
        })
    }

    pub fn write_proxy(enable: u32, server: Option<&str>, bypass: Option<&str>) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(INTERNET_SETTINGS_PATH)
            .map_err(|e| format!("Failed to write Internet Settings: {e}"))?;
        key.set_value("ProxyEnable", &enable)
            .map_err(|e| e.to_string())?;
        if let Some(s) = server {
            let _ = key.set_value("ProxyServer", &s);
        } else {
            let _ = key.delete_value("ProxyServer");
        }
        if let Some(o) = bypass {
            let _ = key.set_value("ProxyOverride", &o);
        } else {
            let _ = key.delete_value("ProxyOverride");
        }
        notify_wininet();
        Ok(())
    }

    pub fn is_pointing_to_local(backup: &ProxyBackup, host: &str, port: u16) -> bool {
        let target = format!("{host}:{port}");
        backup.proxy_enable == 1
            && backup
                .proxy_server
                .as_deref()
                .map(|s| s.eq_ignore_ascii_case(&target))
                .unwrap_or(false)
    }
}

fn normalize_win_proxy_server(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("socks5://")
        || trimmed.starts_with("socks5h://")
    {
        return Some(trimmed.to_string());
    }
    if trimmed.contains('=') {
        // Multi-protocol form: "http=127.0.0.1:7890;https=127.0.0.1:7890;socks=127.0.0.1:7891"
        let mut socks_candidate: Option<String> = None;
        for part in trimmed.split(';') {
            let Some((k, v)) = part.split_once('=') else {
                continue;
            };
            let kl = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if val.is_empty() {
                continue;
            }
            if kl == "http" || kl == "https" {
                return Some(format!("http://{val}"));
            }
            if kl == "socks" || kl == "socks5" {
                socks_candidate = Some(format!("socks5://{val}"));
            }
        }
        return socks_candidate;
    }
    Some(format!("http://{trimmed}"))
}

fn merge_overrides(existing: Option<&str>) -> String {
    let mut parts: Vec<String> = Vec::new();
    let push_unique = |list: &mut Vec<String>, item: &str| {
        let t = item.trim();
        if !t.is_empty() && !list.iter().any(|x| x.eq_ignore_ascii_case(t)) {
            list.push(t.to_string());
        }
    };
    if let Some(ex) = existing {
        for p in ex.split(';') {
            push_unique(&mut parts, p);
        }
    }
    for p in DEFAULT_OVERRIDE.split(';') {
        push_unique(&mut parts, p);
    }
    parts.join(";")
}

pub fn enable_system_proxy(data_dir: &Path, host: &str, port: u16) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let backup_path = data_dir.join("proxy_backup.json");
        let current = imp::read_current()?;
        if !imp::is_pointing_to_local(&current, host, port) && !backup_path.exists() {
            let json = serde_json::to_string_pretty(&current).map_err(|e| e.to_string())?;
            let _ = fs::write(&backup_path, json);
        }
        let existing_override = fs::read_to_string(&backup_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<ProxyBackup>(&raw).ok())
            .and_then(|b| b.proxy_override)
            .or(current.proxy_override);
        let merged = merge_overrides(existing_override.as_deref());
        let target = format!("{host}:{port}");
        imp::write_proxy(1, Some(&target), Some(&merged))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (data_dir, host, port);
        Ok(())
    }
}

pub fn detect_external_system_proxy(data_dir: &Path, self_host: &str, self_port: u16) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(current) = imp::read_current() {
            if current.proxy_enable == 1 && !imp::is_pointing_to_local(&current, self_host, self_port) {
                if let Some(raw) = current.proxy_server.as_deref() {
                    return normalize_win_proxy_server(raw);
                }
            }
        }
        let backup_path = data_dir.join("proxy_backup.json");
        if let Ok(raw) = fs::read_to_string(&backup_path) {
            if let Ok(backup) = serde_json::from_str::<ProxyBackup>(&raw) {
                if backup.proxy_enable == 1 && !imp::is_pointing_to_local(&backup, self_host, self_port) {
                    if let Some(srv) = backup.proxy_server.as_deref() {
                        return normalize_win_proxy_server(srv);
                    }
                }
            }
        }
        None
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (data_dir, self_host, self_port);
        None
    }
}

pub fn restore_system_proxy(data_dir: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let backup_path = data_dir.join("proxy_backup.json");
        if let Ok(raw) = fs::read_to_string(&backup_path) {
            if let Ok(backup) = serde_json::from_str::<ProxyBackup>(&raw) {
                imp::write_proxy(
                    backup.proxy_enable,
                    backup.proxy_server.as_deref(),
                    backup.proxy_override.as_deref(),
                )?;
                let _ = fs::remove_file(&backup_path);
                return Ok(());
            }
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = data_dir;
        Ok(())
    }
}

pub fn force_reset_system_proxy(data_dir: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let backup_path = data_dir.join("proxy_backup.json");
        let _ = fs::remove_file(&backup_path);
        imp::write_proxy(0, None, None)?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = data_dir;
        Ok(())
    }
}

pub fn recover_stale_proxy_on_startup(data_dir: &Path) {
    #[cfg(target_os = "windows")]
    {
        let backup_path = data_dir.join("proxy_backup.json");
        if backup_path.exists() {
            tracing::warn!("Found stale proxy_backup.json from previous session; restoring proxy");
            let _ = restore_system_proxy(data_dir);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = data_dir;
    }
}

pub fn get_active_proxy_server() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        imp::read_current().ok().and_then(|b| {
            if b.proxy_enable == 1 {
                b.proxy_server
            } else {
                None
            }
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}
