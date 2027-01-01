use std::path::{Path, PathBuf};
use tauri::WebviewWindow;

pub fn resolve_webview_data_dir(data_dir: &Path, is_elevated: bool) -> PathBuf {
    if is_elevated {
        data_dir.join("webview2-elevated")
    } else {
        data_dir.join("webview2")
    }
}

pub fn should_start_hidden(
    launched_minimized: bool,
    start_minimized_setting: bool,
    has_pending_import: bool,
) -> bool {
    if has_pending_import {
        false
    } else {
        launched_minimized || start_minimized_setting
    }
}

pub fn configure_webview2_user_data_folder(data_dir: &Path, is_elevated: bool) -> PathBuf {
    let dir = resolve_webview_data_dir(data_dir, is_elevated);
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(target_os = "windows")]
    {
        if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none() {
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &dir);
        }
    }
    dir
}

pub fn apply_window_effects(window: &WebviewWindow, dark_mode: Option<bool>) {
    #[cfg(target_os = "windows")]
    {
        if window_vibrancy::apply_mica(window, dark_mode).is_err() {
            let tint = match dark_mode {
                Some(true) => Some((24, 24, 27, 210)),
                Some(false) => Some((243, 244, 246, 220)),
                None => None,
            };
            let _ = window_vibrancy::apply_acrylic(window, tint);
        }
        apply_dwm_attributes(window, dark_mode);
    }
    #[cfg(target_os = "macos")]
    {
        let _ = dark_mode;
        let _ = window_vibrancy::apply_vibrancy(
            window,
            window_vibrancy::NSVisualEffectMaterial::HudWindow,
            None,
            Some(12.0),
        );
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (window, dark_mode);
    }
}

#[cfg(target_os = "windows")]
fn apply_dwm_attributes(window: &WebviewWindow, dark_mode: Option<bool>) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWINDOWATTRIBUTE, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };

    if let Ok(hwnd_raw) = window.hwnd() {
        let hwnd = HWND(hwnd_raw.0);
        unsafe {
            // Windows 11 rounded corners
            let corner: u32 = DWMWCP_ROUND.0 as u32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of::<u32>() as u32,
            );

            // Sync dark/light immersive titlebar & Mica frame
            if let Some(is_dark) = dark_mode {
                let val: i32 = if is_dark { 1 } else { 0 };
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWINDOWATTRIBUTE(DWMWA_USE_IMMERSIVE_DARK_MODE.0),
                    &val as *const _ as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }
}

pub fn update_window_theme(window: &WebviewWindow, theme: &str) {
    let dark_opt = match theme {
        "dark" => Some(true),
        "light" => Some(false),
        _ => None,
    };
    #[cfg(target_os = "windows")]
    {
        let _ = window_vibrancy::clear_mica(window);
        let _ = window_vibrancy::clear_acrylic(window);
        apply_window_effects(window, dark_opt);
    }
    #[cfg(target_os = "macos")]
    {
        let _ = window_vibrancy::clear_vibrancy(window);
        apply_window_effects(window, dark_opt);
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (window, dark_opt);
    }
}

pub fn refresh_window_attributes_on_show(window: &WebviewWindow, dark_mode: Option<bool>) {
    #[cfg(target_os = "windows")]
    {
        apply_dwm_attributes(window, dark_mode);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, dark_mode);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolates_webview_data_dir_by_elevation() {
        let base = Path::new(r"C:\Users\Alice\AppData\Roaming\AdGod\AdGod\data");
        let normal = resolve_webview_data_dir(base, false);
        let elevated = resolve_webview_data_dir(base, true);
        assert_ne!(normal, elevated);
        assert!(normal.ends_with("webview2"));
        assert!(elevated.ends_with("webview2-elevated"));
    }

    #[test]
    fn evaluates_start_hidden_rules_correctly() {
        assert!(!should_start_hidden(false, false, false));
        assert!(should_start_hidden(true, false, false));
        assert!(should_start_hidden(false, true, false));
        assert!(should_start_hidden(true, true, false));
        // Pending deep-link import must always surface the window
        assert!(!should_start_hidden(true, true, true));
        assert!(!should_start_hidden(true, false, true));
    }
}
