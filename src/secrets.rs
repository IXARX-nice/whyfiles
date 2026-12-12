//! Stockage local sécurisé de la clé API NVIDIA.
//!
//! La clé n'est plus écrite en clair dans `config.json`. Elle est chiffrée
//! avec DPAPI (`CryptProtectData`) et liée au compte Windows courant : un
//! autre utilisateur de la machine ne peut pas la déchiffrer.

use crate::config;
use std::fs;
use std::path::PathBuf;

const ENTROPY: &[u8] = b"whyfiles-nvidia-key-v1";

fn path() -> PathBuf {
    config::data_dir().join("secrets.bin")
}

#[cfg(windows)]
fn blob(data: &[u8]) -> windows_sys::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
    windows_sys::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    }
}

#[cfg(windows)]
fn protect(raw: &[u8]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN,
    };

    let data_in = blob(raw);
    let entropy = blob(ENTROPY);
    let mut data_out = blob(&[]);
    let ok = unsafe {
        CryptProtectData(
            &data_in,
            std::ptr::null(),
            &entropy,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
    };
    if ok == 0 {
        return Err(format!(
            "chiffrement DPAPI impossible (erreur {})",
            std::io::Error::last_os_error()
        ));
    }
    let bytes = unsafe {
        std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize).to_vec()
    };
    unsafe {
        LocalFree(data_out.pbData as _);
    }
    Ok(bytes)
}

#[cfg(windows)]
fn unprotect(raw: &[u8]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN,
    };

    let data_in = blob(raw);
    let entropy = blob(ENTROPY);
    let mut data_out = blob(&[]);
    let ok = unsafe {
        CryptUnprotectData(
            &data_in,
            std::ptr::null_mut(),
            &entropy,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
    };
    if ok == 0 {
        return Err(format!(
            "déchiffrement DPAPI impossible (erreur {})",
            std::io::Error::last_os_error()
        ));
    }
    let bytes = unsafe {
        std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize).to_vec()
    };
    unsafe {
        LocalFree(data_out.pbData as _);
    }
    Ok(bytes)
}

#[cfg(not(windows))]
fn protect(raw: &[u8]) -> Result<Vec<u8>, String> {
    Ok(raw.to_vec())
}

#[cfg(not(windows))]
fn unprotect(raw: &[u8]) -> Result<Vec<u8>, String> {
    Ok(raw.to_vec())
}

/// Charge la clé stockée. Renvoie une chaîne vide si elle n'existe pas.
pub fn load() -> String {
    let Ok(raw) = fs::read(path()) else {
        return String::new();
    };
    match unprotect(&raw) {
        Ok(bytes) => String::from_utf8(bytes).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

/// Enregistre la clé chiffrée. Une clé vide efface le fichier.
pub fn save(key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return clear();
    }
    let encrypted = protect(key.as_bytes())?;
    fs::write(path(), encrypted).map_err(|e| format!("écriture de secrets.bin impossible : {e}"))
}

pub fn clear() -> Result<(), String> {
    match fs::remove_file(path()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("suppression de secrets.bin impossible : {e}")),
    }
}

pub fn exists() -> bool {
    path().exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_dpapi() {
        if !cfg!(windows) {
            return;
        }
        let original = "nvapi-test-roundtrip-1234567890";
        let encrypted = protect(original.as_bytes()).unwrap();
        assert_ne!(encrypted, original.as_bytes());
        let decrypted = unprotect(&encrypted).unwrap();
        assert_eq!(String::from_utf8(decrypted).unwrap(), original);
    }
}
