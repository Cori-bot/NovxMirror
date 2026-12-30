//! Fallback engine stub for unsupported platforms.

use std::path::Path;
use std::sync::Arc;

use airplay_lib::CapturedFrame;
use anyhow::{bail, Result};
use tauri::AppHandle;

use super::EngineLifecycleEvent;
use crate::config::AppConfig;

type LogCbFn = Arc<dyn Fn(i32, String) + Send + Sync>;
type EventCbFn = Arc<dyn Fn(EngineLifecycleEvent) + Send + Sync>;

pub struct Engine;

impl Engine {
    pub fn new(_app: AppHandle) -> Self {
        Self
    }

    pub fn start(
        &self,
        _cfg: &AppConfig,
        _lib_path: &Path,
        _on_line: LogCbFn,
        _on_event: EventCbFn,
    ) -> Result<()> {
        bail!("Platform not supported yet")
    }

    pub fn finish_stop(&self) {}
    pub fn stop(&self) {}
    pub fn stop_blocking(&self) {}
    pub fn set_audio_offset_ms(&self, _offset_ms: i32) -> Result<()> {
        Ok(())
    }
    pub fn start_recording(&self, _path: &str) -> Result<()> {
        bail!("Platform not supported")
    }
    pub fn stop_recording(&self) -> Result<()> {
        Ok(())
    }
    pub fn grab_frame_rgba(&self) -> Result<CapturedFrame> {
        bail!("Platform not supported")
    }
    pub fn toggle_fullscreen(&self) {}
    pub fn reset_window_fit(&self) {}
    pub fn set_topmost(&self, _on: bool) {}
}
