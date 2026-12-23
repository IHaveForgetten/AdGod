use tauri::WebviewWindow;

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
    #[cfg(not(target_os = "windows"))]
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
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, dark_opt);
    }
}
