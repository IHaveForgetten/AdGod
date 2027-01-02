use crate::state::AppState;
use std::{sync::Mutex, time::Duration};
use tauri::{
    AppHandle, CloseRequestApi, Emitter, ExitRequestApi, Manager, State, Window,
};
use tokio_util::sync::CancellationToken;

pub(crate) struct TrayIndicator(pub tauri::menu::CheckMenuItem<tauri::Wry>);

fn set_indicator(app: &AppHandle, active: bool) {
    if let Err(err) = app.state::<TrayIndicator>().0.set_checked(active) {
        tracing::warn!("Cannot update lightweight tray checkmark: {err}");
    }
}

#[derive(Default)]
pub(crate) struct Lifecycle(Mutex<WindowState>);

#[derive(Default)]
struct WindowState {
    timer: Option<CancellationToken>,
    destroying: bool,
    reopen: bool,
    page: Option<String>,
}

impl WindowState {
    fn cancel_timer(&mut self) {
        if let Some(token) = self.timer.take() {
            token.cancel();
        }
    }

    fn begin_release(&mut self) -> bool {
        if self.destroying {
            return false;
        }
        self.cancel_timer();
        self.page = None;
        self.destroying = true;
        true
    }

    fn request_open(&mut self, page: Option<String>) -> bool {
        self.cancel_timer();
        if page.is_some() {
            self.page = page;
        }
        self.reopen = self.destroying;
        !self.destroying
    }
}

// Both the extension bridge and the tray enter through the UI thread.
// Never hold the lifecycle lock across a native window call.
pub(crate) fn open(app: &AppHandle, page: Option<&str>) {
    let page = page
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || {
        let lifecycle = handle.state::<Lifecycle>();
        if !lifecycle.0.lock().unwrap().request_open(page) {
            return;
        }
        crate::show_main_window_sync(&handle);
        let Some(win) = handle.get_webview_window("main") else {
            lifecycle.0.lock().unwrap().page = None;
            return;
        };
        set_indicator(&handle, false);
        // A new frontend will also poll once after registering its listener.
        if lifecycle.0.lock().unwrap().page.is_some() {
            let _ = win.emit("navigation-pending", ());
        }
    }) {
        tracing::error!("Cannot schedule window activation: {err}");
    }
}

#[tauri::command]
pub(crate) fn take_navigation(state: State<'_, Lifecycle>) -> Option<String> {
    let mut state = state.0.lock().unwrap();
    if state.destroying {
        None
    } else {
        state.page.take()
    }
}

pub(crate) fn close(window: &Window, api: &CloseRequestApi) {
    let app = window.app_handle();
    let settings = app.state::<AppState>().snapshot_settings().general;
    if !settings.close_to_tray {
        return;
    }
    api.prevent_close();
    if window.hide().is_err() || !settings.lightweight_mode {
        return;
    }

    let token = CancellationToken::new();
    {
        let lifecycle = app.state::<Lifecycle>();
        let mut state = lifecycle.0.lock().unwrap();
        if state.destroying {
            return;
        }
        state.cancel_timer();
        state.page = None;
        state.timer = Some(token.clone());
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::select! {
            _ = token.cancelled() => return,
            _ = tokio::time::sleep(Duration::from_secs(settings.release_delay_seconds.into())) => {}
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            // The user may have reopened and hidden the window again while queued.
            if !token.is_cancelled() {
                release(&handle, false);
            }
        });
    });
}

// A one-shot tray action, independent of automatic release preferences.
pub(crate) fn enter_now(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        // Windows toggles check items before dispatching the click. Restore the
        // actual state even on a repeated click or a failed destroy request.
        set_indicator(&handle, handle.get_webview_window("main").is_none());
        release(&handle, true);
    });
}

fn release(app: &AppHandle, manual: bool) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    if !manual && win.is_visible().unwrap_or(true) {
        return;
    }
    let lifecycle = app.state::<Lifecycle>();
    if !lifecycle.0.lock().unwrap().begin_release() {
        return;
    }
    if let Err(err) = win.destroy() {
        lifecycle.0.lock().unwrap().destroying = false;
        tracing::warn!("Cannot release AdGod window: {err}");
    }
}

// Wry emits a code-less exit request after removing the last window.
// Explicit tray exit has a code and always goes through normal cleanup.
pub(crate) fn on_auto_exit(app: &AppHandle, api: &ExitRequestApi) {
    let reopen = {
        let lifecycle = app.state::<Lifecycle>();
        let mut state = lifecycle.0.lock().unwrap();
        if !state.destroying {
            return;
        }
        api.prevent_exit();
        state.destroying = false;
        state.cancel_timer();
        std::mem::take(&mut state.reopen)
    };
    app.state::<AppState>().log_bus.unsubscribe();
    set_indicator(app, true);
    if reopen {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { open(&app, None) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::models::GeneralSettings;

    #[test]
    fn old_settings_preserve_preferences_and_enable_lightweight() {
        let mut json = serde_json::to_value(GeneralSettings::default()).unwrap();
        let obj = json.as_object_mut().unwrap();
        obj.remove("lightweightMode");
        obj.remove("releaseDelaySeconds");
        obj.insert("closeToTray".into(), false.into());
        let settings: GeneralSettings = serde_json::from_value(json).unwrap();
        assert!(!settings.close_to_tray);
        assert_eq!(settings.release_delay_seconds, 30);
        assert!(settings.lightweight_mode);
    }

    #[test]
    fn manual_release_cancels_countdown_and_ignores_repeat_clicks() {
        let token = CancellationToken::new();
        let mut state = WindowState {
            timer: Some(token.clone()),
            page: Some("settings".into()),
            ..Default::default()
        };
        assert!(state.begin_release());
        assert!(token.is_cancelled());
        assert!(state.page.is_none());
        assert!(!state.request_open(Some("filtering-log".into())));
        assert!(!state.begin_release());
        assert!(state.reopen);
        assert_eq!(state.page.as_deref(), Some("filtering-log"));
    }

    #[test]
    fn reopen_cancels_timer_and_defers_navigation_during_destroy() {
        let token = CancellationToken::new();
        let mut state = WindowState {
            timer: Some(token.clone()),
            ..Default::default()
        };
        assert!(state.request_open(None));
        assert!(token.is_cancelled());
        state.destroying = true;
        assert!(!state.request_open(Some("filtering-log".into())));
        assert!(state.reopen);
        state.destroying = false;
        assert!(state.request_open(None));
        assert_eq!(state.page.as_deref(), Some("filtering-log"));
    }
}
