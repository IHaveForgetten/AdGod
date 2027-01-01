use serde::{Deserialize, Serialize};

pub const TASK_NAME: &str = "AdGod AutoStart";
pub const RUN_REG_VALUE: &str = "AdGod";
#[cfg(target_os = "windows")]
const RUN_REG_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const MACOS_LAUNCH_AGENT_LABEL: &str = "com.adgod.app";
pub const MACOS_LAUNCH_AGENT_FILE: &str = "com.adgod.app.plist";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AutostartStatus {
    pub enabled: bool,
    pub elevated_task: bool,
    pub registry_entry: bool,
}

pub fn escape_xml(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn build_task_xml(exe_path: &str, working_dir: &str) -> String {
    let cmd = escape_xml(exe_path);
    let wd = escape_xml(working_dir);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>AdGod</Author>
    <Description>AdGod elevated auto-start for WinDivert enhanced capture</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <Delay>PT10S</Delay>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{cmd}</Command>
      <Arguments>--minimized</Arguments>
      <WorkingDirectory>{wd}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>"#
    )
}

pub fn build_launch_agent_plist(exe_path: &str) -> String {
    let exe = escape_xml(exe_path);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{MACOS_LAUNCH_AGENT_LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
    <string>--minimized</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <false/>
  <key>ProcessType</key>
  <string>Interactive</string>
</dict>
</plist>
"#
    )
}

#[cfg(target_os = "macos")]
mod mac_imp {
    use super::*;
    use std::path::PathBuf;

    fn launch_agent_path() -> Result<PathBuf, String> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .or_else(|| directories::UserDirs::new().map(|u| u.home_dir().to_path_buf()))
            .ok_or_else(|| "无法确定 macOS 用户主目录".to_string())?;
        Ok(home.join("Library").join("LaunchAgents").join(MACOS_LAUNCH_AGENT_FILE))
    }

    pub fn get_autostart_status() -> AutostartStatus {
        let enabled = launch_agent_path().map(|p| p.is_file()).unwrap_or(false);
        AutostartStatus {
            enabled,
            elevated_task: false,
            registry_entry: false,
        }
    }

    pub fn set_autostart(enabled: bool) -> Result<AutostartStatus, String> {
        let path = launch_agent_path()?;
        if !enabled {
            if path.exists() {
                std::fs::remove_file(&path)
                    .map_err(|e| format!("移除 macOS LaunchAgent 失败: {e}"))?;
            }
            return Ok(get_autostart_status());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("创建 LaunchAgents 目录失败: {e}"))?;
        }
        let exe = std::env::current_exe().map_err(|e| format!("获取当前程序路径失败: {e}"))?;
        let exe_path = exe.to_string_lossy().to_string();
        let plist = build_launch_agent_plist(&exe_path);
        std::fs::write(&path, plist)
            .map_err(|e| format!("写入 macOS LaunchAgent 失败: {e}"))?;
        Ok(get_autostart_status())
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use winreg::enums::*;
    use winreg::RegKey;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    fn to_wide_null(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub fn has_registry_entry() -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        hkcu.open_subkey_with_flags(RUN_REG_PATH, KEY_READ)
            .ok()
            .and_then(|k| k.get_value::<String, _>(RUN_REG_VALUE).ok())
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
    }

    pub fn write_registry_entry(exe_path: &str) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(RUN_REG_PATH)
            .map_err(|e| format!("打开开机启动注册表失败: {e}"))?;
        let val = format!("\"{exe_path}\" --minimized");
        key.set_value(RUN_REG_VALUE, &val)
            .map_err(|e| format!("写入开机启动项失败: {e}"))?;
        Ok(())
    }

    pub fn remove_registry_entry() {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey_with_flags(RUN_REG_PATH, KEY_SET_VALUE) {
            let _ = key.delete_value(RUN_REG_VALUE);
        }
    }

    pub fn query_task_xml() -> Option<String> {
        let out = Command::new("schtasks.exe")
            .args(["/Query", "/TN", TASK_NAME, "/XML"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    }

    pub fn has_elevated_task() -> bool {
        Command::new("schtasks.exe")
            .args(["/Query", "/TN", TASK_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn run_schtasks_direct(args: &[&str]) -> Result<(), String> {
        let out = Command::new("schtasks.exe")
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("调用 schtasks.exe 失败: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let msg = if err.is_empty() {
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            } else {
                err
            };
            Err(format!("计划任务操作失败: {msg}"))
        }
    }

    fn run_schtasks_elevated(params: &str) -> Result<(), String> {
        let params_w = to_wide_null(params);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: w!("runas"),
            lpFile: w!("schtasks.exe"),
            lpParameters: PCWSTR(params_w.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        unsafe {
            ShellExecuteExW(&mut info)
                .map_err(|e| format!("请求管理员权限配置开机任务失败（或用户取消 UAC）: {e}"))?;
            if info.hProcess.is_invalid() {
                return Err("未能获取计划任务进程句柄".into());
            }
            let _ = WaitForSingleObject(info.hProcess, INFINITE);
            let mut exit_code: u32 = 1;
            let _ = GetExitCodeProcess(info.hProcess, &mut exit_code);
            let _ = CloseHandle(info.hProcess);
            if exit_code == 0 {
                Ok(())
            } else {
                Err(format!("提权配置计划任务失败 (exit code {exit_code})"))
            }
        }
    }

    fn write_utf16le_xml(path: &std::path::Path, xml: &str) -> Result<(), String> {
        let mut bytes = Vec::with_capacity(2 + xml.len() * 2);
        bytes.extend_from_slice(&[0xFF, 0xFE]);
        for u in xml.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        std::fs::write(path, bytes).map_err(|e| format!("写入临时计划任务 XML 失败: {e}"))
    }

    pub fn create_elevated_task(exe_path: &str, working_dir: &str) -> Result<(), String> {
        let xml = build_task_xml(exe_path, working_dir);
        let tmp = std::env::temp_dir().join(format!("adgod-task-{}.xml", uuid::Uuid::new_v4()));
        write_utf16le_xml(&tmp, &xml)?;
        let tmp_str = tmp.to_string_lossy().to_string();
        let res = if crate::system::win_dns::is_elevated() {
            run_schtasks_direct(&["/Create", "/TN", TASK_NAME, "/XML", &tmp_str, "/F"])
        } else {
            let params = format!("/Create /TN \"{TASK_NAME}\" /XML \"{tmp_str}\" /F");
            run_schtasks_elevated(&params)
        };
        let _ = std::fs::remove_file(&tmp);
        res
    }

    pub fn delete_elevated_task() -> Result<(), String> {
        if !has_elevated_task() {
            return Ok(());
        }
        if crate::system::win_dns::is_elevated() {
            run_schtasks_direct(&["/Delete", "/TN", TASK_NAME, "/F"])
        } else {
            let params = format!("/Delete /TN \"{TASK_NAME}\" /F");
            run_schtasks_elevated(&params)
        }
    }
}

pub fn get_autostart_status() -> AutostartStatus {
    #[cfg(target_os = "windows")]
    {
        let elevated_task = imp::has_elevated_task();
        let registry_entry = imp::has_registry_entry();
        AutostartStatus {
            enabled: elevated_task || registry_entry,
            elevated_task,
            registry_entry,
        }
    }
    #[cfg(target_os = "macos")]
    {
        mac_imp::get_autostart_status()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        AutostartStatus::default()
    }
}

pub fn set_autostart(enabled: bool, require_admin: bool) -> Result<AutostartStatus, String> {
    #[cfg(target_os = "windows")]
    {
        if !enabled {
            imp::remove_registry_entry();
            imp::delete_elevated_task()?;
            return Ok(get_autostart_status());
        }

        let exe = std::env::current_exe().map_err(|e| format!("获取当前程序路径失败: {e}"))?;
        let exe_path = exe.to_string_lossy().to_string();
        let working_dir = exe
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        if require_admin {
            imp::create_elevated_task(&exe_path, &working_dir)?;
            imp::remove_registry_entry();
        } else {
            imp::write_registry_entry(&exe_path)?;
            if crate::system::win_dns::is_elevated() && imp::has_elevated_task() {
                let _ = imp::delete_elevated_task();
            }
        }
        Ok(get_autostart_status())
    }
    #[cfg(target_os = "macos")]
    {
        let _ = require_admin;
        mac_imp::set_autostart(enabled)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (enabled, require_admin);
        Ok(AutostartStatus::default())
    }
}

pub fn sync_autostart_if_elevated(autostart_enabled: bool, is_windivert: bool) {
    #[cfg(target_os = "windows")]
    {
        if !autostart_enabled || !is_windivert || !crate::system::win_dns::is_elevated() {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let exe_path = exe.to_string_lossy().to_string();
        let working_dir = exe
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        let needs_create = match imp::query_task_xml() {
            Some(xml) => {
                let lower = xml.to_ascii_lowercase();
                !lower.contains(&exe_path.to_ascii_lowercase())
                    || !lower.contains("--minimized")
                    || !lower.contains("highestavailable")
                    || !lower.contains("<delay>")
            }
            None => true,
        };

        if needs_create {
            if let Err(e) = imp::create_elevated_task(&exe_path, &working_dir) {
                tracing::warn!("Failed to sync elevated autostart task: {e}");
                return;
            }
        }
        if imp::has_registry_entry() {
            imp::remove_registry_entry();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (autostart_enabled, is_windivert);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_escaped_elevated_task_xml() {
        let xml = build_task_xml(
            r"C:\Apps\Ad&God <v1>\AdGod.exe",
            r"C:\Apps\Ad&God <v1>",
        );
        assert!(xml.contains("<?xml version=\"1.0\" encoding=\"UTF-16\"?>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains("<Delay>PT10S</Delay>"));
        assert!(xml.contains("<Arguments>--minimized</Arguments>"));
        assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert!(xml.contains("<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>"));
        assert!(xml.contains("Ad&amp;God &lt;v1&gt;\\AdGod.exe"));
        assert!(xml.contains("Ad&amp;God &lt;v1&gt;"));
    }

    #[test]
    fn builds_valid_escaped_macos_launch_agent_plist() {
        let plist = build_launch_agent_plist("/Applications/Ad&God <v1>/AdGod.app/Contents/MacOS/AdGod");
        assert!(plist.contains("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(plist.contains("<string>com.adgod.app</string>"));
        assert!(plist.contains("<string>/Applications/Ad&amp;God &lt;v1&gt;/AdGod.app/Contents/MacOS/AdGod</string>"));
        assert!(plist.contains("<string>--minimized</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>\n  <true/>"));
        assert!(plist.contains("<key>KeepAlive</key>\n  <false/>"));
    }
}
