//! Native OS launch-at-login toggle:
//! - Windows: per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//! - macOS: per-user LaunchAgent plist `~/Library/LaunchAgents/com.novx.mirror.app.plist`

#[cfg(windows)]
mod imp {
    use crate::config::APP_ID;
    use anyhow::{anyhow, Result};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    fn to_wide_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open_run(write: bool) -> Result<HKEY> {
        let mut hkey = HKEY::default();
        let access = if write { KEY_READ | KEY_WRITE } else { KEY_READ };
        let path = to_wide_z(RUN_KEY);
        let r = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path.as_ptr()),
                None,
                access,
                &mut hkey,
            )
        };
        if r != ERROR_SUCCESS {
            return Err(anyhow!("RegOpenKeyExW failed: {r:?}"));
        }
        Ok(hkey)
    }

    pub fn is_enabled() -> bool {
        let Ok(hkey) = open_run(false) else {
            return false;
        };
        let name = to_wide_z(APP_ID);
        let mut typ = 0u32;
        let mut size = 0u32;
        let r = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut typ as *mut u32 as *mut _),
                None,
                Some(&mut size),
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        r == ERROR_SUCCESS && size > 0
    }

    pub fn set(enabled: bool) -> Result<()> {
        let hkey = open_run(true)?;
        let name = to_wide_z(APP_ID);
        let r = if enabled {
            let exe = std::env::current_exe()?;
            let cmd = format!("\"{}\"", exe.display());
            let value = to_wide_z(&cmd);
            unsafe {
                RegSetValueExW(
                    hkey,
                    PCWSTR(name.as_ptr()),
                    None,
                    REG_SZ,
                    Some(std::slice::from_raw_parts(
                        value.as_ptr() as *const u8,
                        value.len() * std::mem::size_of::<u16>(),
                    )),
                )
            }
        } else {
            let r = unsafe { RegDeleteValueW(hkey, PCWSTR(name.as_ptr())) };
            if r == WIN32_ERROR(ERROR_FILE_NOT_FOUND.0) {
                ERROR_SUCCESS
            } else {
                r
            }
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if r == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(anyhow!("Registry update failed: {r:?}"))
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use anyhow::{anyhow, Result};
    use std::path::PathBuf;

    const LABEL: &str = "com.novx.mirror.v3";

    fn plist_path() -> Result<PathBuf> {
        let home = dirs::home_dir().ok_or_else(|| anyhow!("HOME directory unavailable"))?;
        Ok(home
            .join("Library")
            .join("LaunchAgents")
            .join(format!("{LABEL}.plist")))
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    pub fn is_enabled() -> bool {
        plist_path().map(|p| p.exists()).unwrap_or(false)
    }

    pub fn set(enabled: bool) -> Result<()> {
        let path = plist_path()?;
        if enabled {
            let exe = std::env::current_exe()?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let escaped = xml_escape(&exe.to_string_lossy());
            let plist = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
                 \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                 <plist version=\"1.0\">\n\
                 <dict>\n\
                   <key>Label</key>\n\
                   <string>{LABEL}</string>\n\
                   <key>ProgramArguments</key>\n\
                   <array>\n\
                     <string>{escaped}</string>\n\
                   </array>\n\
                   <key>RunAtLoad</key>\n\
                   <true/>\n\
                 </dict>\n\
                 </plist>\n"
            );
            std::fs::write(&path, plist)?;
        } else if path.exists() {
            std::fs::remove_file(&path)?;
        }
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use anyhow::Result;
    pub fn is_enabled() -> bool {
        false
    }
    pub fn set(_enabled: bool) -> Result<()> {
        Ok(())
    }
}

pub fn sync(desired: bool) {
    let res = if desired {
        imp::set(true)
    } else if imp::is_enabled() {
        imp::set(false)
    } else {
        Ok(())
    };
    if let Err(e) = res {
        eprintln!("[autostart] {e:#}");
    }
}
