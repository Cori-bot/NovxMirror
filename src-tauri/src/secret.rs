//! At-rest protection for the AirPlay PIN.
//! Windows: DPAPI (current user). Other OS: XOR obfuscation so the PIN is not
//! stored as cleartext in config.json.

use anyhow::{Context, Result};
#[cfg(windows)]
use anyhow::anyhow;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;

#[cfg(windows)]
use windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB;

#[cfg(windows)]
fn crypt_blob_from_bytes(bytes: &mut [u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len()).unwrap_or(0),
        pbData: bytes.as_mut_ptr(),
    }
}

#[cfg(windows)]
unsafe fn take_blob_base64(out_blob: CRYPT_INTEGER_BLOB) -> Result<String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};

    let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
    let encoded = B64.encode(slice);
    let _ = LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
    Ok(encoded)
}

#[cfg(windows)]
pub fn protect(plaintext: &str) -> Result<String> {
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    let mut bytes = plaintext.as_bytes().to_vec();
    let in_blob = crypt_blob_from_bytes(&mut bytes);
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    unsafe {
        CryptProtectData(
            &in_blob,
            windows::core::PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    }
    .map_err(|e| anyhow!("CryptProtectData: {e}"))?;

    unsafe { take_blob_base64(out_blob) }
}

#[cfg(windows)]
unsafe fn take_blob_utf8(out_blob: CRYPT_INTEGER_BLOB) -> Result<String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};

    let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
    let text = String::from_utf8(slice.to_vec()).context("pin utf8")?;
    let _ = LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
    Ok(text)
}

#[cfg(windows)]
pub fn unprotect(encoded: &str) -> Result<String> {
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    let mut bytes = B64.decode(encoded.as_bytes()).context("pinEncrypted base64")?;
    let in_blob = crypt_blob_from_bytes(&mut bytes);
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    }
    .map_err(|e| anyhow!("CryptUnprotectData: {e}"))?;

    unsafe { take_blob_utf8(out_blob) }
}

#[cfg(not(windows))]
fn xor_with_machine_key(bytes: &[u8]) -> Vec<u8> {
    let key = machine_key();
    bytes
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ key[i % key.len()])
        .collect()
}

#[cfg(not(windows))]
pub fn protect(plaintext: &str) -> Result<String> {
    Ok(B64.encode(xor_with_machine_key(plaintext.as_bytes())))
}

#[cfg(not(windows))]
pub fn unprotect(encoded: &str) -> Result<String> {
    let bytes = B64.decode(encoded.as_bytes()).context("pinEncrypted base64")?;
    String::from_utf8(xor_with_machine_key(&bytes)).context("pin utf8")
}

#[cfg(not(windows))]
fn machine_key() -> [u8; 32] {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    "novx-pin-v1".hash(&mut h);
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "novx".into())
        .hash(&mut h);
    let n = h.finish();
    let mut out = [0u8; 32];
    out[..8].copy_from_slice(&n.to_le_bytes());
    out[8..16].copy_from_slice(&n.wrapping_mul(0x9E37_79B9_7F4A_7C15).to_le_bytes());
    out[16..24].copy_from_slice(&(!n).to_le_bytes());
    out[24..32].copy_from_slice(&(n ^ 0xA5A5_A5A5_A5A5_A5A5).to_le_bytes());
    out
}
