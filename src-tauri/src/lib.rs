//! NOVX Mirror v3 — Tauri v2 entry point & application lifecycle.

mod airplay_identity;
mod autostart;
mod commands;
mod config;
mod engine;
mod monitors;
mod net_interfaces;
mod secret;
mod shortcuts;
mod status;
mod tray;

use std::sync::Arc;

use tauri::{Manager, RunEvent, WindowEvent};

use crate::config::AppConfig;
use crate::engine::EngineManager;

#[cfg(windows)]
fn set_windows_aumid() {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    let aumid = if cfg!(debug_assertions) {
        "com.novx.mirror.app.dev"
    } else {
        "com.novx.mirror.app"
    };
    let wide: Vec<u16> = aumid.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(wide.as_ptr()));
    }
}

pub fn run() {
    #[cfg(windows)]
    set_windows_aumid();

    let initial_cfg = AppConfig::load();
    autostart::sync(initial_cfg.launch_at_login);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_or_recreate_dashboard(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            let engine = EngineManager::new(handle.clone(), initial_cfg.clone());
            app.manage(engine.clone());

            tray::init_tray(&handle, engine.clone())?;

            // macOS: keep native overlay titlebar with traffic lights for clean ergonomics.
            #[cfg(target_os = "macos")]
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_decorations(true);
                let _ = win.set_title_bar_style(tauri::TitleBarStyle::Overlay);
            }

            if initial_cfg.auto_start_receiver {
                let eng = engine.clone();
                std::thread::spawn(move || {
                    if let Err(e) = eng.start() {
                        eprintln!("[startup] auto-start skipped: {e:#}");
                    }
                });
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let mgr = window.app_handle().state::<Arc<EngineManager>>();
                    let cfg = mgr.config();
                    if cfg.minimize_to_tray {
                        api.prevent_close();
                        tray::hide_dashboard_eco(window.app_handle(), cfg.eco_tray_mode);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::get_settings,
            commands::save_settings,
            commands::get_stream_stats,
            commands::get_logs,
            commands::clear_logs,
            commands::get_version,
            commands::start_receiver,
            commands::stop_receiver,
            commands::restart_receiver,
            commands::set_audio_offset_ms,
            commands::toggle_mirror_fullscreen,
            commands::set_always_on_top,
            commands::reset_mirror_window,
            commands::take_screenshot,
            commands::start_recording,
            commands::stop_recording,
            commands::list_monitors,
            commands::list_network_interfaces,
            commands::open_captures_folder,
            commands::create_shortcuts,
            commands::hide_to_tray,
        ])
        .build(tauri::generate_context!())
        .expect("error building NOVX Mirror Tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event {
            // Keep running in the tray when all WebView windows are destroyed (Eco-Tray mode)
            // unless an explicit exit code was requested (Quit menu or minimize_to_tray=false).
            let stay_in_tray = code.is_none()
                && app_handle
                    .state::<Arc<EngineManager>>()
                    .config()
                    .minimize_to_tray;
            if stay_in_tray {
                api.prevent_exit();
            } else if !tray::shutdown_in_progress() {
                // Joining the mirror thread here never returns: its teardown emits
                // status, and the tray setters block until this UI thread pumps.
                api.prevent_exit();
                tray::request_shutdown(app_handle);
            }
        }
    });
}
