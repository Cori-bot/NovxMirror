//! Persistent configuration for NOVX Mirror v3 (`config.json`).
//! Serialized in camelCase so TypeScript and Rust share one canonical schema.
//! The AirPlay PIN is never written in cleartext: only `pinEncrypted` is stored.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::{Component, Path, PathBuf};

pub const APP_ID: &str = "NovxMirror";
pub const APP_NAME: &str = "NOVX Mirror";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoProfile {
    #[serde(rename = "1080p30")]
    P1080Fps30,
    #[serde(rename = "1080p60")]
    P1080Fps60,
    #[serde(rename = "4k30")]
    P4kFps30,
    #[serde(rename = "4k60")]
    P4kFps60,
    #[serde(rename = "1080p120")]
    P1080Fps120,
}

impl VideoProfile {
    pub fn dimensions_and_fps(self) -> (u32, u32, u32) {
        match self {
            Self::P1080Fps30 => (1920, 1080, 30),
            Self::P1080Fps60 => (1920, 1080, 60),
            Self::P4kFps30 => (3840, 2160, 30),
            Self::P4kFps60 => (3840, 2160, 60),
            Self::P1080Fps120 => (1920, 1080, 120),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AvSyncMode {
    /// Full NTP timestamp sync between video & audio (prevents lip-sync drift).
    Sync,
    /// Lowest possible frame latency with bounded leaky audio queue.
    LowLatency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectBehavior {
    Keep,
    Hide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    Light,
    Dark,
    Midnight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Locale {
    Fr,
    En,
    De,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppConfig {
    pub name: String,
    pub video_profile: VideoProfile,
    pub enable_h265: bool,
    /// Hardware video decoder: "auto" | "d3d11" | "d3d12" | "nvidia" | "videotoolbox" | "software"
    pub video_decoder: String,
    pub audio_enabled: bool,
    /// Audio sink: "auto" | "wasapi2sink" | "wasapisink" | "directsoundsink" | "osxaudiosink"
    pub audio_sink: String,
    pub av_sync_mode: AvSyncMode,
    /// Fine A/V lip-sync offset in milliseconds (-250 .. +250).
    pub audio_offset_ms: i32,
    pub pin_enabled: bool,
    /// In-memory PIN only. Never serialized to disk as cleartext.
    #[serde(default, skip_serializing)]
    pub pin: Option<String>,
    /// Optional IPv4 address of the LAN/Wi-Fi adapter to pin AirPlay & mDNS onto.
    pub bind_ip: Option<String>,
    /// Preferred monitor index (None = primary display).
    pub preferred_monitor: Option<u32>,
    pub fullscreen_on_connect: bool,
    pub borderless: bool,
    pub always_on_top: bool,
    pub connect_behavior: ConnectBehavior,
    /// Destroy the control WebView when hidden to tray for minimal idle RAM.
    pub eco_tray_mode: bool,
    pub minimize_to_tray: bool,
    pub auto_start_receiver: bool,
    pub launch_at_login: bool,
    pub screenshot_dir: Option<String>,
    pub theme: Theme,
    pub locale: Locale,
    pub first_launch: bool,
    pub debug_logging: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            name: APP_NAME.to_string(),
            video_profile: VideoProfile::P1080Fps60,
            enable_h265: true,
            video_decoder: if cfg!(windows) {
                "d3d11".to_string()
            } else if cfg!(target_os = "macos") {
                "videotoolbox".to_string()
            } else {
                "auto".to_string()
            },
            audio_enabled: true,
            audio_sink: "auto".to_string(),
            av_sync_mode: AvSyncMode::Sync,
            audio_offset_ms: 0,
            pin_enabled: false,
            pin: None,
            bind_ip: None,
            preferred_monitor: None,
            fullscreen_on_connect: false,
            borderless: false,
            always_on_top: false,
            connect_behavior: ConnectBehavior::Keep,
            eco_tray_mode: true,
            minimize_to_tray: true,
            auto_start_receiver: true,
            launch_at_login: false,
            screenshot_dir: None,
            theme: Theme::Dark,
            locale: Locale::Fr,
            first_launch: true,
            debug_logging: false,
        }
    }
}

pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_ID)
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn default_captures_dir() -> PathBuf {
    dirs::picture_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("NovX Mirror")
}

fn path_has_parent_component(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

/// Keeps at most four ASCII digits; returns `Some` only for a full 4-digit code.
pub(crate) fn normalize_four_digit_pin(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(4).collect();
    if digits.len() == 4 {
        Some(digits)
    } else {
        None
    }
}

/// Absolute capture folder without `..` components. Rejects relative / empty paths.
pub fn sanitize_captures_dir(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return None;
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() || path_has_parent_component(&path) {
        return None;
    }
    // Prefer the canonical path when the folder already exists.
    if let Ok(canon) = path.canonicalize() {
        if path_has_parent_component(&canon) {
            return None;
        }
        return Some(strip_verbatim_prefix(canon));
    }
    // Not created yet: keep the absolute cleaned path.
    Some(path)
}

pub(crate) fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

impl AppConfig {
    pub fn sanitized(mut self) -> Self {
        let trimmed = self.name.trim();
        if trimmed.is_empty() || trimmed.to_ascii_lowercase().contains("popyachsa") {
            self.name = APP_NAME.to_string();
        } else {
            self.name = trimmed.chars().take(32).collect();
        }
        self.audio_offset_ms = self.audio_offset_ms.clamp(-250, 250);
        self.pin = self.pin.as_deref().and_then(normalize_four_digit_pin);
        if self.pin_enabled && self.pin.is_none() {
            self.pin_enabled = false;
        }
        self.bind_ip = self
            .bind_ip
            .as_deref()
            .map(str::trim)
            .filter(|s| s.parse::<std::net::Ipv4Addr>().is_ok())
            .map(ToString::to_string);
        self.screenshot_dir = self
            .screenshot_dir
            .as_deref()
            .and_then(sanitize_captures_dir)
            .map(|p| p.to_string_lossy().into_owned());
        self
    }

    pub fn effective_captures_dir(&self) -> PathBuf {
        self.screenshot_dir
            .as_deref()
            .and_then(sanitize_captures_dir)
            .unwrap_or_else(default_captures_dir)
    }

    /// True if changing between `self` and `other` requires restarting `uxplay-core`.
    pub fn needs_engine_restart(&self, other: &Self) -> bool {
        self.name != other.name
            || self.video_profile != other.video_profile
            || self.enable_h265 != other.enable_h265
            || self.video_decoder != other.video_decoder
            || self.audio_enabled != other.audio_enabled
            || self.audio_sink != other.audio_sink
            || self.av_sync_mode != other.av_sync_mode
            || self.pin_enabled != other.pin_enabled
            || self.pin != other.pin
            || self.bind_ip != other.bind_ip
            || self.preferred_monitor != other.preferred_monitor
            || self.fullscreen_on_connect != other.fullscreen_on_connect
            || self.borderless != other.borderless
            || self.debug_logging != other.debug_logging
    }

    pub fn load() -> Self {
        let path = config_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match Self::from_disk_json(&text) {
                Ok(cfg) => cfg.sanitized(),
                Err(e) => {
                    eprintln!("[config] parse error in {}: {e}; using defaults", path.display());
                    Self::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => {
                eprintln!("[config] read error in {}: {e}; using defaults", path.display());
                Self::default()
            }
        }
    }

    fn from_disk_json(text: &str) -> Result<Self> {
        let mut value: Value = serde_json::from_str(text)?;
        let encrypted = value
            .as_object_mut()
            .and_then(|o| o.remove("pinEncrypted"))
            .and_then(|v| v.as_str().map(str::to_owned));
        // Drop any legacy cleartext pin that may still sit on disk.
        if let Some(obj) = value.as_object_mut() {
            obj.remove("pin");
        }
        let mut cfg: Self = serde_json::from_value(value)?;
        if let Some(blob) = encrypted {
            match crate::secret::unprotect(&blob) {
                Ok(pin) => {
                    cfg.pin = normalize_four_digit_pin(&pin);
                }
                Err(e) => {
                    eprintln!("[config] pin decrypt failed: {e}");
                    cfg.pin = None;
                    cfg.pin_enabled = false;
                }
            }
        }
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        let dir = data_dir();
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("creating config dir {}", dir.display()))?;
        let path = config_path();
        let tmp = dir.join("config.json.tmp");
        let body = self.to_disk_json()?;
        std::fs::write(&tmp, body)
            .with_context(|| format!("writing temp config {}", tmp.display()))?;
        std::fs::rename(&tmp, &path)
            .with_context(|| format!("renaming config into {}", path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    fn to_disk_json(&self) -> Result<String> {
        let mut map: Map<String, Value> = serde_json::to_value(self)?
            .as_object()
            .cloned()
            .unwrap_or_default();
        map.remove("pin");
        if let Some(pin) = self.pin.as_deref().and_then(normalize_four_digit_pin) {
            let protected = crate::secret::protect(&pin)?;
            map.insert("pinEncrypted".into(), json!(protected));
        } else {
            map.remove("pinEncrypted");
        }
        Ok(serde_json::to_string_pretty(&Value::Object(map))?)
    }
}

/// Config DTO enriched with computed display fields for the UI.
/// `pin` is always null here — the WebView must not hold the cleartext PIN.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    #[serde(flatten)]
    pub config: AppConfig,
    pub pin_set: bool,
    pub captures_dir_display: String,
    pub platform: &'static str,
}

impl SettingsPayload {
    pub fn from_config(config: &AppConfig) -> Self {
        // `sanitized` / `merge_incoming_pin` already normalize the in-memory PIN.
        let pin_set = config.pin.is_some();
        let mut redacted = config.clone();
        redacted.pin = None;
        Self {
            config: redacted,
            pin_set,
            captures_dir_display: config.effective_captures_dir().display().to_string(),
            platform: if cfg!(windows) {
                "windows"
            } else if cfg!(target_os = "macos") {
                "macos"
            } else {
                "linux"
            },
        }
    }
}

/// Keep the previous PIN when the UI sends `pin: null` while protection stays enabled.
pub fn merge_incoming_pin(prev: &AppConfig, mut incoming: AppConfig) -> AppConfig {
    if !incoming.pin_enabled {
        incoming.pin = None;
    } else if incoming.pin.is_none() {
        incoming.pin = prev.pin.clone();
    }
    incoming.sanitized()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_cleans_legacy_brand_and_bounds_offset() {
        let cfg = AppConfig {
            name: "Popyachsa TV".into(),
            audio_offset_ms: 900,
            pin_enabled: true,
            pin: Some("12".into()),
            bind_ip: Some("192.168.1.10 -nohold".into()),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(cfg.name, APP_NAME);
        assert_eq!(cfg.audio_offset_ms, 250);
        assert!(!cfg.pin_enabled);
        assert!(cfg.pin.is_none());
        assert!(cfg.bind_ip.is_none());
    }

    #[test]
    fn audio_offset_change_does_not_require_engine_restart() {
        let a = AppConfig::default();
        let b = AppConfig {
            audio_offset_ms: -45,
            always_on_top: true,
            theme: Theme::Midnight,
            ..a.clone()
        };
        assert!(!a.needs_engine_restart(&b));
    }

    #[test]
    fn rejects_relative_and_parent_capture_dirs() {
        assert!(sanitize_captures_dir("relative/path").is_none());
        assert!(sanitize_captures_dir("").is_none());
        #[cfg(windows)]
        {
            assert!(sanitize_captures_dir(r"C:\Users\..\Secret").is_none());
            assert!(sanitize_captures_dir(r"C:\Users\Coridor\Pictures\NovX Mirror").is_some());
        }
        #[cfg(unix)]
        {
            assert!(sanitize_captures_dir("/tmp/../etc").is_none());
            assert!(sanitize_captures_dir("/tmp/novx-caps").is_some());
        }
    }

    #[test]
    fn disk_json_omits_cleartext_pin() {
        let cfg = AppConfig {
            pin_enabled: true,
            pin: Some("4821".into()),
            ..Default::default()
        };
        let json = cfg.to_disk_json().expect("serialize");
        assert!(!json.contains("4821"));
        assert!(json.contains("pinEncrypted"));
        let loaded = AppConfig::from_disk_json(&json).expect("parse");
        assert_eq!(loaded.pin.as_deref(), Some("4821"));
    }

    #[test]
    fn settings_payload_never_exposes_pin() {
        let cfg = AppConfig {
            pin_enabled: true,
            pin: Some("4821".into()),
            ..Default::default()
        };
        let payload = SettingsPayload::from_config(&cfg);
        assert!(payload.pin_set);
        assert!(payload.config.pin.is_none());
    }

    #[test]
    fn merge_keeps_existing_pin_when_ui_sends_null() {
        let prev = AppConfig {
            pin_enabled: true,
            pin: Some("4821".into()),
            ..Default::default()
        };
        let incoming = AppConfig {
            pin_enabled: true,
            pin: None,
            name: "TV Salon".into(),
            ..Default::default()
        };
        let merged = merge_incoming_pin(&prev, incoming);
        assert_eq!(merged.pin.as_deref(), Some("4821"));
        assert_eq!(merged.name, "TV Salon");
    }
}
