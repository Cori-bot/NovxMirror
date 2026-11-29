//! System tray icon (dynamic off/ready/connected/recording states), quick menu,
//! and Eco-Tray dashboard WebView lifecycle (destroy on hide -> near-zero idle RAM).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewWindowBuilder};

use crate::engine::EngineManager;
use crate::status::{ReceiverStatus, StatusSnapshot};

const TRAY_ID: &str = "novx-tray";

static SHUTDOWN_STARTED: AtomicBool = AtomicBool::new(false);

pub fn shutdown_in_progress() -> bool {
    SHUTDOWN_STARTED.load(Ordering::SeqCst)
}

/// Stop the mirror host on a background thread, then quit.
/// The UI thread must not join that host: teardown calls back into the tray.
pub fn request_shutdown(app: &AppHandle) {
    if SHUTDOWN_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let mgr = app.state::<Arc<EngineManager>>().inner().clone();
    let app_for_exit = app.clone();
    let spawned = std::thread::Builder::new()
        .name("novx-shutdown".into())
        .spawn(move || {
            mgr.stop_blocking();
            app_for_exit.exit(0);
        });
    if spawned.is_err() {
        app.exit(0);
    }
}

const ICON_OFF: &[u8] = include_bytes!("../icons/tray-off.png");
const ICON_READY: &[u8] = include_bytes!("../icons/tray-ready.png");
const ICON_CONNECTED: &[u8] = include_bytes!("../icons/tray-connected.png");
const ICON_RECORDING: &[u8] = include_bytes!("../icons/tray-recording.png");

fn tray_icon_for(snap: &StatusSnapshot) -> Option<Image<'static>> {
    let bytes = if snap.recording {
        ICON_RECORDING
    } else {
        match snap.status {
            ReceiverStatus::Connected => ICON_CONNECTED,
            ReceiverStatus::Waiting | ReceiverStatus::Starting => ICON_READY,
            ReceiverStatus::Stopped | ReceiverStatus::Error => ICON_OFF,
        }
    };
    Image::from_bytes(bytes).ok()
}

fn build_tray_menu(app: &AppHandle, snap: &StatusSnapshot) -> tauri::Result<Menu<tauri::Wry>> {
    let is_running = !matches!(snap.status, ReceiverStatus::Stopped | ReceiverStatus::Error);
    let is_connected = snap.status == ReceiverStatus::Connected;

    let open = MenuItem::with_id(app, "tray_open", "Ouvrir NOVX Mirror", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;

    let status_label = match snap.status {
        ReceiverStatus::Stopped => "Statut : Arrêté".to_string(),
        ReceiverStatus::Starting => "Statut : Démarrage…".to_string(),
        ReceiverStatus::Waiting => format!("En attente — {}", snap.receiver_name),
        ReceiverStatus::Connected => format!(
            "Connecté — {}",
            snap.device.as_deref().unwrap_or("Appareil AirPlay")
        ),
        ReceiverStatus::Error => "Statut : Erreur".to_string(),
    };
    let status_item = MenuItem::with_id(app, "tray_status", status_label, false, None::<&str>)?;

    let toggle = MenuItem::with_id(
        app,
        "tray_toggle",
        if is_running {
            "Arrêter le receiver"
        } else {
            "Démarrer le receiver"
        },
        true,
        None::<&str>,
    )?;

    let screenshot = MenuItem::with_id(
        app,
        "tray_screenshot",
        "Capture d'écran (PNG)",
        is_connected,
        None::<&str>,
    )?;

    let record = MenuItem::with_id(
        app,
        "tray_record",
        if snap.recording {
            "Arrêter l'enregistrement (MP4)"
        } else {
            "Enregistrer (MP4)"
        },
        is_connected,
        None::<&str>,
    )?;

    let topmost = CheckMenuItem::with_id(
        app,
        "tray_topmost",
        "Fenêtre miroir toujours au-dessus",
        true,
        snap.always_on_top,
        None::<&str>,
    )?;

    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "tray_quit", "Quitter NOVX Mirror", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &open,
            &sep1,
            &status_item,
            &toggle,
            &screenshot,
            &record,
            &topmost,
            &sep2,
            &quit,
        ],
    )
}

pub fn init_tray(app: &AppHandle, engine: Arc<EngineManager>) -> tauri::Result<()> {
    let snap = engine.status_snapshot();
    let menu = build_tray_menu(app, &snap)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("NOVX Mirror")
        .show_menu_on_left_click(false)
        .on_menu_event(move |app_handle, event| {
            let mgr = app_handle.state::<Arc<EngineManager>>().inner().clone();
            match event.id().as_ref() {
                "tray_open" => show_or_recreate_dashboard(app_handle),
                "tray_toggle" => {
                    std::thread::spawn(move || {
                        let s = mgr.status_snapshot();
                        if matches!(s.status, ReceiverStatus::Stopped | ReceiverStatus::Error) {
                            let _ = mgr.start();
                        } else {
                            mgr.stop();
                        }
                    });
                }
                "tray_screenshot" => {
                    let app = app_handle.clone();
                    std::thread::spawn(move || {
                        let res = mgr.take_screenshot();
                        if !res.ok {
                            if let Some(err) = res.error {
                                let _ = app.emit("novx:error", &err);
                            }
                        }
                    });
                }
                "tray_record" => {
                    let app = app_handle.clone();
                    std::thread::spawn(move || {
                        let res = if mgr.status_snapshot().recording {
                            mgr.stop_recording()
                        } else {
                            mgr.start_recording()
                        };
                        if !res.ok {
                            if let Some(err) = res.error {
                                let _ = app.emit("novx:error", &err);
                            }
                        }
                    });
                }
                "tray_topmost" => {
                    std::thread::spawn(move || {
                        let cur = mgr.status_snapshot().always_on_top;
                        let _ = mgr.set_always_on_top(!cur);
                    });
                }
                "tray_quit" => request_shutdown(app_handle),
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_or_recreate_dashboard(tray.app_handle());
            }
        });

    if let Some(icon) = tray_icon_for(&snap) {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

pub fn sync_tray_state(app: &AppHandle, snap: &StatusSnapshot) {
    let app = app.clone();
    let snap = snap.clone();
    let posted = app.clone();
    // `set_icon` / `set_tooltip` / `set_menu` wait on a main-thread channel.
    // Posting and returning keeps a GStreamer caller from deadlocking a UI
    // thread that is already inside `join`. On the UI thread this runs inline.
    let _ = app.run_on_main_thread(move || apply_tray_state(&posted, &snap));
}

fn apply_tray_state(app: &AppHandle, snap: &StatusSnapshot) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Some(icon) = tray_icon_for(snap) {
        let _ = tray.set_icon(Some(icon));
    }
    let tooltip = match snap.status {
        ReceiverStatus::Connected if snap.recording => format!(
            "NOVX Mirror — REC ({})",
            snap.device.as_deref().unwrap_or("AirPlay")
        ),
        ReceiverStatus::Connected => format!(
            "NOVX Mirror — Connecté ({})",
            snap.device.as_deref().unwrap_or("AirPlay")
        ),
        ReceiverStatus::Waiting => format!("NOVX Mirror — Prêt ({})", snap.receiver_name),
        ReceiverStatus::Starting => "NOVX Mirror — Démarrage…".to_string(),
        ReceiverStatus::Error => "NOVX Mirror — Erreur".to_string(),
        ReceiverStatus::Stopped => "NOVX Mirror — Arrêté".to_string(),
    };
    let _ = tray.set_tooltip(Some(&tooltip));
    if let Ok(menu) = build_tray_menu(app, snap) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// Show existing dashboard window or recreate it on demand if unloaded in Eco-Tray mode.
pub fn show_or_recreate_dashboard(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return;
    }

    if let Some(cfg) = app.config().app.windows.first().cloned() {
        match WebviewWindowBuilder::from_config(app, &cfg) {
            Ok(b) => {
                #[cfg(target_os = "macos")]
                let b = b
                    .decorations(true)
                    .title_bar_style(tauri::TitleBarStyle::Overlay)
                    .hidden_title(true);
                match b.build() {
                    Ok(win) => {
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                    Err(e) => eprintln!("[tray] failed to rebuild dashboard window: {e}"),
                }
            }
            Err(e) => eprintln!("[tray] failed to create WebviewWindowBuilder: {e}"),
        }
    }
}

/// Hide dashboard to tray; when `eco_mode` is true, destroys the WebView to free RAM.
pub fn hide_dashboard_eco(app: &AppHandle, eco_mode: bool) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = a.get_webview_window("main") {
            if eco_mode {
                let _ = win.destroy();
            } else {
                let _ = win.hide();
            }
        }
    });
}
