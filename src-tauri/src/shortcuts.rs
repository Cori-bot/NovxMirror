//! Desktop & Start Menu shortcut helper (Windows native COM IShellLinkW — zero PowerShell).

use crate::status::ShortcutResult;

#[cfg(windows)]
pub fn create_shortcuts() -> ShortcutResult {
    use std::path::Path;
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    fn to_wide_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn write_lnk(target: &Path, lnk_path: &Path, desc: &str) -> anyhow::Result<()> {
        if let Some(parent) = lnk_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let tgt_w = to_wide_z(&target.to_string_lossy());
            link.SetPath(PCWSTR(tgt_w.as_ptr()))?;
            if let Some(dir) = target.parent() {
                let dir_w = to_wide_z(&dir.to_string_lossy());
                link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()))?;
            }
            let desc_w = to_wide_z(desc);
            link.SetDescription(PCWSTR(desc_w.as_ptr()))?;
            link.SetIconLocation(PCWSTR(tgt_w.as_ptr()), 0)?;
            let persist: IPersistFile = link.cast()?;
            let out_w = to_wide_z(&lnk_path.to_string_lossy());
            persist.Save(PCWSTR(out_w.as_ptr()), true)?;
        }
        Ok(())
    }

    let Ok(exe) = std::env::current_exe() else {
        return ShortcutResult {
            ok: false,
            desktop: false,
            start_menu: false,
            error: Some("Cannot determine current executable path".into()),
        };
    };

    let co_hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let must_uninit = co_hr.is_ok();

    let desktop_ok = dirs::desktop_dir()
        .map(|d| write_lnk(&exe, &d.join("NOVX Mirror.lnk"), "NOVX Mirror AirPlay Receiver").is_ok())
        .unwrap_or(false);

    let start_ok = dirs::data_dir()
        .map(|d| {
            let sm = d
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("NOVX Mirror.lnk");
            write_lnk(&exe, &sm, "NOVX Mirror AirPlay Receiver").is_ok()
        })
        .unwrap_or(false);

    if must_uninit {
        unsafe {
            CoUninitialize();
        }
    }

    let ok = desktop_ok || start_ok;
    ShortcutResult {
        ok,
        desktop: desktop_ok,
        start_menu: start_ok,
        error: if ok {
            None
        } else {
            Some("Unable to create shortcuts".into())
        },
    }
}

#[cfg(not(windows))]
pub fn create_shortcuts() -> ShortcutResult {
    ShortcutResult {
        ok: true,
        desktop: false,
        start_menu: false,
        error: None,
    }
}
