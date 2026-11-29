//! Typed Tauri v2 IPC commands exposed to the React frontend.

use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::config::{AppConfig, SettingsPayload};
use crate::engine::EngineManager;
use crate::monitors::MonitorInfo;
use crate::net_interfaces::NetworkInterface;
use crate::status::{
    CaptureResult, LogEntry, RecordingResult, ShortcutResult, StatusSnapshot, StreamStats,
};

#[tauri::command]
pub fn get_status(engine: State<'_, Arc<EngineManager>>) -> StatusSnapshot {
    engine.status_snapshot()
}

#[tauri::command]
pub fn get_settings(engine: State<'_, Arc<EngineManager>>) -> SettingsPayload {
    let cfg = engine.config();
    SettingsPayload::from_config(&cfg)
}

// `async` runs the body on the Tauri runtime, not the UI thread. A sync command
// blocks the WebView UI thread; `restart` joins the mirror thread, and that
// thread updates the tray by waiting on the same UI thread (Windows hang).
#[tauri::command(async)]
pub fn save_settings(
    settings: AppConfig,
    engine: State<'_, Arc<EngineManager>>,
) -> Result<bool, String> {
    engine
        .inner()
        .update_settings(settings)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_stream_stats(engine: State<'_, Arc<EngineManager>>) -> StreamStats {
    engine.stream_stats()
}

#[tauri::command]
pub fn get_logs(engine: State<'_, Arc<EngineManager>>) -> Vec<LogEntry> {
    engine.logs()
}

#[tauri::command]
pub fn clear_logs(engine: State<'_, Arc<EngineManager>>) {
    engine.clear_logs();
}

#[tauri::command]
pub fn get_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command(async)]
pub fn start_receiver(engine: State<'_, Arc<EngineManager>>) -> Result<(), String> {
    engine.inner().start().map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn stop_receiver(engine: State<'_, Arc<EngineManager>>) {
    engine.stop();
}

#[tauri::command(async)]
pub fn restart_receiver(engine: State<'_, Arc<EngineManager>>) -> Result<(), String> {
    engine.inner().restart().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_audio_offset_ms(
    offset_ms: i32,
    engine: State<'_, Arc<EngineManager>>,
) -> Result<i32, String> {
    engine
        .set_audio_offset_ms(offset_ms)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_mirror_fullscreen(engine: State<'_, Arc<EngineManager>>) {
    engine.toggle_mirror_fullscreen();
}

#[tauri::command(async)]
pub fn set_always_on_top(
    enabled: bool,
    engine: State<'_, Arc<EngineManager>>,
) -> Result<(), String> {
    engine
        .set_always_on_top(enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reset_mirror_window(engine: State<'_, Arc<EngineManager>>) {
    engine.reset_mirror_window();
}

#[tauri::command(async)]
pub fn take_screenshot(engine: State<'_, Arc<EngineManager>>) -> CaptureResult {
    engine.take_screenshot()
}

#[tauri::command(async)]
pub fn start_recording(engine: State<'_, Arc<EngineManager>>) -> RecordingResult {
    engine.start_recording()
}

#[tauri::command(async)]
pub fn stop_recording(engine: State<'_, Arc<EngineManager>>) -> RecordingResult {
    engine.stop_recording()
}

#[tauri::command]
pub fn list_monitors(app: AppHandle) -> Vec<MonitorInfo> {
    crate::monitors::list_for_app(&app)
}

#[tauri::command]
pub fn list_network_interfaces() -> Vec<NetworkInterface> {
    crate::net_interfaces::list()
}

#[tauri::command]
pub fn open_captures_folder(
    app: AppHandle,
    engine: State<'_, Arc<EngineManager>>,
) -> Result<(), String> {
    let dir = engine.config().effective_captures_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy().as_ref(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_shortcuts() -> ShortcutResult {
    crate::shortcuts::create_shortcuts()
}

#[tauri::command]
pub fn hide_to_tray(app: AppHandle, engine: State<'_, Arc<EngineManager>>) {
    let eco = engine.config().eco_tray_mode;
    crate::tray::hide_dashboard_eco(&app, eco);
}
