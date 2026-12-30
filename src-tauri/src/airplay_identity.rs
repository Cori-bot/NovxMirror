//! Persistent locally-administered AirPlay MAC address & pairing key.
//! Ensures iOS does not show a stale cached AirPlay name from an earlier install.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::{data_dir, APP_NAME};

/// Append `-m <mac>` and `-key "<pem>"` to a UxPlay argv tail.
pub fn append_engine_identity_args(args: &mut Vec<String>) {
    args.extend(["-m".into(), ensure_mac()]);
    let key = key_path();
    args.extend(["-key".into(), format!("\"{}\"", key.display())]);
}

fn mac_path() -> PathBuf {
    data_dir().join("airplay-mac")
}

fn key_path() -> PathBuf {
    data_dir().join("uxplay.pem")
}

fn ensure_mac() -> String {
    let path = mac_path();
    if let Ok(text) = fs::read_to_string(&path) {
        let trimmed = text.trim();
        if is_valid_mac(trimmed) {
            return trimmed.to_string();
        }
    }
    let mac = random_local_mac();
    let _ = fs::create_dir_all(data_dir());
    let _ = fs::write(&path, format!("{mac}\n"));
    mac
}

fn is_valid_mac(s: &str) -> bool {
    let parts: Vec<&str> = s.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

fn random_local_mac() -> String {
    let mut hasher = DefaultHasher::new();
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        .hash(&mut hasher);
    APP_NAME.hash(&mut hasher);
    std::process::id().hash(&mut hasher);
    data_dir().hash(&mut hasher);
    let v = hasher.finish();
    let bytes = [
        ((v & 0xFF) as u8 | 0x02) & 0xFE,
        ((v >> 8) & 0xFF) as u8,
        ((v >> 16) & 0xFF) as u8,
        ((v >> 24) & 0xFF) as u8,
        ((v >> 32) & 0xFF) as u8,
        ((v >> 40) & 0xFF) as u8,
    ];
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]
    )
}
