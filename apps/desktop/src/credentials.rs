//! OS-backed credential storage (Windows DPAPI) with opaque reference IDs.

use std::path::{Path, PathBuf};

use tauri::AppHandle;
use tauri::Manager;

pub const PROVIDER_KEY_ID: &str = "provider-api-key";
const REF_PREFIX: &str = "os-dpapi:";

pub fn provider_key_reference() -> String {
    credential_reference(PROVIDER_KEY_ID)
}

pub fn credential_reference(id: &str) -> String {
    format!("{REF_PREFIX}{id}")
}

fn parse_reference(reference: &str) -> Result<&str, String> {
    let trimmed = reference.trim();
    let Some(id) = trimmed.strip_prefix(REF_PREFIX) else {
        return Err(format!(
            "unsupported credential reference '{trimmed}'; expected '{REF_PREFIX}<id>'"
        ));
    };
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
    {
        return Err(format!("invalid credential reference '{trimmed}'"));
    }
    Ok(id)
}

fn credentials_dir(base: &Path) -> PathBuf {
    base.join("credentials")
}

fn blob_path(base: &Path, id: &str) -> PathBuf {
    credentials_dir(base).join(format!("{id}.bin"))
}

pub fn store_secret_in(base: &Path, id: &str, secret: &str) -> Result<String, String> {
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
    {
        return Err("invalid credential id".to_string());
    }
    let dir = credentials_dir(base);
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("failed to create credentials directory: {err}"))?;
    let protected = protect_secret(secret.as_bytes())?;
    let target = blob_path(base, id);
    let temp = target.with_extension("bin.tmp");
    std::fs::write(&temp, &protected)
        .map_err(|err| format!("failed to write credential blob: {err}"))?;
    std::fs::rename(&temp, &target)
        .map_err(|err| format!("failed to persist credential blob: {err}"))?;
    Ok(credential_reference(id))
}

pub fn load_secret_in(base: &Path, reference: &str) -> Result<Option<String>, String> {
    let id = parse_reference(reference)?;
    let path = blob_path(base, id);
    let protected = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("failed to read credential blob: {err}")),
    };
    let plain = unprotect_secret(&protected)?;
    let secret = String::from_utf8(plain)
        .map_err(|_| "credential blob is not valid UTF-8".to_string())?;
    Ok(Some(secret))
}

pub fn delete_secret_in(base: &Path, id: &str) -> Result<(), String> {
    let path = blob_path(base, id);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("failed to remove credential blob: {err}")),
    }
}

pub fn config_base_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok()
}

pub fn store_provider_secret(app: &AppHandle, secret: &str) -> Result<String, String> {
    let base = config_base_dir(app)
        .ok_or_else(|| "app config directory is unavailable".to_string())?;
    store_secret_in(&base, PROVIDER_KEY_ID, secret)
}

pub fn load_provider_secret(app: &AppHandle, reference: &str) -> Result<Option<String>, String> {
    let Some(base) = config_base_dir(app) else {
        return Ok(None);
    };
    load_secret_in(&base, reference)
}

pub fn delete_provider_secret(app: &AppHandle) -> Result<(), String> {
    let Some(base) = config_base_dir(app) else {
        return Ok(());
    };
    delete_secret_in(&base, PROVIDER_KEY_ID)
}

#[cfg(windows)]
fn protect_secret(plain: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &input,
            windows::core::PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .map_err(|err| format!("Windows DPAPI protect failed: {err}"))?;
    let bytes = unsafe {
        std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
    };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as *mut core::ffi::c_void)));
    }
    Ok(bytes)
}

#[cfg(windows)]
fn unprotect_secret(protected: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: protected.len() as u32,
        pbData: protected.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .map_err(|err| format!("Windows DPAPI unprotect failed: {err}"))?;
    let bytes = unsafe {
        std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
    };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as *mut core::ffi::c_void)));
    }
    Ok(bytes)
}

#[cfg(not(windows))]
fn protect_secret(_plain: &[u8]) -> Result<Vec<u8>, String> {
    Err("OS credential store is only implemented for Windows DPAPI".to_string())
}

#[cfg(not(windows))]
fn unprotect_secret(_protected: &[u8]) -> Result<Vec<u8>, String> {
    Err("OS credential store is only implemented for Windows DPAPI".to_string())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn provider_secret_roundtrips_through_dpapi_without_plaintext_on_disk() {
        let base = std::env::temp_dir().join(format!(
            "opuscad-credential-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let secret = "sk-test-secret-value-123456";
        let reference = store_secret_in(&base, PROVIDER_KEY_ID, secret).expect("store");
        let blob = std::fs::read(blob_path(&base, PROVIDER_KEY_ID)).expect("blob");
        assert!(!String::from_utf8_lossy(&blob).contains(secret));
        assert_eq!(
            load_secret_in(&base, &reference).expect("load").as_deref(),
            Some(secret)
        );
        assert!(reference.starts_with(REF_PREFIX));
        delete_secret_in(&base, PROVIDER_KEY_ID).expect("delete");
        assert!(load_secret_in(&base, &reference).expect("load after delete").is_none());
        let _ = std::fs::remove_dir_all(&base);
    }
}
