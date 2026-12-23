pub mod commands;
pub mod config;
pub mod dns;
pub mod engine;
pub mod proxy;
pub mod state;
pub mod system;
pub mod telemetry;

use state::AppState;
use std::time::Duration;
use system::{win_proxy, win_window};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

const TRAY_ACTIVE_PNG: &[u8] = include_bytes!("../icons/tray_active.png");
const TRAY_PAUSED_PNG: &[u8] = include_bytes!("../icons/tray_paused.png");

pub fn update_tray_visual(app: &AppHandle, protection_on: bool, proxy_on: bool) {
    if let Some(tray) = app.tray_by_id("adgod-tray") {
        let png = if protection_on || proxy_on {
            TRAY_ACTIVE_PNG
        } else {
            TRAY_PAUSED_PNG
        };
        if let Ok(img) = Image::from_bytes(png) {
            let _ = tray.set_icon(Some(img));
        }
        let tip = match (protection_on, proxy_on) {
            (true, true) => "AdGod — 保护与代理已开启",
            (true, false) => "AdGod — 保护已开启",
            (false, true) => "AdGod — 仅代理已开启",
            (false, false) => "AdGod — 已暂停",
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Install rustls ring crypto provider before any TLS operation
    let _ = rustls::crypto::ring::default_provider().install_default();

    let _ = tracing_subscriber::fmt()
        .with_env_filter("adgod_lib=info,warn")
        .try_init();

    let app_state = match AppState::init() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("AdGod failed to initialize state: {e}");
            panic!("{e}");
        }
    };

    // Recover from any abnormal exit that left Windows system proxy set
    win_proxy::recover_stale_proxy_on_startup(&app_state.data_dir);

    // Install panic hook to restore Windows system proxy on crash
    let panic_data_dir = app_state.data_dir.clone();
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = win_proxy::restore_system_proxy(&panic_data_dir);
        default_hook(info);
    }));

    let state_for_setup = app_state.clone();
    let state_for_exit = app_state.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(app_state)
        .setup(move |app| {
            // 1. Setup Windows 11 Mica & DWM rounded corners
            if let Some(win) = app.get_webview_window("main") {
                let settings = state_for_setup.snapshot_settings();
                let dark_opt = match settings.general.theme {
                    config::models::ThemeMode::Dark => Some(true),
                    config::models::ThemeMode::Light => Some(false),
                    config::models::ThemeMode::System => None,
                };
                win_window::apply_window_effects(&win, dark_opt);
                if settings.general.start_minimized {
                    let _ = win.hide();
                }
            }

            // 2. Setup System Tray
            let open_item = MenuItem::with_id(app, "open", "打开 AdGod", true, None::<&str>)?;
            let toggle_item =
                MenuItem::with_id(app, "toggle", "切换全局保护", true, None::<&str>)?;
            let toggle_proxy_item =
                MenuItem::with_id(app, "toggle-proxy", "切换内置代理", true, None::<&str>)?;
            let log_item = MenuItem::with_id(app, "log", "实时过滤日志", true, None::<&str>)?;
            let update_item =
                MenuItem::with_id(app, "update", "检查规则更新", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出 AdGod", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &open_item,
                    &toggle_item,
                    &toggle_proxy_item,
                    &log_item,
                    &update_item,
                    &sep,
                    &quit_item,
                ],
            )?;

            let init_cfg = state_for_setup.snapshot_settings();
            let initial_enabled = init_cfg.protection_enabled;
            let initial_proxy_on = init_cfg.outbound_proxy.enabled;
            let initial_png = if initial_enabled || initial_proxy_on {
                TRAY_ACTIVE_PNG
            } else {
                TRAY_PAUSED_PNG
            };
            let tray_icon = Image::from_bytes(initial_png)?;

            let _tray = TrayIconBuilder::with_id("adgod-tray")
                .icon(tray_icon)
                .tooltip(match (initial_enabled, initial_proxy_on) {
                    (true, true) => "AdGod — 保护与代理已开启",
                    (true, false) => "AdGod — 保护已开启",
                    (false, true) => "AdGod — 仅代理已开启",
                    (false, false) => "AdGod — 已暂停",
                })
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main_window(app),
                    "log" => {
                        show_main_window(app);
                        let _ = app.emit("navigate", "filtering-log");
                    }
                    "toggle" => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let st = app_handle.state::<AppState>();
                            let mut cfg = st.snapshot_settings();
                            let next_on = !cfg.protection_enabled;
                            if next_on {
                                if let Some(ext) = win_proxy::detect_external_system_proxy(
                                    &st.data_dir,
                                    &cfg.network.proxy_host,
                                    cfg.network.proxy_port,
                                ) {
                                    cfg.outbound_proxy.auto_detected_proxy = Some(ext);
                                }
                                if let Err(err) = st
                                    .proxy
                                    .ensure_started(
                                        cfg.network.proxy_host.clone(),
                                        cfg.network.proxy_port,
                                    )
                                    .await
                                {
                                    tracing::error!("Tray toggle failed to start proxy: {err}");
                                    return;
                                }
                            }
                            cfg.protection_enabled = next_on;
                            let st_save = st.inner().clone();
                            let saved_res = tokio::task::spawn_blocking(move || {
                                st_save.save_light(cfg, true)
                            })
                            .await;
                            if let Ok(Ok(saved)) = saved_res {
                                if saved.network.manage_system_proxy {
                                    let need_proxy =
                                        saved.protection_enabled || saved.outbound_proxy.enabled;
                                    let dd = st.data_dir.clone();
                                    if need_proxy {
                                        let h = saved.network.proxy_host.clone();
                                        let p = saved.network.proxy_port;
                                        let _ = tokio::task::spawn_blocking(move || {
                                            win_proxy::enable_system_proxy(&dd, &h, p)
                                        })
                                        .await;
                                    } else {
                                        let _ = tokio::task::spawn_blocking(move || {
                                            win_proxy::restore_system_proxy(&dd)
                                        })
                                        .await;
                                    }
                                }
                                update_tray_visual(
                                    &app_handle,
                                    saved.protection_enabled,
                                    saved.outbound_proxy.enabled,
                                );
                                let _ = app_handle.emit("protection-changed", next_on);
                            }
                        });
                    }
                    "toggle-proxy" => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let st = app_handle.state::<AppState>();
                            let mut cfg = st.snapshot_settings();
                            let next_on = !cfg.outbound_proxy.enabled;
                            if next_on {
                                if cfg.outbound_proxy.mode == config::models::OutboundMode::Direct {
                                    let has_explicit = !cfg.outbound_proxy.nodes.is_empty()
                                        || !cfg.outbound_proxy.profiles.is_empty()
                                        || cfg.outbound_proxy.clash_api.enabled
                                        || cfg.outbound_proxy.managed_core.enabled;
                                    cfg.outbound_proxy.mode = if has_explicit {
                                        config::models::OutboundMode::Rules
                                    } else {
                                        config::models::OutboundMode::AutoChain
                                    };
                                }
                                if let Err(err) = st
                                    .proxy
                                    .ensure_started(
                                        cfg.network.proxy_host.clone(),
                                        cfg.network.proxy_port,
                                    )
                                    .await
                                {
                                    tracing::error!("Tray proxy toggle failed to bind port: {err}");
                                    return;
                                }
                            } else {
                                st.core_runner.stop();
                            }
                            cfg.outbound_proxy.enabled = next_on;
                            let st_save = st.inner().clone();
                            let saved_res = tokio::task::spawn_blocking(move || {
                                st_save.save_light(cfg, true)
                            })
                            .await;
                            if let Ok(Ok(saved)) = saved_res {
                                if saved.network.manage_system_proxy {
                                    let need_proxy =
                                        saved.protection_enabled || saved.outbound_proxy.enabled;
                                    let dd = st.data_dir.clone();
                                    if need_proxy {
                                        let h = saved.network.proxy_host.clone();
                                        let p = saved.network.proxy_port;
                                        let _ = tokio::task::spawn_blocking(move || {
                                            win_proxy::enable_system_proxy(&dd, &h, p)
                                        })
                                        .await;
                                    } else {
                                        let _ = tokio::task::spawn_blocking(move || {
                                            win_proxy::restore_system_proxy(&dd)
                                        })
                                        .await;
                                    }
                                }
                                update_tray_visual(
                                    &app_handle,
                                    saved.protection_enabled,
                                    saved.outbound_proxy.enabled,
                                );
                                let _ = app_handle.emit("proxy-changed", next_on);
                            }
                        });
                    }
                    "update" => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let st = app_handle.state::<AppState>();
                            let mut cfg = st.snapshot_settings();
                            let proxy_url = crate::proxy::outbound::active_internal_proxy_url(&cfg);
                            for sub in cfg.ad_blocker.subscriptions.iter_mut() {
                                if sub.enabled && !sub.builtin {
                                    let _ = engine::filter_updater::download_subscription(
                                        sub,
                                        &st.data_dir,
                                        proxy_url.as_deref(),
                                    )
                                    .await;
                                }
                            }
                            let _ = st.save_and_sync(cfg);
                            let _ = app_handle.emit("filters-updated", true);
                        });
                    }
                    "quit" => {
                        let st = app.state::<AppState>();
                        st.core_runner.stop();
                        let _ = win_proxy::restore_system_proxy(&st.data_dir);
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            // 3. Compile downloaded external filter lists in background right after window opens
            state_for_setup.spawn_background_adblock_load(Some(app.handle().clone()));

            // 4. Start local HTTP/HTTPS proxy & local DNS server on startup
            let startup_state = state_for_setup.clone();
            tauri::async_runtime::spawn(async move {
                let cfg = startup_state.snapshot_settings();
                if cfg.dns.enabled {
                    startup_state.dns.start_listener(cfg.dns.listen_port).await;
                }
                match startup_state
                    .proxy
                    .ensure_started(cfg.network.proxy_host.clone(), cfg.network.proxy_port)
                    .await
                {
                    Ok(()) => {
                        if (cfg.protection_enabled || cfg.outbound_proxy.enabled)
                            && cfg.network.manage_system_proxy
                        {
                            let _ = win_proxy::enable_system_proxy(
                                &startup_state.data_dir,
                                &cfg.network.proxy_host,
                                cfg.network.proxy_port,
                            );
                        }
                    }
                    Err(err) => {
                        tracing::error!("Startup proxy bind failed: {err}");
                    }
                }
                if cfg.outbound_proxy.enabled
                    && cfg.outbound_proxy.managed_core.enabled
                    && !cfg.outbound_proxy.nodes.is_empty()
                {
                    if let Err(err) = startup_state
                        .core_runner
                        .start(&startup_state.data_dir, &cfg)
                        .await
                    {
                        tracing::warn!("Startup managed core auto-start failed: {err}");
                    }
                }
            });

            // 4. Batched filtering log & stats emitter (every 150ms)
            let app_emit = app.handle().clone();
            let log_bus = state_for_setup.log_bus.clone();
            let stats_db = state_for_setup.stats_db.clone();
            tauri::async_runtime::spawn(async move {
                let mut tick_count: u64 = 0;
                loop {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    let batch = log_bus.drain_pending();
                    if !batch.is_empty() {
                        let _ = app_emit.emit("filtering-log-batch", &batch);
                    }
                    tick_count += 1;
                    if tick_count % 14 == 0 {
                        let stats = stats_db.query_bundle("24h");
                        let _ = app_emit.emit("stats-tick", &stats);
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let st = window.app_handle().state::<AppState>();
                if st.snapshot_settings().general.close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard_state,
            commands::toggle_protection,
            commands::toggle_proxy,
            commands::update_settings,
            commands::set_window_theme,
            commands::emergency_reset_proxy,
            commands::toggle_subscription,
            commands::add_subscription,
            commands::remove_subscription,
            commands::update_single_filter,
            commands::update_all_filters,
            commands::save_user_rules,
            commands::add_quick_rule,
            commands::save_allowlist,
            commands::set_ad_blocker_enabled,
            commands::update_stealth_settings,
            commands::update_browsing_security,
            commands::update_threat_list,
            commands::get_temp_bypasses,
            commands::remove_temp_bypass,
            commands::update_dns_settings,
            commands::test_dns_latency,
            commands::add_custom_dns_server,
            commands::clear_dns_cache,
            commands::get_dns_status,
            commands::apply_system_dns_port53,
            commands::restore_system_dns,
            commands::get_cert_status,
            commands::install_root_ca,
            commands::uninstall_root_ca,
            commands::regenerate_root_ca,
            commands::export_root_ca,
            commands::update_network_settings,
            commands::set_firefox_enterprise_roots,
            commands::clear_pinned_bypass,
            commands::get_managed_apps,
            commands::update_app_filtering,
            commands::remove_managed_app,
            commands::get_extensions,
            commands::toggle_extension,
            commands::save_extension,
            commands::install_extension_url,
            commands::delete_extension,
            commands::get_filtering_logs,
            commands::clear_filtering_logs,
            commands::get_statistics,
            commands::clear_statistics,
            commands::update_outbound_proxy,
            commands::detect_local_proxy,
            commands::test_outbound_proxy,
            commands::import_proxy_uri,
            commands::import_proxy_subscription,
            commands::refresh_proxy_subscription,
            commands::delete_proxy_subscription,
            commands::delete_proxy_node,
            commands::select_proxy_node,
            commands::test_proxy_node_latency,
            commands::batch_test_proxy_latencies,
            commands::sync_clash_api_proxies,
            commands::set_clash_api_mode,
            commands::get_managed_core_status,
            commands::start_managed_core,
            commands::stop_managed_core,
            commands::export_diagnostics,
        ])
        .build(tauri::generate_context!())
        .expect("error while building AdGod application");

    app.run(move |_handle, event| {
        if let RunEvent::Exit = event {
            state_for_exit.core_runner.stop();
            state_for_exit.proxy.stop();
            state_for_exit.dns.stop_listener();
            let _ = win_proxy::restore_system_proxy(&state_for_exit.data_dir);
        }
    });
}
