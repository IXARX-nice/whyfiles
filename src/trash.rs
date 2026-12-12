//! Corbeille Windows.
//!
//! Les suppressions passent par `SHFileOperationW` avec `FOF_ALLOWUNDO` : les
//! fichiers sont placés dans la corbeille et restent restaurables depuis
//! l'Explorateur (ou « Restaurer » sur le bureau). Les chemins doivent être
//! absolus et terminés par un double zéro.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::UI::Shell::{
    SHFileOperationW, SHFILEOPSTRUCTW, FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION,
    FOF_NOERRORUI, FOF_SILENT,
};

fn wide(path: &Path) -> Vec<u16> {
    let cleaned = path.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    OsStr::new(&cleaned)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Retire l'attribut lecture seule (récursivement pour un dossier), ce qui
/// évite une bonne partie des erreurs « accès refusé » (code 5).
fn clear_readonly(path: &Path) {
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
    if path.is_dir() {
        if let Ok(rd) = std::fs::read_dir(path) {
            for entry in rd.flatten() {
                clear_readonly(&entry.path());
            }
        }
    }
}

fn describe(code: u32, aborted: bool) -> String {
    if aborted {
        return "L'opération a été annulée.".to_string();
    }
    match code {
        2 | 3 | 0x402 => "Fichier introuvable : il a peut-être déjà été déplacé.".to_string(),
        5 | 0x78 => "Accès refusé : le fichier est en lecture seule, ouvert dans une autre application ou protégé par Windows.".to_string(),
        0x7C => "Le fichier est utilisé par une autre application. Ferme-la puis réessaie.".to_string(),
        0x7E => "Le chemin est trop long ou invalide.".to_string(),
        0 => String::new(),
        c => format!("La corbeille a refusé l'opération (code {c})."),
    }
}

/// Envoie un ou plusieurs éléments dans la corbeille Windows.
///
/// Renvoie le nombre d'éléments traités, ou un message lisible en cas
/// d'échec. Un élément peut avoir été supprimé avant qu'une erreur n'arrive :
/// le message le précise via le code retour de l'API.
pub fn to_recycle_bin(paths: &[PathBuf]) -> Result<usize, String> {
    if paths.is_empty() {
        return Ok(0);
    }

    // SHFileOperation exige des chemins absolus.
    let mut list: Vec<Vec<u16>> = Vec::new();
    let mut count = 0usize;
    for p in paths {
        if !p.exists() {
            continue;
        }
        let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        clear_readonly(p);
        let mut w = wide(&abs);
        if !w.ends_with(&[0, 0]) {
            w.push(0);
        }
        count += 1;
        list.push(w);
    }
    if count == 0 {
        return Err("Aucun élément à mettre à la corbeille.".to_string());
    }

    let mut from: Vec<u16> = Vec::new();
    for w in list {
        from.extend_from_slice(&w);
    }
    from.push(0);

    let mut op = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };

    let code = unsafe { SHFileOperationW(&mut op) } as u32;
    let aborted = op.fAnyOperationsAborted != 0;
    if code != 0 || aborted {
        return Err(describe(code, aborted));
    }
    Ok(count)
}

/// Suppression définitive (Maj+Suppr), après confirmation dans l'interface.
pub fn delete_permanently(path: &Path) -> Result<(), String> {
    let mut perms_ok = true;
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            perms_ok = std::fs::set_permissions(path, perms).is_ok();
        }
    }
    let result = if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    result.map_err(|e| {
        if e.raw_os_error() == Some(5) {
            "Accès refusé (code 5) : fichier en lecture seule, verrouillé ou protégé."
                .to_string()
        } else if !perms_ok {
            format!("Impossible de modifier les permissions : {e}")
        } else {
            e.to_string()
        }
    })
}
