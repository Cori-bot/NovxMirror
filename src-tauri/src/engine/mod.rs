//! Unified AirPlay engine controller, option builder, telemetry parser, and
//! platform-specific native mirror window drivers (Windows Win32 & macOS NSView).

#[cfg(windows)]
pub mod windows;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(not(any(windows, target_os = "macos")))]
pub mod stub;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use chrono::Local;
use tauri::{AppHandle, Emitter, Manager};

use crate::config::{AppConfig, AvSyncMode, ConnectBehavior};
use crate::status::{
    CaptureResult, LogEntry, ReceiverStatus, RecordingResult, Resolution, StatusSnapshot,
    StreamStats,
};

const MAX_LOGS: usize = 500;
const STATS_EMIT_INTERVAL: Duration = Duration::from_millis(500);

#[cfg(windows)]
type PlatformEngine = windows::Engine;
#[cfg(target_os = "macos")]
type PlatformEngine = macos::Engine;
#[cfg(not(any(windows, target_os = "macos")))]
type PlatformEngine = stub::Engine;

/// Resolve the bundled `uxplay-core.{dll,dylib,so}` path next to the exe,
/// under Tauri's `resources/bin/`, or in dev workspace paths.
pub fn resolve_core_lib_path(app: &AppHandle) -> Option<PathBuf> {
    let lib_name = if cfg!(windows) {
        "uxplay-core.dll"
    } else if cfg!(target_os = "macos") {
        "uxplay-core.dylib"
    } else {
        "uxplay-core.so"
    };

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(lib_name));
            candidates.push(dir.join("bin").join(lib_name));
            candidates.push(dir.join("resources").join("bin").join(lib_name));
            // macOS .app bundle: Contents/MacOS/novx-mirror -> Contents/Frameworks/uxplay-core.dylib
            if let Some(contents) = dir.parent() {
                candidates.push(contents.join("Frameworks").join(lib_name));
                candidates.push(contents.join("Resources").join("bin").join(lib_name));
            }
        }
    }
    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("bin").join(lib_name));
        candidates.push(res_dir.join(lib_name));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("src-tauri").join("resources").join("bin").join(lib_name));
        candidates.push(cwd.join("bin").join(lib_name));
        candidates.push(cwd.join("third_party").join("uxplay").join("build").join(lib_name));
    }

    candidates.into_iter().find(|p| p.is_file())
}

#[cfg(windows)]
fn set_process_env(key: &str, val: &std::ffi::OsStr) {
    // Rust MSVC's `std::env::set_var` only calls Win32 `SetEnvironmentVariableW`,
    // which does NOT refresh UCRT's `_wenviron` table read by MinGW/GLib `g_getenv`.
    // Calling `_wputenv_s` keeps both Win32 PEB and UCRT/GLib 100% in sync!
    extern "C" {
        fn _wputenv_s(varname: *const u16, value_string: *const u16) -> i32;
    }
    std::env::set_var(key, val);
    let k_w: Vec<u16> = key.encode_utf16().chain(std::iter::once(0)).collect();
    let v_w: Vec<u16> = val
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let _ = _wputenv_s(k_w.as_ptr(), v_w.as_ptr());
    }
}

#[cfg(not(windows))]
fn set_process_env(key: &str, val: &std::ffi::OsStr) {
    std::env::set_var(key, val);
}

fn normalize_win_path(p: &std::path::Path) -> PathBuf {
    crate::config::strip_verbatim_prefix(p.to_path_buf())
}

/// Configure GStreamer / GIO TLS environment variables relative to the engine directory
/// BEFORE `uxplay-core` calls `gst_init_check`.
pub fn configure_runtime_env(core_lib_path: &std::path::Path) {
    let clean_core = normalize_win_path(core_lib_path);
    let Some(dir) = clean_core.parent() else {
        return;
    };

    #[cfg(windows)]
    {
        // Put our runtime dir ahead of System32 so our embedded mDNS shim (dnssd.dll)
        // ALWAYS wins over Apple's broken System32\dnssd.dll and GStreamer DLLs resolve cleanly.
        let dir_wide: Vec<u16> = dir
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let _ = ::windows::Win32::System::LibraryLoader::SetDllDirectoryW(
                ::windows::core::PCWSTR(dir_wide.as_ptr()),
            );
        }

        let mut path_entries = vec![dir.to_string_lossy().into_owned()];
        if let Ok(existing) = std::env::var("PATH") {
            path_entries.push(existing);
        }
        set_process_env("PATH", std::ffi::OsStr::new(&path_entries.join(";")));

        let plugin_candidates = [dir.join("gstreamer-1.0"), dir.join("lib").join("gstreamer-1.0")];
        if let Some(plug) = plugin_candidates.into_iter().find(|p| p.is_dir()) {
            set_process_env("GST_PLUGIN_SYSTEM_PATH_1_0", plug.as_os_str());
            set_process_env("GST_PLUGIN_PATH_1_0", plug.as_os_str());
            set_process_env("GST_PLUGIN_SYSTEM_PATH", plug.as_os_str());
        }

        let gio_candidates = [
            dir.join("gio").join("modules"),
            dir.join("lib").join("gio").join("modules"),
        ];
        if let Some(gio) = gio_candidates.into_iter().find(|p| p.is_dir()) {
            set_process_env("GIO_EXTRA_MODULES", gio.as_os_str());
        }

        let reg = crate::config::data_dir().join("gst-registry-v3.bin");
        let _ = std::fs::create_dir_all(crate::config::data_dir());
        set_process_env("GST_REGISTRY_1_0", reg.as_os_str());
        set_process_env(
            "GST_PLUGIN_FEATURE_RANK",
            std::ffi::OsStr::new("d3d11h264dec:max,d3d11h265dec:max"),
        );
    }

    #[cfg(target_os = "macos")]
    {
        // Inside Novx.app: Contents/Frameworks/GStreamer or Contents/Resources/GStreamer
        if let Some(contents) = dir.parent() {
            let gst_root = if contents.join("Resources").join("GStreamer").is_dir() {
                contents.join("Resources").join("GStreamer")
            } else {
                contents.join("Frameworks").join("GStreamer")
            };
            let plugs = gst_root.join("lib").join("gstreamer-1.0");
            if plugs.is_dir() {
                set_process_env("GST_PLUGIN_SYSTEM_PATH_1_0", plugs.as_os_str());
                set_process_env("GST_PLUGIN_PATH_1_0", plugs.as_os_str());
                set_process_env("GST_PLUGIN_SYSTEM_PATH", plugs.as_os_str());
                let scanner = gst_root
                    .join("libexec")
                    .join("gstreamer-1.0")
                    .join("gst-plugin-scanner");
                if scanner.is_file() {
                    set_process_env("GST_PLUGIN_SCANNER_1_0", scanner.as_os_str());
                }
                let gio = gst_root.join("lib").join("gio").join("modules");
                if gio.is_dir() {
                    set_process_env("GIO_EXTRA_MODULES", gio.as_os_str());
                }
            }
        }
        let reg = crate::config::data_dir().join("gst-registry-v3.bin");
        let _ = std::fs::create_dir_all(crate::config::data_dir());
        set_process_env("GST_REGISTRY_1_0", reg.as_os_str());
    }

    // Minimal GST_DEBUG so we never flood the streaming thread.
    set_process_env("GST_DEBUG", std::ffi::OsStr::new("*:2"));
}

/// Build the UxPlay CLI option tail shared across Windows & macOS, with proper
/// A/V timestamp sync, low-latency audio sink defaults, PIN, NIC bind, and identity.
pub fn build_uxplay_options(cfg: &AppConfig) -> String {
    let mut a: Vec<String> = Vec::new();
    if cfg.debug_logging {
        a.push("-d".into());
    }
    a.extend(["-nh", "-nohold", "-nc", "-hls"].iter().map(|s| (*s).to_string()));
    crate::airplay_identity::append_engine_identity_args(&mut a);

    let (w, h, fps) = cfg.video_profile.dimensions_and_fps();
    a.extend(["-s".into(), format!("{w}x{h}@{fps}")]);
    a.extend(["-fps".into(), fps.to_string()]);

    if cfg.enable_h265 {
        a.push("-h265".into());
    }

    // Audio / Video sync strategy (eliminates progressive lip-sync drift).
    match cfg.av_sync_mode {
        AvSyncMode::Sync => {
            a.extend(["-vsync".into(), cfg.audio_offset_ms.to_string()]);
        }
        AvSyncMode::LowLatency => {
            a.extend(["-vsync".into(), "no".into()]);
            a.extend(["-al".into(), "0.05".into()]);
        }
    }

    // Video decoder & hardware sink per OS.
    #[cfg(windows)]
    {
        let h264_dec = match cfg.video_decoder.as_str() {
            "d3d12" => "d3d12h264dec",
            "nvidia" => "nvh264dec",
            "software" => "avdec_h264",
            _ => "d3d11h264dec",
        };
        a.extend(["-vd".into(), h264_dec.to_string()]);
        a.extend([
            "-vs".into(),
            "\"d3d11videosink fullscreen-toggle-mode=none processing-deadline=0 qos=TRUE max-lateness=30000000\""
                .into(),
        ]);
    }
    #[cfg(target_os = "macos")]
    {
        let dec = match cfg.video_decoder.as_str() {
            "software" => "avdec_h264",
            _ => "vtdec",
        };
        a.extend(["-vd".into(), dec.to_string()]);
        a.extend(["-vs".into(), "avlayer".into()]);
    }

    // Audio output (low-latency WASAPI2 on Windows, low-latency CoreAudio on macOS).
    if !cfg.audio_enabled {
        a.push("-na".into());
    } else {
        #[cfg(windows)]
        let sink = match cfg.audio_sink.as_str() {
            "wasapisink" => "\"wasapisink buffer-time=40000 latency-time=10000\"",
            "directsoundsink" => "\"directsoundsink buffer-time=40000 latency-time=10000\"",
            "autoaudiosink" => "autoaudiosink",
            // Default "auto" / "wasapi2sink": modern Windows 10/11 low-latency WASAPI2
            // (audio_renderer.c falls back to autoaudiosink automatically if unavailable).
            _ => "\"wasapi2sink low-latency=true\"",
        };
        #[cfg(target_os = "macos")]
        let sink = match cfg.audio_sink.as_str() {
            "autoaudiosink" => "autoaudiosink",
            _ => "\"osxaudiosink buffer-time=30000 latency-time=10000\"",
        };
        #[cfg(not(any(windows, target_os = "macos")))]
        let sink = "autoaudiosink";
        a.extend(["-as".into(), sink.to_string()]);
    }

    if cfg.pin_enabled {
        if let Some(pin) = cfg.pin.as_deref().and_then(crate::config::normalize_four_digit_pin) {
            a.extend(["-pin".into(), pin]);
        }
    }

    if let Some(ip) = crate::net_interfaces::bind_arg(cfg.bind_ip.as_deref()) {
        a.extend(["-bind".into(), ip.to_string()]);
    }

    a.push("-FPSdata".into());
    a.join(" ")
}

#[derive(Default)]
struct PlistParser {
    inside: bool,
    current_key: Option<String>,
    values: HashMap<String, f64>,
}

impl PlistParser {
    fn feed(&mut self, line: &str) -> Option<HashMap<String, f64>> {
        let t = line.trim();
        if t.starts_with("<plist") {
            self.inside = true;
            self.current_key = None;
            self.values.clear();
            return None;
        }
        if !self.inside {
            return None;
        }
        if t.starts_with("</plist>") {
            self.inside = false;
            self.current_key = None;
            return Some(std::mem::take(&mut self.values));
        }
        if let Some(rest) = t.strip_prefix("<key>") {
            if let Some(key) = rest.strip_suffix("</key>") {
                self.current_key = Some(key.to_string());
                return None;
            }
        }
        for tag in ["integer", "real"] {
            let open = format!("<{tag}>");
            let close = format!("</{tag}>");
            if let Some(rest) = t.strip_prefix(&open) {
                if let Some(val) = rest.strip_suffix(&close) {
                    if let (Some(k), Ok(num)) = (self.current_key.take(), val.parse::<f64>()) {
                        if num.is_finite() {
                            self.values.insert(k, num);
                        }
                    }
                    return None;
                }
            }
        }
        None
    }
}

struct SharedState {
    config: AppConfig,
    status: ReceiverStatus,
    device: Option<String>,
    connected_at_ms: Option<i64>,
    last_error: Option<String>,
    recording: bool,
    recording_path: Option<String>,
    recording_started_at_ms: Option<i64>,
    mirror_fullscreen: bool,
    stats: StreamStats,
    logs: VecDeque<LogEntry>,
    plist: PlistParser,
    last_stats_emit: Instant,
    engine_available: bool,
}

impl SharedState {
    fn new(config: AppConfig, engine_available: bool) -> Self {
        let stats = StreamStats {
            audio_enabled: config.audio_enabled,
            av_sync_active: config.av_sync_mode == AvSyncMode::Sync,
            audio_offset_ms: config.audio_offset_ms,
            ..Default::default()
        };
        Self {
            mirror_fullscreen: false,
            config,
            status: ReceiverStatus::Stopped,
            device: None,
            connected_at_ms: None,
            last_error: None,
            recording: false,
            recording_path: None,
            recording_started_at_ms: None,
            stats,
            logs: VecDeque::with_capacity(MAX_LOGS),
            plist: PlistParser::default(),
            last_stats_emit: Instant::now() - STATS_EMIT_INTERVAL,
            engine_available,
        }
    }

    fn snapshot(&self) -> StatusSnapshot {
        StatusSnapshot {
            status: self.status,
            device: self.device.clone(),
            connected_at_ms: self.connected_at_ms,
            receiver_name: self.config.name.clone(),
            message: self.last_error.clone(),
            recording: self.recording,
            recording_started_at_ms: self.recording_started_at_ms,
            mirror_fullscreen: self.mirror_fullscreen,
            always_on_top: self.config.always_on_top,
            engine_available: self.engine_available,
        }
    }
}

pub struct EngineManager {
    app: AppHandle,
    platform: PlatformEngine,
    state: Arc<Mutex<SharedState>>,
}

impl EngineManager {
    pub fn new(app: AppHandle, config: AppConfig) -> Arc<Self> {
        let engine_available = resolve_core_lib_path(&app).is_some();
        let state = Arc::new(Mutex::new(SharedState::new(config, engine_available)));
        Arc::new(Self {
            app: app.clone(),
            platform: PlatformEngine::new(app),
            state,
        })
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, SharedState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn config(&self) -> AppConfig {
        self.lock_state().config.clone()
    }

    pub fn status_snapshot(&self) -> StatusSnapshot {
        self.lock_state().snapshot()
    }

    pub fn stream_stats(&self) -> StreamStats {
        self.lock_state().stats.clone()
    }

    pub fn logs(&self) -> Vec<LogEntry> {
        self.lock_state().logs.iter().cloned().collect()
    }

    pub fn clear_logs(&self) {
        self.lock_state().logs.clear();
    }

    pub fn start(self: &Arc<Self>) -> Result<()> {
        // Reap a host that `stop()` only signalled. Its Stopped callback must
        // land before we publish Starting, and the join must not run on the UI thread.
        self.platform.finish_stop();

        let Some(lib_path) = resolve_core_lib_path(&self.app) else {
            let msg = "Moteur uxplay-core introuvable. Compilez uxplay-core ou utilisez un build complet.";
            {
                let mut st = self.lock_state();
                st.engine_available = false;
                st.status = ReceiverStatus::Error;
                st.last_error = Some(msg.to_string());
            }
            self.emit_status();
            return Err(anyhow!(msg));
        };

        configure_runtime_env(&lib_path);

        let cfg = {
            let mut st = self.lock_state();
            st.engine_available = true;
            st.status = ReceiverStatus::Starting;
            st.last_error = None;
            st.device = None;
            st.connected_at_ms = None;
            st.recording = false;
            st.recording_path = None;
            st.recording_started_at_ms = None;
            st.stats = StreamStats {
                audio_enabled: st.config.audio_enabled,
                av_sync_active: st.config.av_sync_mode == AvSyncMode::Sync,
                audio_offset_ms: st.config.audio_offset_ms,
                ..Default::default()
            };
            st.config.clone()
        };
        self.emit_status();
        self.emit_stats(true);

        let weak = Arc::downgrade(self);
        let on_line = Arc::new(move |level: i32, line: String| {
            if let Some(mgr) = weak.upgrade() {
                mgr.handle_engine_log(level, &line);
            }
        });
        let weak_status = Arc::downgrade(self);
        let on_event = Arc::new(move |ev: EngineLifecycleEvent| {
            if let Some(mgr) = weak_status.upgrade() {
                mgr.handle_lifecycle_event(ev);
            }
        });

        self.platform.start(&cfg, &lib_path, on_line, on_event)
    }

    pub fn stop(&self) {
        self.platform.stop();
        self.mark_stopped();
    }

    pub fn stop_blocking(&self) {
        self.platform.stop_blocking();
        self.mark_stopped();
    }

    fn mark_stopped(&self) {
        {
            let mut st = self.lock_state();
            st.status = ReceiverStatus::Stopped;
            st.device = None;
            st.connected_at_ms = None;
            st.recording = false;
            st.recording_path = None;
            st.recording_started_at_ms = None;
            st.mirror_fullscreen = false;
            st.stats = StreamStats {
                audio_enabled: st.config.audio_enabled,
                av_sync_active: st.config.av_sync_mode == AvSyncMode::Sync,
                audio_offset_ms: st.config.audio_offset_ms,
                ..Default::default()
            };
        }
        self.emit_status();
        self.emit_stats(true);
    }

    pub fn restart(self: &Arc<Self>) -> Result<()> {
        self.stop_blocking();
        std::thread::sleep(Duration::from_millis(160));
        self.start()
    }

    /// Persist settings and apply live (or restart engine only if needed).
    pub fn update_settings(self: &Arc<Self>, incoming: AppConfig) -> Result<bool> {
        let (prev, was_running, is_recording) = {
            let st = self.lock_state();
            (
                st.config.clone(),
                !matches!(st.status, ReceiverStatus::Stopped | ReceiverStatus::Error),
                st.recording,
            )
        };
        let next = crate::config::merge_incoming_pin(&prev, incoming);

        let needs_restart = prev.needs_engine_restart(&next);
        if needs_restart && is_recording {
            return Ok(false);
        }

        next.save()?;
        crate::autostart::sync(next.launch_at_login);

        let offset_changed = prev.audio_offset_ms != next.audio_offset_ms;
        let topmost_changed = prev.always_on_top != next.always_on_top;

        {
            let mut st = self.lock_state();
            st.config = next.clone();
            st.stats.audio_enabled = next.audio_enabled;
            st.stats.av_sync_active = next.av_sync_mode == AvSyncMode::Sync;
            st.stats.audio_offset_ms = next.audio_offset_ms;
        }

        if topmost_changed {
            self.platform.set_topmost(next.always_on_top);
        }
        if offset_changed && was_running && !needs_restart {
            let _ = self.platform.set_audio_offset_ms(next.audio_offset_ms);
        }

        self.emit_stats(true);
        self.emit_status();

        if needs_restart && was_running {
            self.restart()?;
        }

        Ok(true)
    }

    /// Live A/V lip-sync offset adjustment (-250..=250 ms) without restarting AirPlay.
    pub fn set_audio_offset_ms(&self, offset_ms: i32) -> Result<i32> {
        let clamped = offset_ms.clamp(-250, 250);
        let (cfg_to_save, running) = {
            let mut st = self.lock_state();
            st.config.audio_offset_ms = clamped;
            st.stats.audio_offset_ms = clamped;
            (
                st.config.clone(),
                !matches!(st.status, ReceiverStatus::Stopped | ReceiverStatus::Error),
            )
        };
        cfg_to_save.save()?;
        if running {
            self.platform.set_audio_offset_ms(clamped)?;
        }
        self.emit_stats(true);
        Ok(clamped)
    }

    pub fn toggle_mirror_fullscreen(&self) {
        self.platform.toggle_fullscreen();
    }

    pub fn set_always_on_top(&self, on: bool) -> Result<()> {
        let cfg_to_save = {
            let mut st = self.lock_state();
            st.config.always_on_top = on;
            st.config.clone()
        };
        cfg_to_save.save()?;
        self.platform.set_topmost(on);
        self.emit_status();
        Ok(())
    }

    pub fn reset_mirror_window(&self) {
        self.platform.reset_window_fit();
    }

    /// Native PNG screenshot straight from the decoded frame in `uxplay-core`.
    pub fn take_screenshot(&self) -> CaptureResult {
        let dir = {
            let st = self.lock_state();
            st.config.effective_captures_dir()
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return CaptureResult {
                ok: false,
                file_path: None,
                error: Some(format!("Dossier captures inaccessible: {e}")),
            };
        }

        match self.platform.grab_frame_rgba() {
            Ok(frame) => {
                let ts = Local::now().format("%Y-%m-%d_%H-%M-%S");
                let out_path = dir.join(format!("NOVX-screenshot-{ts}.png"));
                match image::save_buffer(
                    &out_path,
                    &frame.rgba,
                    frame.width,
                    frame.height,
                    image::ColorType::Rgba8,
                ) {
                    Ok(()) => {
                        let p = out_path.display().to_string();
                        let _ = self.app.emit("novx:screenshot-saved", &p);
                        CaptureResult {
                            ok: true,
                            file_path: Some(p),
                            error: None,
                        }
                    }
                    Err(e) => CaptureResult {
                        ok: false,
                        file_path: None,
                        error: Some(format!("Erreur encodage PNG: {e}")),
                    },
                }
            }
            Err(e) => CaptureResult {
                ok: false,
                file_path: None,
                error: Some(e.to_string()),
            },
        }
    }

    /// Start zero-reencode MP4 + AAC-LC recording natively inside `uxplay-core`.
    pub fn start_recording(&self) -> RecordingResult {
        let (dir, connected, existing_path) = {
            let st = self.lock_state();
            (
                st.config.effective_captures_dir(),
                st.status == ReceiverStatus::Connected,
                if st.recording {
                    Some(st.recording_path.clone())
                } else {
                    None
                },
            )
        };
        if let Some(path) = existing_path {
            return RecordingResult {
                ok: true,
                recording: true,
                file_path: path,
                error: None,
            };
        }
        if !connected {
            return RecordingResult {
                ok: false,
                recording: false,
                file_path: None,
                error: Some("Aucun appareil connecté".into()),
            };
        }
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return RecordingResult {
                ok: false,
                recording: false,
                file_path: None,
                error: Some(format!("Dossier enregistrements inaccessible: {e}")),
            };
        }
        let ts = Local::now().format("%Y-%m-%d_%H-%M-%S");
        let out_path = dir.join(format!("NOVX-recording-{ts}.mp4"));
        let path_str = out_path.display().to_string();

        match self.platform.start_recording(&path_str) {
            Ok(()) => {
                {
                    let mut st = self.lock_state();
                    st.recording = true;
                    st.recording_path = Some(path_str.clone());
                    st.recording_started_at_ms = Some(chrono::Utc::now().timestamp_millis());
                }
                self.emit_status();
                RecordingResult {
                    ok: true,
                    recording: true,
                    file_path: Some(path_str),
                    error: None,
                }
            }
            Err(e) => RecordingResult {
                ok: false,
                recording: false,
                file_path: None,
                error: Some(e.to_string()),
            },
        }
    }

    /// Stop native MP4 recording and finalize container.
    pub fn stop_recording(&self) -> RecordingResult {
        let path = {
            let st = self.lock_state();
            if !st.recording {
                return RecordingResult {
                    ok: true,
                    recording: false,
                    file_path: None,
                    error: None,
                };
            }
            st.recording_path.clone()
        };

        let res = self.platform.stop_recording();
        {
            let mut st = self.lock_state();
            st.recording = false;
            st.recording_path = None;
            st.recording_started_at_ms = None;
        }
        self.emit_status();

        match res {
            Ok(()) => RecordingResult {
                ok: true,
                recording: false,
                file_path: path,
                error: None,
            },
            Err(e) => RecordingResult {
                ok: false,
                recording: false,
                file_path: path,
                error: Some(e.to_string()),
            },
        }
    }

    fn handle_lifecycle_event(&self, ev: EngineLifecycleEvent) {
        let mut should_hide_dashboard = false;
        {
            let mut st = self.lock_state();
            match ev {
                EngineLifecycleEvent::Ready => {
                    if st.status != ReceiverStatus::Connected {
                        st.status = ReceiverStatus::Waiting;
                    }
                }
                EngineLifecycleEvent::Connected => {
                    st.status = ReceiverStatus::Connected;
                    if st.connected_at_ms.is_none() {
                        st.connected_at_ms = Some(chrono::Utc::now().timestamp_millis());
                    }
                    if st.config.connect_behavior == ConnectBehavior::Hide {
                        should_hide_dashboard = true;
                    }
                }
                EngineLifecycleEvent::Disconnected => {
                    st.status = ReceiverStatus::Waiting;
                    st.device = None;
                    st.connected_at_ms = None;
                    st.recording = false;
                    st.recording_path = None;
                    st.recording_started_at_ms = None;
                    st.mirror_fullscreen = false;
                    st.stats.resolution = None;
                    st.stats.fps = None;
                    st.stats.bytes_per_sec = None;
                    st.stats.latency_ms = None;
                    st.stats.packet_loss = None;
                    st.stats.codec = None;
                }
                EngineLifecycleEvent::Stopped => {
                    st.status = ReceiverStatus::Stopped;
                    st.device = None;
                    st.connected_at_ms = None;
                    st.recording = false;
                    st.recording_path = None;
                    st.recording_started_at_ms = None;
                    st.mirror_fullscreen = false;
                }
                EngineLifecycleEvent::Error(msg) => {
                    st.status = ReceiverStatus::Error;
                    st.last_error = Some(msg);
                }
                EngineLifecycleEvent::FullscreenChanged(fs) => {
                    st.mirror_fullscreen = fs;
                }
            }
        }
        self.emit_status();
        self.emit_stats(true);

        if should_hide_dashboard {
            crate::tray::hide_dashboard_eco(&self.app, self.config().eco_tray_mode);
        }
    }

    fn handle_engine_log(&self, level: i32, raw: &str) {
        let line = raw.trim();
        if line.is_empty() {
            return;
        }
        let mut status_changed = false;
        let mut stats_dirty = false;
        let mut error_to_emit: Option<String> = None;

        {
            let mut st = self.lock_state();

            // 1. Live telemetry. The core emits one short `novx-stats` line per
            //    client report. Older builds sent a plist XML blob; keep that parser.
            if let Some(live) = parse_novx_stats_line(line) {
                if let Some(fps) = live.fps {
                    let rounded = fps.round() as u32;
                    if st.stats.fps != Some(rounded) {
                        st.stats.fps = Some(rounded);
                        stats_dirty = true;
                    }
                }
                if let Some(tx) = live.bytes_per_sec {
                    let bps = tx.round() as u64;
                    if st.stats.bytes_per_sec != Some(bps) {
                        st.stats.bytes_per_sec = Some(bps);
                        stats_dirty = true;
                    }
                }
                if let Some(rtt) = live.latency_ms {
                    let ms = rtt.round() as u32;
                    if st.stats.latency_ms != Some(ms) {
                        st.stats.latency_ms = Some(ms);
                        stats_dirty = true;
                    }
                }
                if let Some(loss) = live.packet_loss {
                    if st.stats.packet_loss != Some(loss) {
                        st.stats.packet_loss = Some(loss);
                        stats_dirty = true;
                    }
                }
            } else if let Some(map) = st.plist.feed(line) {
                if let Some(&fps) = map.get("encoderCurrentFPS") {
                    if fps > 0.0 {
                        st.stats.fps = Some(fps.round() as u32);
                        stats_dirty = true;
                    }
                }
                if let Some(&tx) = map.get("txUsageAvg") {
                    if tx > 0.0 {
                        st.stats.bytes_per_sec = Some(tx.round() as u64);
                        stats_dirty = true;
                    }
                }
                if let Some(&rtt) = map.get("rttAvg") {
                    if rtt >= 0.0 {
                        st.stats.latency_ms = Some(rtt.round() as u32);
                        stats_dirty = true;
                    }
                }
                if let Some(&loss) = map.get("lossAvg") {
                    if loss >= 0.0 {
                        st.stats.packet_loss = Some(loss);
                        stats_dirty = true;
                    }
                }
            } else if !st.plist.inside {
                // Record human-readable log entry (masking any PIN digits).
                let sanitized = mask_pin_in_log(line);
                let lvl = match level {
                    0..=3 => "error",
                    4 => "warn",
                    5..=6 => "info",
                    _ => "debug",
                };
                if st.logs.len() >= MAX_LOGS {
                    st.logs.pop_front();
                }
                let entry = LogEntry {
                    time: Local::now().format("%H:%M:%S").to_string(),
                    level: lvl,
                    text: sanitized,
                };
                st.logs.push_back(entry.clone());
                let _ = self.app.emit("novx:log", &entry);

                let lower = line.to_ascii_lowercase();

                // Connection request -> extract device name.
                if let Some(name) = parse_client_name(line) {
                    st.device = Some(name);
                    if st.status != ReceiverStatus::Connected {
                        st.status = ReceiverStatus::Connected;
                        st.connected_at_ms = Some(chrono::Utc::now().timestamp_millis());
                    }
                    status_changed = true;
                }

                // Ready marker.
                if (lower.contains("initialized server socket")
                    || lower.contains("begin listening")
                    || lower.contains("registered"))
                    && st.status == ReceiverStatus::Starting
                {
                    st.status = ReceiverStatus::Waiting;
                    status_changed = true;
                }

                // Video resolution: "begin video stream wxh = WxH" or "video_renderer_size: WxH".
                if let Some((w, h)) = parse_resolution_from_log(line) {
                    let next_res = Some(Resolution { width: w, height: h });
                    if st.stats.resolution != next_res {
                        st.stats.resolution = next_res;
                        stats_dirty = true;
                    }
                }

                // Codec detection.
                if lower.contains("video format is h265") || lower.contains("video/x-h265") {
                    if st.stats.codec.as_deref() != Some("H.265") {
                        st.stats.codec = Some("H.265".into());
                        stats_dirty = true;
                    }
                } else if (lower.contains("video format is h264")
                    || lower.contains("video/x-h264"))
                    && st.stats.codec.as_deref() != Some("H.264")
                {
                    st.stats.codec = Some("H.264".into());
                    stats_dirty = true;
                }

                // -FPSdata rate & framerate lines.
                if let Some(fps) = parse_fps_line(&lower) {
                    if st.stats.fps != Some(fps) {
                        st.stats.fps = Some(fps);
                        stats_dirty = true;
                    }
                }
                if let Some(bps) = parse_mbps_line(&lower) {
                    st.stats.bytes_per_sec = Some(bps);
                    stats_dirty = true;
                }

                // Fatal startup lines.
                if is_fatal_start_line(line) {
                    st.status = ReceiverStatus::Error;
                    st.last_error = Some(line.to_string());
                    status_changed = true;
                    error_to_emit = Some(line.to_string());
                }
            }
        }

        if status_changed {
            self.emit_status();
        }
        if stats_dirty {
            self.emit_stats(false);
        }
        if let Some(err) = error_to_emit {
            let _ = self.app.emit("novx:error", &err);
        }
    }

    fn emit_status(&self) {
        let snap = self.status_snapshot();
        // Posted to the UI thread without waiting. A synchronous tray update
        // from the GStreamer / mirror thread deadlocks if the UI thread is in join.
        crate::tray::sync_tray_state(&self.app, &snap);
        let _ = self.app.emit("novx:status", &snap);
    }

    fn emit_stats(&self, force: bool) {
        let payload = {
            let mut st = self.lock_state();
            if !force && st.last_stats_emit.elapsed() < STATS_EMIT_INTERVAL {
                return;
            }
            st.last_stats_emit = Instant::now();
            st.stats.clone()
        };
        let _ = self.app.emit("novx:stats", &payload);
    }
}

#[derive(Debug, Clone)]
pub enum EngineLifecycleEvent {
    Ready,
    Connected,
    Disconnected,
    /// Emitted by the Windows host thread after teardown; reserved on macOS.
    #[allow(dead_code)]
    Stopped,
    /// Emitted by the Windows host on HWND/engine failures; reserved on macOS.
    #[allow(dead_code)]
    Error(String),
    /// Emitted by the Windows host on WM_SIZE fullscreen toggles; reserved on macOS.
    #[allow(dead_code)]
    FullscreenChanged(bool),
}

pub fn is_fatal_start_line(line: &str) -> bool {
    line.contains("error starting server")
        || line.contains("failed to start raop")
        || line.contains("stopping: engine started with an option")
        || line.contains("GStreamer initialization failed")
        || line.contains("Required gstreamer plugin")
}

pub fn parse_wxh(s: &str) -> Option<(u32, u32)> {
    let s = s.trim_start();
    let (w_str, rest) = s.split_once('x')?;
    let w: u32 = w_str.trim().parse().ok()?;
    let h_str: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let h: u32 = h_str.parse().ok()?;
    if (240..=7680).contains(&w) && (240..=7680).contains(&h) {
        Some((w, h))
    } else {
        None
    }
}

fn parse_resolution_from_log(line: &str) -> Option<(u32, u32)> {
    if let Some(rest) = line.split("video stream wxh = ").nth(1) {
        return parse_wxh(rest);
    }
    if let Some(rest) = line.split("video_renderer_size:").nth(1) {
        return parse_wxh(rest);
    }
    None
}

fn parse_client_name(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    let idx = lower.find("connection request from ")?;
    let tail = &line[idx + "connection request from ".len()..];
    let clean = tail
        .split('(')
        .next()
        .unwrap_or(tail)
        .split(" with ")
        .next()
        .unwrap_or(tail)
        .trim();
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

struct NovxLiveStats {
    fps: Option<f64>,
    bytes_per_sec: Option<f64>,
    latency_ms: Option<f64>,
    packet_loss: Option<f64>,
}

fn parse_novx_stats_line(line: &str) -> Option<NovxLiveStats> {
    let rest = line.split("novx-stats ").nth(1)?;
    let mut fps = None;
    let mut bytes_per_sec = None;
    let mut latency_ms = None;
    let mut packet_loss = None;
    for part in rest.split_whitespace() {
        let Some((key, raw)) = part.split_once('=') else {
            continue;
        };
        let Ok(value) = raw.parse::<f64>() else {
            continue;
        };
        if !value.is_finite() || value < 0.0 {
            continue;
        }
        match key {
            "fps" => fps = Some(value),
            "tx" => bytes_per_sec = Some(value),
            "rtt" => latency_ms = Some(value),
            "loss" => packet_loss = Some(value),
            _ => {}
        }
    }
    if fps.is_none() && bytes_per_sec.is_none() && latency_ms.is_none() && packet_loss.is_none() {
        None
    } else {
        Some(NovxLiveStats {
            fps,
            bytes_per_sec,
            latency_ms,
            packet_loss,
        })
    }
}

fn parse_fps_line(lower: &str) -> Option<u32> {
    let tail = lower.split("frame rate is ").nth(1)?;
    let num_str: String = tail
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let val: f64 = num_str.parse().ok()?;
    let fps = val.round() as u32;
    if (15..=240).contains(&fps) {
        Some(fps)
    } else {
        None
    }
}

fn parse_mbps_line(lower: &str) -> Option<u64> {
    let tail = lower.split("stream rate is ").nth(1)?;
    let num_str: String = tail
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let mbps: f64 = num_str.parse().ok()?;
    if mbps > 0.0 && mbps < 10_000.0 {
        Some(((mbps * 1_000_000.0) / 8.0).round() as u64)
    } else {
        None
    }
}

fn mask_pin_in_log(line: &str) -> String {
    if let Some(idx) = line.find("-pin ") {
        let prefix = &line[..idx + 5];
        let rest = &line[idx + 5..];
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        format!("{prefix}****{}", &rest[end..])
    } else {
        line.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uxplay_telemetry_lines() {
        assert_eq!(
            parse_resolution_from_log("begin video stream wxh = 1170x2532; fps=60"),
            Some((1170, 2532))
        );
        assert_eq!(
            parse_client_name("connection request from iPhone de Coridor (iPhone16,2) with deviceID = AA:BB"),
            Some("iPhone de Coridor".into())
        );
        assert_eq!(parse_fps_line("video frame rate is 59.8 fps; aspect ratio = 1.778"), Some(60));
        assert_eq!(parse_mbps_line("video stream rate is 16.0 Mbps"), Some(2_000_000));
        let live = parse_novx_stats_line(
            "novx-stats fps=59.800 tx=2500000 rtt=12.40 loss=0.000000",
        )
        .expect("stats line");
        assert_eq!(live.fps.map(|v| v.round() as u32), Some(60));
        assert_eq!(live.bytes_per_sec.map(|v| v.round() as u64), Some(2_500_000));
        assert_eq!(live.latency_ms.map(|v| v.round() as u32), Some(12));
        assert_eq!(live.packet_loss, Some(0.0));
        let partial = parse_novx_stats_line("novx-stats fps=-1.000 tx=1000 rtt=-1.00 loss=-1.000000")
            .expect("partial stats");
        assert!(partial.fps.is_none());
        assert_eq!(partial.bytes_per_sec, Some(1000.0));
        assert!(parse_novx_stats_line("begin video stream wxh = 1170x2532").is_none());
        assert_eq!(mask_pin_in_log("args: -n Novx -pin 4821 -h265"), "args: -n Novx -pin **** -h265");
    }
}
