//! Instance unique de whyfiles.
//!
//! Un mutex nommé Windows empêche l'ouverture de plusieurs processus. Quand
//! l'utilisateur relance l'application (raccourci, menu Démarrer…), le second
//! processus dépose une demande d'affichage puis se termine : l'instance déjà
//! en arrière-plan se montre, au lieu d'ajouter un doublon.

use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;

const MUTEX_NAME: &str = "Local\\whyfiles-single-instance-2026";

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// Renvoie `true` si une autre instance tourne déjà.
pub fn already_running() -> bool {
    let name = wide(MUTEX_NAME);
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle == std::ptr::null_mut() {
            // Impossible de créer le mutex : on laisse démarrer l'application.
            return false;
        }
        // Le handle n'est volontairement jamais fermé : le mutex reste vivant
        // pendant toute la durée du processus.
        GetLastError() == ERROR_ALREADY_EXISTS
    }
}

fn request_path() -> std::path::PathBuf {
    crate::config::data_dir().join("show.request")
}

/// Demande à l'instance existante de réafficher sa fenêtre.
pub fn request_show() {
    let _ = fs::write(request_path(), b"show");
}

/// Consomme la demande d'affichage, si elle existe.
pub fn consume_show() -> bool {
    let path = request_path();
    if path.exists() {
        let _ = fs::remove_file(&path);
        true
    } else {
        false
    }
}
