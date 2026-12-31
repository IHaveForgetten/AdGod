pub const PROTOCOL_SCHEME: &str = "adgod";

pub fn build_open_command(exe_path: &str) -> String {
    format!("\"{exe_path}\" \"%1\"")
}

pub fn build_default_icon(exe_path: &str) -> String {
    format!("\"{exe_path}\",0")
}

pub fn register_adgod_url_protocol() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let exe = std::env::current_exe().map_err(|e| format!("获取当前程序路径失败: {e}"))?;
        let exe_str = exe.to_string_lossy().to_string();

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let base_path = format!(r"Software\Classes\{PROTOCOL_SCHEME}");
        let (root_key, _) = hkcu
            .create_subkey(&base_path)
            .map_err(|e| format!("注册 adgod:// 协议键失败: {e}"))?;
        root_key
            .set_value("", &"URL:AdGod Protocol")
            .map_err(|e| format!("写入 adgod:// 协议描述失败: {e}"))?;
        root_key
            .set_value("URL Protocol", &"")
            .map_err(|e| format!("写入 URL Protocol 标志失败: {e}"))?;

        let (icon_key, _) = root_key
            .create_subkey("DefaultIcon")
            .map_err(|e| format!("创建 adgod:// DefaultIcon 键失败: {e}"))?;
        icon_key
            .set_value("", &build_default_icon(&exe_str))
            .map_err(|e| format!("写入 adgod:// DefaultIcon 失败: {e}"))?;

        let (cmd_key, _) = root_key
            .create_subkey(r"shell\open\command")
            .map_err(|e| format!("创建 adgod:// shell\\open\\command 键失败: {e}"))?;
        cmd_key
            .set_value("", &build_open_command(&exe_str))
            .map_err(|e| format!("写入 adgod:// 启动命令失败: {e}"))?;

        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_open_command_and_default_icon() {
        let exe = r"C:\Program Files\AdGod\adgod.exe";
        assert_eq!(
            build_open_command(exe),
            r#""C:\Program Files\AdGod\adgod.exe" "%1""#
        );
        assert_eq!(
            build_default_icon(exe),
            r#""C:\Program Files\AdGod\adgod.exe",0"#
        );
    }
}
