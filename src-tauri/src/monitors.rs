//! Multi-monitor enumeration (Windows & macOS).

use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub index: u32,
    pub name: String,
    pub primary: bool,
    pub width: i32,
    pub height: i32,
    pub rect: Rect,
}

impl MonitorInfo {
    pub fn width(&self) -> i32 {
        self.rect.right - self.rect.left
    }

    pub fn height(&self) -> i32 {
        self.rect.bottom - self.rect.top
    }
}

/// Snapshot displays using Tauri's cross-platform monitor API (works on Windows & macOS).
pub fn list_for_app(app: &tauri::AppHandle) -> Vec<MonitorInfo> {
    let primary_name = app
        .primary_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());

    let Ok(monitors) = app.available_monitors() else {
        return list_native();
    };

    if monitors.is_empty() {
        return list_native();
    }

    monitors
        .into_iter()
        .enumerate()
        .map(|(idx, m)| {
            let pos = m.position();
            let size = m.size();
            let name = m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("Display {}", idx + 1));
            let primary = primary_name
                .as_ref()
                .map(|p| p == &name)
                .unwrap_or(idx == 0);
            let width = size.width as i32;
            let height = size.height as i32;
            MonitorInfo {
                index: idx as u32,
                name,
                primary,
                width,
                height,
                rect: Rect {
                    left: pos.x,
                    top: pos.y,
                    right: pos.x + width,
                    bottom: pos.y + height,
                },
            }
        })
        .collect()
}

#[cfg(windows)]
pub fn list_native() -> Vec<MonitorInfo> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
    };

    struct EnumCtx {
        v: Vec<MonitorInfo>,
        idx: u32,
    }

    unsafe extern "system" fn enum_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut EnumCtx);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info.monitorInfo as *mut _ as *mut _).as_bool() {
            let r = info.monitorInfo.rcMonitor;
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            let primary = (info.monitorInfo.dwFlags & 1) != 0;
            ctx.v.push(MonitorInfo {
                index: ctx.idx,
                name: format!("Display {} ({}x{})", ctx.idx + 1, w, h),
                primary,
                width: w,
                height: h,
                rect: Rect {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                },
            });
            ctx.idx += 1;
        }
        BOOL(1)
    }

    let mut ctx = EnumCtx {
        v: Vec::new(),
        idx: 0,
    };
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_cb),
            LPARAM(&mut ctx as *mut _ as isize),
        );
    }
    ctx.v
}

#[cfg(not(windows))]
pub fn list_native() -> Vec<MonitorInfo> {
    Vec::new()
}

#[cfg(windows)]
pub fn resolve_native(preferred: Option<u32>) -> Option<MonitorInfo> {
    let mons = list_native();
    if mons.is_empty() {
        return None;
    }
    if let Some(i) = preferred {
        if let Some(m) = mons.iter().find(|m| m.index == i) {
            return Some(m.clone());
        }
    }
    mons.iter()
        .find(|m| m.primary)
        .cloned()
        .or_else(|| mons.into_iter().next())
}
