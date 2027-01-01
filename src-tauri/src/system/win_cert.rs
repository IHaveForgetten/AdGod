#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use windows::core::w;
    use windows::Win32::Security::Cryptography::{
        CertAddEncodedCertificateToStore, CertCloseStore, CertDeleteCertificateFromStore,
        CertDuplicateCertificateContext, CertEnumCertificatesInStore, CertFreeCertificateContext,
        CertOpenStore, CERT_OPEN_STORE_FLAGS, CERT_STORE_ADD_REPLACE_EXISTING,
        CERT_STORE_PROV_SYSTEM_W, CERT_SYSTEM_STORE_CURRENT_USER_ID,
        CERT_SYSTEM_STORE_LOCATION_SHIFT, PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
    };

    const STORE_FLAGS: u32 = CERT_SYSTEM_STORE_CURRENT_USER_ID << CERT_SYSTEM_STORE_LOCATION_SHIFT;
    const ENC_TYPE: u32 = X509_ASN_ENCODING.0 | PKCS_7_ASN_ENCODING.0;

    fn open_current_user_root() -> Result<windows::Win32::Security::Cryptography::HCERTSTORE, String>
    {
        unsafe {
            CertOpenStore(
                CERT_STORE_PROV_SYSTEM_W,
                windows::Win32::Security::Cryptography::CERT_QUERY_ENCODING_TYPE(0),
                None,
                CERT_OPEN_STORE_FLAGS(STORE_FLAGS),
                Some(w!("ROOT").as_ptr() as *const c_void),
            )
            .map_err(|e| format!("无法打开 Windows 当前用户 ROOT 证书存储: {e}"))
        }
    }

    pub fn is_ca_installed(der: &[u8]) -> bool {
        let Ok(store) = open_current_user_root() else {
            return false;
        };
        let mut found = false;
        unsafe {
            let mut prev = std::ptr::null();
            loop {
                let ctx = CertEnumCertificatesInStore(store, Some(prev));
                if ctx.is_null() {
                    break;
                }
                let slice = std::slice::from_raw_parts(
                    (*ctx).pbCertEncoded,
                    (*ctx).cbCertEncoded as usize,
                );
                if slice == der {
                    found = true;
                    let _ = CertFreeCertificateContext(Some(ctx));
                    break;
                }
                prev = ctx;
            }
            let _ = CertCloseStore(Some(store), 0);
        }
        found
    }

    pub fn install_ca_cert(der: &[u8]) -> Result<(), String> {
        let store = open_current_user_root()?;
        let res = unsafe {
            CertAddEncodedCertificateToStore(
                Some(store),
                windows::Win32::Security::Cryptography::CERT_QUERY_ENCODING_TYPE(ENC_TYPE),
                der,
                CERT_STORE_ADD_REPLACE_EXISTING,
                None,
            )
        };
        unsafe {
            let _ = CertCloseStore(Some(store), 0);
        }
        res.map_err(|e| format!("安装根证书失败（可能被用户取消）: {e}"))
    }

    pub fn uninstall_ca_cert(der: &[u8]) -> Result<(), String> {
        let store = open_current_user_root()?;
        let mut removed = false;
        unsafe {
            let mut prev = std::ptr::null();
            loop {
                let ctx = CertEnumCertificatesInStore(store, Some(prev));
                if ctx.is_null() {
                    break;
                }
                let slice = std::slice::from_raw_parts(
                    (*ctx).pbCertEncoded,
                    (*ctx).cbCertEncoded as usize,
                );
                if slice == der {
                    let dup = CertDuplicateCertificateContext(Some(ctx));
                    if !dup.is_null() {
                        let _ = CertDeleteCertificateFromStore(dup);
                        removed = true;
                    }
                    prev = ctx;
                    continue;
                }
                prev = ctx;
            }
            let _ = CertCloseStore(Some(store), 0);
        }
        if removed {
            Ok(())
        } else {
            Ok(())
        }
    }
    const FIREFOX_POLICY_PATH: &str = r"Software\Policies\Mozilla\Firefox\Certificates";

    pub fn is_firefox_enterprise_roots_enabled() -> bool {
        use winreg::enums::*;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        hkcu.open_subkey_with_flags(FIREFOX_POLICY_PATH, KEY_READ)
            .ok()
            .and_then(|k| k.get_value::<u32, _>("ImportEnterpriseRoots").ok())
            .map(|v| v == 1)
            .unwrap_or(false)
    }

    pub fn set_firefox_enterprise_roots(enabled: bool) -> Result<bool, String> {
        use winreg::enums::*;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if enabled {
            let (key, _) = hkcu
                .create_subkey(FIREFOX_POLICY_PATH)
                .map_err(|e| format!("无法写入 Firefox 证书策略: {e}"))?;
            key.set_value("ImportEnterpriseRoots", &1u32)
                .map_err(|e| format!("无法设置 ImportEnterpriseRoots: {e}"))?;
            Ok(true)
        } else {
            if let Ok(key) = hkcu.open_subkey_with_flags(FIREFOX_POLICY_PATH, KEY_SET_VALUE) {
                let _ = key.delete_value("ImportEnterpriseRoots");
            }
            Ok(false)
        }
    }
}

pub fn shell_single_quote(raw: &str) -> String {
    format!("'{}'", raw.replace('\'', "'\"'\"'"))
}

pub fn escape_applescript_string(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn build_macos_cert_install_script(cert_path: &str) -> String {
    let sh_cmd = format!(
        "/usr/bin/security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain {}",
        shell_single_quote(cert_path)
    );
    format!(
        "do shell script \"{}\" with administrator privileges",
        escape_applescript_string(&sh_cmd)
    )
}

pub fn build_macos_cert_uninstall_script(cert_path: &str) -> String {
    let sh_cmd = format!(
        "/usr/bin/security remove-trusted-cert -d {}",
        shell_single_quote(cert_path)
    );
    format!(
        "do shell script \"{}\" with administrator privileges",
        escape_applescript_string(&sh_cmd)
    )
}

#[cfg(target_os = "macos")]
mod mac_imp {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    struct TempCertFile(PathBuf);

    impl TempCertFile {
        fn write_der(prefix: &str, der: &[u8]) -> Result<Self, String> {
            let path = std::env::temp_dir().join(format!("{prefix}-{}.cer", uuid::Uuid::new_v4()));
            std::fs::write(&path, der)
                .map_err(|e| format!("写入临时证书文件失败: {e}"))?;
            Ok(Self(path))
        }
    }

    impl Drop for TempCertFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    pub fn is_ca_installed(der: &[u8]) -> bool {
        let Ok(tmp) = TempCertFile::write_der("adgod-ca-check", der) else {
            return false;
        };
        Command::new("/usr/bin/security")
            .args(["verify-cert", "-c"])
            .arg(&tmp.0)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn install_ca_cert(der: &[u8]) -> Result<(), String> {
        let tmp = TempCertFile::write_der("adgod-ca-install", der)?;
        let path_str = tmp.0.to_string_lossy().to_string();
        let script = build_macos_cert_install_script(&path_str);
        let out = Command::new("/usr/bin/osascript")
            .args(["-e", script.as_str()])
            .output()
            .map_err(|e| format!("调用 osascript 安装钥匙串根证书失败: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(format!("安装 macOS 钥匙串根证书失败（或用户取消授权）: {err}"))
        }
    }

    pub fn uninstall_ca_cert(der: &[u8]) -> Result<(), String> {
        let tmp = TempCertFile::write_der("adgod-ca-remove", der)?;
        let path_str = tmp.0.to_string_lossy().to_string();
        let script = build_macos_cert_uninstall_script(&path_str);
        let out = Command::new("/usr/bin/osascript")
            .args(["-e", script.as_str()])
            .output()
            .map_err(|e| format!("调用 osascript 移除钥匙串根证书失败: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(format!("移除 macOS 钥匙串根证书失败: {err}"))
        }
    }
}

pub fn is_ca_installed(der: &[u8]) -> bool {
    #[cfg(target_os = "windows")]
    {
        imp::is_ca_installed(der)
    }
    #[cfg(target_os = "macos")]
    {
        mac_imp::is_ca_installed(der)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = der;
        false
    }
}

pub fn is_firefox_enterprise_roots_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        imp::is_firefox_enterprise_roots_enabled()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn set_firefox_enterprise_roots(enabled: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        imp::set_firefox_enterprise_roots(enabled)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        Ok(false)
    }
}

pub fn install_ca_cert(der: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        imp::install_ca_cert(der)
    }
    #[cfg(target_os = "macos")]
    {
        mac_imp::install_ca_cert(der)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = der;
        Err("Unsupported OS".into())
    }
}

pub fn uninstall_ca_cert(der: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        imp::uninstall_ca_cert(der)
    }
    #[cfg(target_os = "macos")]
    {
        mac_imp::uninstall_ca_cert(der)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = der;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_safe_macos_keychain_applescript_commands() {
        let install = build_macos_cert_install_script("/tmp/O'Brien dir/adgod \"ca\".cer");
        assert!(install.contains("/usr/bin/security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain"));
        assert!(install.contains("with administrator privileges"));
        assert!(install.contains("\\\"ca\\\""));
        assert!(install.contains(r#"O'\"'\"'Brien"#));

        let uninstall = build_macos_cert_uninstall_script("/tmp/adgod.cer");
        assert!(uninstall.contains("/usr/bin/security remove-trusted-cert -d '/tmp/adgod.cer'"));
    }
}
