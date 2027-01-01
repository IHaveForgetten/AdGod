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

#[cfg(any(target_os = "windows", test))]
const DEFAULT_OVERRIDE: &str =
    "localhost;*.localhost;tauri.localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;<local>";

pub const MACOS_BYPASS_DOMAINS: &[&str] = &[
    "localhost",
    "*.localhost",
    "tauri.localhost",
    "127.0.0.1",
    "::1",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "*.local",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct MacProxyEndpoint {
    pub enabled: bool,
    pub server: Option<String>,
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct MacProxyServiceBackup {
    pub service: String,
    pub web: MacProxyEndpoint,
    pub secure_web: MacProxyEndpoint,
    pub bypass_domains: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct MacProxyBackup {
    pub services: Vec<MacProxyServiceBackup>,
}

/// Parse active network service names from `networksetup -listallnetworkservices`.
/// Skips blank lines, the explanatory header line, and services prefixed with `*` (disabled).
pub fn parse_networksetup_services(output: &str) -> Vec<String> {
    let mut services = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('*')
            || trimmed.to_ascii_lowercase().starts_with("an asterisk")
        {
            continue;
        }
        services.push(trimmed.to_string());
    }
    services
}

/// Parse `networksetup -getwebproxy` or `-getsecurewebproxy` output.
pub fn parse_networksetup_proxy_endpoint(output: &str) -> MacProxyEndpoint {
    let mut enabled = false;
    let mut server: Option<String> = None;
    let mut port: Option<u16> = None;
    for line in output.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "enabled" => {
                enabled = val.eq_ignore_ascii_case("yes") || val.eq_ignore_ascii_case("true");
            }
            "server" => {
                if !val.is_empty() {
                    server = Some(val.to_string());
                }
            }
            "port" => {
                if let Ok(p) = val.parse::<u16>() {
                    if p > 0 {
                        port = Some(p);
                    }
                }
            }
            _ => {}
        }
    }
    MacProxyEndpoint {
        enabled,
        server,
        port,
    }
}

/// Parse active `host:port` from `networksetup -getwebproxy` / `-getsecurewebproxy` output.
pub fn parse_networksetup_proxy_output(output: &str) -> Option<(String, u16)> {
    let ep = parse_networksetup_proxy_endpoint(output);
    if !ep.enabled {
        return None;
    }
    Some((ep.server?, ep.port?))
}

/// Parse bypass domains from `networksetup -getproxybypassdomains`.
pub fn parse_networksetup_bypass_output(output: &str) -> Vec<String> {
    let mut domains = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed
                .to_ascii_lowercase()
                .starts_with("there aren't any bypass domains")
        {
            continue;
        }
        domains.push(trimmed.to_string());
    }
    domains
}

pub fn merge_macos_bypass_domains(existing: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let push_unique = |list: &mut Vec<String>, item: &str| {
        let t = item.trim();
        if !t.is_empty() && !list.iter().any(|x| x.eq_ignore_ascii_case(t)) {
            list.push(t.to_string());
        }
    };
    for item in existing {
        push_unique(&mut out, item);
    }
    for item in MACOS_BYPASS_DOMAINS {
        push_unique(&mut out, item);
    }
    out
}

pub fn is_macos_endpoint_pointing_to(ep: &MacProxyEndpoint, host: &str, port: u16) -> bool {
    ep.enabled
        && ep.port == Some(port)
        && ep
            .server
            .as_deref()
            .map(|s| s.eq_ignore_ascii_case(host))
            .unwrap_or(false)
}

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

#[cfg(target_os = "macos")]
mod mac_imp {
    use super::*;
    use std::process::Command;

    const NETWORKSETUP: &str = "/usr/sbin/networksetup";
    const BACKUP_FILE: &str = "proxy_backup_macos.json";

    fn run_networksetup(args: &[&str]) -> Result<String, String> {
        let out = Command::new(NETWORKSETUP)
            .args(args)
            .output()
            .map_err(|e| format!("调用 networksetup 失败: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).to_string())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let msg = if err.is_empty() {
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            } else {
                err
            };
            Err(format!("networksetup 执行失败 ({args:?}): {msg}"))
        }
    }

    pub fn list_active_services() -> Result<Vec<String>, String> {
        let out = run_networksetup(&["-listallnetworkservices"])?;
        Ok(parse_networksetup_services(&out))
    }

    pub fn snapshot_service(service: &str) -> Result<MacProxyServiceBackup, String> {
        let web_out = run_networksetup(&["-getwebproxy", service])?;
        let secure_out = run_networksetup(&["-getsecurewebproxy", service])?;
        let bypass_out = run_networksetup(&["-getproxybypassdomains", service]).unwrap_or_default();
        Ok(MacProxyServiceBackup {
            service: service.to_string(),
            web: parse_networksetup_proxy_endpoint(&web_out),
            secure_web: parse_networksetup_proxy_endpoint(&secure_out),
            bypass_domains: parse_networksetup_bypass_output(&bypass_out),
        })
    }

    pub fn snapshot_all_services() -> Result<MacProxyBackup, String> {
        let mut services = Vec::new();
        for name in list_active_services()? {
            if let Ok(snap) = snapshot_service(&name) {
                services.push(snap);
            }
        }
        Ok(MacProxyBackup { services })
    }

    fn apply_endpoint(service: &str, secure: bool, ep: &MacProxyEndpoint) -> Result<(), String> {
        let set_cmd = if secure {
            "-setsecurewebproxy"
        } else {
            "-setwebproxy"
        };
        let state_cmd = if secure {
            "-setsecurewebproxystate"
        } else {
            "-setwebproxystate"
        };
        if ep.enabled {
            if let (Some(srv), Some(port)) = (ep.server.as_deref(), ep.port) {
                let port_str = port.to_string();
                run_networksetup(&[set_cmd, service, srv, &port_str])?;
                run_networksetup(&[state_cmd, service, "on"])?;
                return Ok(());
            }
        }
        run_networksetup(&[state_cmd, service, "off"])?;
        Ok(())
    }

    pub fn backup_path(data_dir: &Path) -> std::path::PathBuf {
        data_dir.join(BACKUP_FILE)
    }

    pub fn enable_system_proxy(data_dir: &Path, host: &str, port: u16) -> Result<(), String> {
        let bp = backup_path(data_dir);
        let current = snapshot_all_services()?;
        if current.services.is_empty() {
            return Err("未检测到可用的 macOS 网络服务".into());
        }
        let already_self = current.services.iter().all(|s| {
            is_macos_endpoint_pointing_to(&s.web, host, port)
                && is_macos_endpoint_pointing_to(&s.secure_web, host, port)
        });
        if !already_self && !bp.exists() {
            let json = serde_json::to_string_pretty(&current).map_err(|e| e.to_string())?;
            let _ = fs::write(&bp, json);
        }

        let target_ep = MacProxyEndpoint {
            enabled: true,
            server: Some(host.to_string()),
            port: Some(port),
        };
        let saved_backup = fs::read_to_string(&bp)
            .ok()
            .and_then(|raw| serde_json::from_str::<MacProxyBackup>(&raw).ok());

        let mut applied = 0usize;
        let mut last_err = String::new();
        for svc in &current.services {
            let existing_bypass = saved_backup
                .as_ref()
                .and_then(|b| b.services.iter().find(|x| x.service == svc.service))
                .map(|x| x.bypass_domains.as_slice())
                .unwrap_or(svc.bypass_domains.as_slice());
            let merged_bypass = merge_macos_bypass_domains(existing_bypass);
            let mut bypass_args: Vec<&str> = Vec::with_capacity(2 + merged_bypass.len());
            bypass_args.push("-setproxybypassdomains");
            bypass_args.push(&svc.service);
            for d in &merged_bypass {
                bypass_args.push(d);
            }
            match apply_endpoint(&svc.service, false, &target_ep)
                .and_then(|_| apply_endpoint(&svc.service, true, &target_ep))
                .and_then(|_| run_networksetup(&bypass_args).map(|_| ()))
            {
                Ok(()) => applied += 1,
                Err(e) => {
                    tracing::warn!("macOS proxy apply skipped for '{}': {e}", svc.service);
                    last_err = e;
                }
            }
        }
        if applied == 0 {
            return Err(format!("配置 macOS 系统代理失败: {last_err}"));
        }
        Ok(())
    }

    pub fn detect_external_system_proxy(
        data_dir: &Path,
        self_host: &str,
        self_port: u16,
    ) -> Option<String> {
        if let Ok(current) = snapshot_all_services() {
            for svc in &current.services {
                for ep in [&svc.web, &svc.secure_web] {
                    if ep.enabled && !is_macos_endpoint_pointing_to(ep, self_host, self_port) {
                        if let (Some(srv), Some(port)) = (ep.server.as_deref(), ep.port) {
                            return Some(format!("http://{srv}:{port}"));
                        }
                    }
                }
            }
        }
        let bp = backup_path(data_dir);
        if let Ok(raw) = fs::read_to_string(&bp) {
            if let Ok(backup) = serde_json::from_str::<MacProxyBackup>(&raw) {
                for svc in &backup.services {
                    for ep in [&svc.web, &svc.secure_web] {
                        if ep.enabled && !is_macos_endpoint_pointing_to(ep, self_host, self_port) {
                            if let (Some(srv), Some(port)) = (ep.server.as_deref(), ep.port) {
                                return Some(format!("http://{srv}:{port}"));
                            }
                        }
                    }
                }
            }
        }
        None
    }

    pub fn restore_system_proxy(data_dir: &Path) -> Result<(), String> {
        let bp = backup_path(data_dir);
        let Ok(raw) = fs::read_to_string(&bp) else {
            return Ok(());
        };
        let Ok(backup) = serde_json::from_str::<MacProxyBackup>(&raw) else {
            let _ = fs::remove_file(&bp);
            return Ok(());
        };
        for svc in &backup.services {
            let _ = apply_endpoint(&svc.service, false, &svc.web);
            let _ = apply_endpoint(&svc.service, true, &svc.secure_web);
            let mut bypass_args: Vec<&str> = Vec::with_capacity(2 + svc.bypass_domains.len().max(1));
            bypass_args.push("-setproxybypassdomains");
            bypass_args.push(&svc.service);
            if svc.bypass_domains.is_empty() {
                bypass_args.push("Empty");
            } else {
                for d in &svc.bypass_domains {
                    bypass_args.push(d);
                }
            }
            let _ = run_networksetup(&bypass_args);
        }
        let _ = fs::remove_file(&bp);
        Ok(())
    }

    pub fn force_reset_system_proxy(data_dir: &Path) -> Result<(), String> {
        let _ = fs::remove_file(backup_path(data_dir));
        let off = MacProxyEndpoint::default();
        for svc in list_active_services()? {
            let _ = apply_endpoint(&svc, false, &off);
            let _ = apply_endpoint(&svc, true, &off);
        }
        Ok(())
    }

    pub fn get_active_proxy_server() -> Option<String> {
        let snap = snapshot_all_services().ok()?;
        for svc in snap.services {
            for ep in [svc.web, svc.secure_web] {
                if ep.enabled {
                    if let (Some(srv), Some(port)) = (ep.server, ep.port) {
                        return Some(format!("{srv}:{port}"));
                    }
                }
            }
        }
        None
    }
}

#[cfg(any(target_os = "windows", test))]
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

#[cfg(any(target_os = "windows", test))]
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
    #[cfg(target_os = "macos")]
    {
        mac_imp::enable_system_proxy(data_dir, host, port)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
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
    #[cfg(target_os = "macos")]
    {
        mac_imp::detect_external_system_proxy(data_dir, self_host, self_port)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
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
    #[cfg(target_os = "macos")]
    {
        mac_imp::restore_system_proxy(data_dir)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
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
    #[cfg(target_os = "macos")]
    {
        mac_imp::force_reset_system_proxy(data_dir)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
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
    #[cfg(target_os = "macos")]
    {
        let backup_path = mac_imp::backup_path(data_dir);
        if backup_path.exists() {
            tracing::warn!("Found stale proxy_backup_macos.json from previous session; restoring proxy");
            let _ = restore_system_proxy(data_dir);
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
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
    #[cfg(target_os = "macos")]
    {
        mac_imp::get_active_proxy_server()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_networksetup_services_and_skips_disabled() {
        let raw = "\
An asterisk (*) denotes that a network service is disabled.
Wi-Fi
Thunderbolt Bridge
*Bluetooth PAN
USB 10/100/1000 LAN
";
        assert_eq!(
            parse_networksetup_services(raw),
            vec!["Wi-Fi", "Thunderbolt Bridge", "USB 10/100/1000 LAN"]
        );
    }

    #[test]
    fn parses_networksetup_proxy_and_bypass_outputs() {
        let enabled_out = "\
Enabled: Yes
Server: 127.0.0.1
Port: 7890
Authenticated Proxy Enabled: 0
";
        assert_eq!(
            parse_networksetup_proxy_output(enabled_out),
            Some(("127.0.0.1".to_string(), 7890))
        );
        let disabled_out = "\
Enabled: No
Server: 127.0.0.1
Port: 7890
";
        assert_eq!(parse_networksetup_proxy_output(disabled_out), None);

        let empty_bypass = "There aren't any bypass domains set on Wi-Fi.\n";
        assert!(parse_networksetup_bypass_output(empty_bypass).is_empty());

        let existing = parse_networksetup_bypass_output("*.local\n169.254/16\nLOCALHOST\n");
        let merged = merge_macos_bypass_domains(&existing);
        assert!(merged.contains(&"169.254/16".to_string()));
        assert!(merged.contains(&"*.localhost".to_string()));
        assert!(merged.contains(&"tauri.localhost".to_string()));
        assert!(merged.contains(&"127.0.0.1".to_string()));
        assert!(merged.contains(&"::1".to_string()));
        assert!(merged.contains(&"10.0.0.0/8".to_string()));
        assert!(merged.contains(&"172.16.0.0/12".to_string()));
        assert!(merged.contains(&"192.168.0.0/16".to_string()));
        assert_eq!(
            merged.iter().filter(|d| d.eq_ignore_ascii_case("localhost")).count(),
            1
        );
        assert_eq!(
            merged.iter().filter(|d| d.eq_ignore_ascii_case("*.local")).count(),
            1
        );
    }

    #[test]
    fn win_override_and_normalize_helpers_still_work() {
        assert_eq!(
            normalize_win_proxy_server("http=127.0.0.1:7890;socks=127.0.0.1:7891"),
            Some("http://127.0.0.1:7890".to_string())
        );
        assert!(merge_overrides(Some("*.corp.local")).contains("tauri.localhost"));
    }
}
