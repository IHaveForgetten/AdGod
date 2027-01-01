use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Parse DNS server lines from `networksetup -getdnsservers <service>`.
pub fn parse_networksetup_dns_servers(output: &str) -> Vec<String> {
    let mut servers = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed
                .to_ascii_lowercase()
                .starts_with("there aren't any dns servers")
        {
            continue;
        }
        servers.push(trimmed.to_string());
    }
    servers
}

#[cfg(target_os = "macos")]
mod mac_imp {
    use super::*;
    use crate::system::win_proxy::parse_networksetup_services;

    const NETWORKSETUP: &str = "/usr/sbin/networksetup";

    extern "C" {
        fn geteuid() -> u32;
    }

    pub fn is_elevated() -> bool {
        unsafe { geteuid() == 0 }
    }

    fn active_services() -> Result<Vec<String>, String> {
        let out = Command::new(NETWORKSETUP)
            .arg("-listallnetworkservices")
            .output()
            .map_err(|e| format!("调用 networksetup 失败: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(parse_networksetup_services(&String::from_utf8_lossy(&out.stdout)))
    }

    fn flush_dns_cache() {
        let _ = Command::new("/usr/bin/dscacheutil")
            .arg("-flushcache")
            .output();
    }

    pub fn set_system_dns_localhost() -> Result<(), String> {
        let services = active_services()?;
        if services.is_empty() {
            return Err("未检测到可用的 macOS 网络服务".into());
        }
        let mut applied = 0usize;
        let mut last_err = String::new();
        for svc in &services {
            match Command::new(NETWORKSETUP)
                .args(["-setdnsservers", svc.as_str(), "127.0.0.1"])
                .output()
            {
                Ok(out) if out.status.success() => applied += 1,
                Ok(out) => {
                    last_err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                }
                Err(e) => last_err = e.to_string(),
            }
        }
        if applied == 0 {
            return Err(format!("设置 macOS 系统 DNS 失败（可能需要管理员授权）: {last_err}"));
        }
        flush_dns_cache();
        Ok(())
    }

    pub fn restore_system_dns_dhcp() -> Result<(), String> {
        let services = active_services()?;
        for svc in &services {
            let _ = Command::new(NETWORKSETUP)
                .args(["-setdnsservers", svc.as_str(), "Empty"])
                .output();
        }
        flush_dns_cache();
        Ok(())
    }
}

pub fn is_elevated() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Security::{
            GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
        };
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        unsafe {
            let mut token = HANDLE::default();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION::default();
            let mut ret_len = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                Some(&mut elevation as *mut _ as *mut _),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            )
            .is_ok();
            let _ = CloseHandle(token);
            ok && elevation.TokenIsElevated != 0
        }
    }
    #[cfg(target_os = "macos")]
    {
        mac_imp::is_elevated()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        false
    }
}

pub fn set_system_dns_localhost() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if !is_elevated() {
            return Err("绑定系统网卡 DNS (127.0.0.1:53) 需要管理员权限，请右键以管理员身份运行 AdGod，或继续使用免提权的代理内置 DoH/DoT 引擎。".into());
        }
        let script = r#"
$adapters = Get-NetAdapter | Where-Object { $_.Status -eq 'Up' }
foreach ($a in $adapters) {
  Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ServerAddresses @('127.0.0.1')
}
Clear-DnsClientCache
"#;
        let out = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
    #[cfg(target_os = "macos")]
    {
        mac_imp::set_system_dns_localhost()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Err("Unsupported OS".into())
    }
}

pub fn restore_system_dns_dhcp() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if !is_elevated() {
            return Err("恢复系统网卡 DNS 需要管理员权限。".into());
        }
        let script = r#"
$adapters = Get-NetAdapter | Where-Object { $_.Status -eq 'Up' }
foreach ($a in $adapters) {
  Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ResetServerAddresses
}
Clear-DnsClientCache
"#;
        let out = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
    #[cfg(target_os = "macos")]
    {
        mac_imp::restore_system_dns_dhcp()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_networksetup_dns_servers_output() {
        let empty = "There aren't any DNS Servers set on Wi-Fi.\n";
        assert!(parse_networksetup_dns_servers(empty).is_empty());

        let populated = "223.5.5.5\n119.29.29.29\n2400:3200::1\n";
        assert_eq!(
            parse_networksetup_dns_servers(populated),
            vec!["223.5.5.5", "119.29.29.29", "2400:3200::1"]
        );
    }
}
