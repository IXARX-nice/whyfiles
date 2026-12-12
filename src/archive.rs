//! Archives ZIP : extraction sûre (anti zip-slip, limites de taille) utilisée
//! par le menu contextuel et par WhyCode.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 20_000;
const MAX_TOTAL: u64 = 2 * 1024 * 1024 * 1024; // 2 Gio

pub fn is_zip(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("zip"))
        .unwrap_or(false)
}

/// Dossier par défaut : `<dossier de l'archive>/<nom de l'archive>/`.
pub fn default_dest(zip_path: &Path) -> PathBuf {
    let parent = zip_path.parent().unwrap_or(Path::new("."));
    let stem = zip_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "archive".to_string());
    parent.join(stem)
}

/// Extrait une archive dans `dest`. Renvoie `(fichiers, octets)`.
pub fn extract(zip_path: &Path, dest: &Path) -> Result<(usize, u64), String> {
    let file = fs::File::open(zip_path)
        .map_err(|e| format!("Ouverture de {} impossible : {e}", zip_path.display()))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Archive ZIP invalide : {e}"))?;

    fs::create_dir_all(dest).map_err(|e| format!("Création de {} impossible : {e}", dest.display()))?;
    let root = fs::canonicalize(dest).unwrap_or_else(|_| dest.to_path_buf());

    let mut files = 0usize;
    let mut total = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Lecture de l'entrée {i} impossible : {e}"))?;

        let Some(rel) = entry.enclosed_name() else {
            return Err(format!(
                "Archive refusée : chemin dangereux « {} ».",
                entry.name()
            ));
        };
        let out = root.join(&rel);
        // Double vérification après canonicalisation du parent.
        if !out.starts_with(&root) {
            return Err("Archive refusée : tentative d'écriture hors du dossier cible.".to_string());
        }

        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("{} : {e}", out.display()))?;
            continue;
        }

        files += 1;
        if files > MAX_FILES {
            return Err(format!(
                "Archive refusée : plus de {MAX_FILES} fichiers (protection zip bomb)."
            ));
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{} : {e}", parent.display()))?;
        }

        let mut target = out.clone();
        if target.exists() {
            target = crate::fsutil::unique_target(
                target.parent().unwrap_or(&root),
                &target
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "fichier".to_string()),
            );
        }

        let mut f = fs::File::create(&target)
            .map_err(|e| format!("Création de {} impossible : {e}", target.display()))?;
        // Limite globale : on ne fait confiance ni à la taille annoncée ni au
        // débit de l'archive.
        let remaining = MAX_TOTAL.saturating_sub(total);
        let copied = io::copy(&mut entry.by_ref().take(remaining), &mut f)
            .map_err(|e| format!("Extraction de {} impossible : {e}", rel.display()))?;
        total += copied;
        if total >= MAX_TOTAL {
            return Err("Archive refusée : contenu décompressé supérieur à 2 Gio.".to_string());
        }
    }
    Ok((files, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zip_slip() {
        let dir = std::env::temp_dir().join("whyfiles-zip-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("evil.zip");
        {
            use std::io::Write;
            let file = fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("../evade.txt", opts).unwrap();
            zw.write_all(b"nope").unwrap();
            zw.finish().unwrap();
        }
        let dest = dir.join("out");
        let err = extract(&zip_path, &dest).unwrap_err();
        assert!(err.contains("dangereux") || err.contains("refusée"));
        assert!(!dir.join("evade.txt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_and_avoids_overwrite() {
        let dir = std::env::temp_dir().join("whyfiles-zip-ok");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("ok.zip");
        {
            use std::io::Write;
            let file = fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("a/b.txt", opts).unwrap();
            zw.write_all(b"bonjour").unwrap();
            zw.finish().unwrap();
        }
        let dest = dir.join("out");
        let (files, bytes) = extract(&zip_path, &dest).unwrap();
        assert_eq!(files, 1);
        assert_eq!(bytes, 7);
        assert_eq!(fs::read_to_string(dest.join("a/b.txt")).unwrap(), "bonjour");
        let _ = fs::remove_dir_all(&dir);
    }
}
