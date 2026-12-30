//! Receiver status, live stream telemetry, recording state, and engine log records.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReceiverStatus {
    Stopped,
    Starting,
    Waiting,
    Connected,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusSnapshot {
    pub status: ReceiverStatus,
    pub device: Option<String>,
    pub connected_at_ms: Option<i64>,
    pub receiver_name: String,
    pub message: Option<String>,
    pub recording: bool,
    pub recording_started_at_ms: Option<i64>,
    pub mirror_fullscreen: bool,
    pub always_on_top: bool,
    pub engine_available: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamStats {
    pub resolution: Option<Resolution>,
    pub fps: Option<u32>,
    pub codec: Option<String>,
    pub audio_enabled: bool,
    pub av_sync_active: bool,
    pub audio_offset_ms: i32,
    pub bytes_per_sec: Option<u64>,
    pub latency_ms: Option<u32>,
    pub packet_loss: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub time: String,
    pub level: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingResult {
    pub ok: bool,
    pub recording: bool,
    pub file_path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureResult {
    pub ok: bool,
    pub file_path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutResult {
    pub ok: bool,
    pub desktop: bool,
    pub start_menu: bool,
    pub error: Option<String>,
}
