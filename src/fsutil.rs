use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui;

#[cfg(windows)]
use std::os::windows::fs::MetadataExt;

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub ext: String,
    pub hidden: bool,
}

impl Entry {
    pub fn type_label(&self) -> String {
        if self.is_dir {
            return "Dossier".to_string();
        }
        let ext = self.ext.to_lowercase();
        let label = match ext.as_str() {
            "pdf" => "Document PDF",
            "doc" | "docx" => "Document Word",
            "xls" | "xlsx" | "ods" | "csv" => "Tableur",
            "ppt" | "pptx" | "odp" => "Presentation",
            "txt" | "md" | "rtf" | "log" => "Texte",
            "jpg" | "jpeg" => "Image JPEG",
            "png" => "Image PNG",
            "gif" => "Image GIF",
            "webp" => "Image WebP",
            "bmp" | "tif" | "tiff" => "Image",
            "svg" => "Image vectorielle",
            "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => "Audio",
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" => "Video",
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => "Archive",
            "exe" | "msi" => "Application",
            "bat" | "cmd" | "ps1" | "sh" => "Script",
            "rs" | "py" | "js" | "ts" | "c" | "cpp" | "h" | "java" | "go" | "json"
            | "toml" | "yaml" | "yml" | "html" | "css" | "xml" => "Code source",
            _ => "Fichier",
        };
        if ext.is_empty() {
            label.to_string()
        } else {
            format!("{label} (.{})", ext)
        }
    }

    pub fn category_color(&self) -> egui::Color32 {
        use egui::Color32 as C;
        if self.is_dir {
            return C::from_rgb(93, 159, 208);
        }
        match self.ext.to_lowercase().as_str() {
            "pdf" => C::from_rgb(232, 98, 84),
            "doc" | "docx" | "odt" | "txt" | "md" | "rtf" | "log" => C::from_rgb(104, 160, 220),
            "xls" | "xlsx" | "ods" | "csv" => C::from_rgb(96, 186, 126),
            "ppt" | "pptx" | "odp" => C::from_rgb(231, 145, 84),
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "tif" | "tiff" => {
                C::from_rgb(196, 132, 214)
            }
            "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => C::from_rgb(224, 122, 158),
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" => C::from_rgb(193, 108, 222),
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => C::from_rgb(214, 184, 92),
            "exe" | "msi" | "bat" | "cmd" | "ps1" => C::from_rgb(160, 170, 178),
            "rs" | "py" | "js" | "ts" | "c" | "cpp" | "h" | "java" | "go" | "json" | "toml"
            | "yaml" | "yml" | "html" | "css" | "xml" => C::from_rgb(102, 194, 182),
            _ => C::from_rgb(140, 148, 156),
        }
    }
}

pub fn read_dir(path: &Path, show_hidden: bool) -> io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for item in fs::read_dir(path)? {
        let Ok(de) = item else { continue };
        let Ok(md) = de.metadata() else { continue };

        let mut hidden = de.file_name().to_string_lossy().starts_with('.');
        #[cfg(windows)]
        {
            if md.file_attributes() & 0x2 != 0 {
                hidden = true;
            }
        }
        if hidden && !show_hidden {
            continue;
        }

        let name = de.file_name().to_string_lossy().to_string();
        let p = de.path();
        let ext = if md.is_dir() {
            String::new()
        } else {
            p.extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };
        out.push(Entry {
            path: p,
            name,
            is_dir: md.is_dir(),
            size: if md.is_dir() { 0 } else { md.len() },
            modified: md.modified().ok(),
            ext,
            hidden,
        });
    }
    Ok(out)
}

pub fn count_root_files(path: &Path) -> usize {
    match fs::read_dir(path) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .filter_map(|e| e.metadata().ok().map(|m| !m.is_dir()))
            .count(),
        Err(_) => 0,
    }
}

pub fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} o");
    }
    let units = ["Ko", "Mo", "Go", "To"];
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", units[unit])
    } else if value >= 10.0 {
        format!("{value:.1} {}", units[unit])
    } else {
        format!("{value:.2} {}", units[unit])
    }
}

pub fn format_time(t: Option<SystemTime>) -> String {
    let Some(t) = t else { return String::new() };
    let Ok(odt) = time::OffsetDateTime::from_unix_timestamp(
        t.duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
    ) else {
        return String::new();
    };
    let offset = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    let odt = odt.to_offset(offset);
    format!(
        "{:02}/{:02}/{} {:02}:{:02}",
        odt.day(),
        odt.month() as u8,
        odt.year(),
        odt.hour(),
        odt.minute()
    )
}

pub fn timestamp() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn title_for_path(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            let s = path.to_string_lossy().to_string();
            s.trim_end_matches('\\').to_string()
        })
}

/// Cree un chemin de destination libre dans `dir` (ajoute " (2)", " (3)"...).
pub fn unique_target(dir: &Path, name: &str) -> PathBuf {
    let mut target = dir.join(name);
    if !target.exists() {
        return target;
    }
    let p = Path::new(name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    let ext = p
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    let mut i = 2;
    loop {
        let candidate = dir.join(format!("{stem} ({i}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
        i += 1;
        if i > 9999 {
            return dir.join(format!("{stem}-{}{ext}", timestamp()));
        }
    }
}

/// Deplace un fichier ou un dossier, y compris entre deux disques
/// (copie + suppression).
pub fn move_file(from: &Path, to: &Path) -> io::Result<PathBuf> {
    let parent = to.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    match fs::rename(from, to) {
        Ok(()) => Ok(to.to_path_buf()),
        Err(_) => {
            if from.is_dir() {
                copy_dir_all(from, to)?;
                fs::remove_dir_all(from)?;
            } else {
                fs::copy(from, to)?;
                fs::remove_file(from)?;
            }
            Ok(to.to_path_buf())
        }
    }
}

fn copy_dir_all(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

pub fn copy_file(from: &Path, to: &Path) -> io::Result<PathBuf> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(from, to)?;
    Ok(to.to_path_buf())
}

pub fn is_text_ext(ext: &str) -> bool {
    matches!(
        ext.to_lowercase().as_str(),
        "txt"
            | "md"
            | "markdown"
            | "csv"
            | "tsv"
            | "json"
            | "toml"
            | "yaml"
            | "yml"
            | "xml"
            | "html"
            | "htm"
            | "css"
            | "js"
            | "ts"
            | "jsx"
            | "tsx"
            | "py"
            | "rs"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "java"
            | "go"
            | "rb"
            | "php"
            | "sh"
            | "bat"
            | "cmd"
            | "ps1"
            | "log"
            | "ini"
            | "cfg"
            | "conf"
            | "sql"
            | "tex"
    )
}

pub fn snippet(path: &Path, max: usize) -> Option<String> {
    let md = fs::metadata(path).ok()?;
    if md.len() > 512 * 1024 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut cleaned = String::with_capacity(max);
    let mut last_space = false;
    for c in text.chars().take(max * 4) {
        let c = if c.is_whitespace() { ' ' } else { c };
        if c == ' ' {
            if last_space {
                continue;
            }
            last_space = true;
        } else {
            last_space = false;
        }
        cleaned.push(c);
        if cleaned.chars().count() >= max {
            break;
        }
    }
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

pub fn drives() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for letter in b'A'..=b'Z' {
        let p = format!("{}:\\", letter as char);
        if Path::new(&p).exists() {
            out.push(PathBuf::from(p));
        }
    }
    out
}

pub fn known_places() -> Vec<(&'static str, PathBuf)> {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_default();
    let candidates = [
        ("Accueil", home.clone()),
        ("Bureau", home.join("Desktop")),
        ("Documents", home.join("Documents")),
        ("Telechargements", home.join("Downloads")),
        ("Images", home.join("Pictures")),
        ("Musique", home.join("Music")),
        ("Videos", home.join("Videos")),
    ];
    candidates
        .into_iter()
        .filter(|(_, p)| p.exists())
        .collect()
}

/// Remplace les caracteres interdits dans un nom de dossier Windows.
pub fn sanitize_folder_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.trim().chars() {
        if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            out.push('-');
        } else if c.is_control() {
            continue;
        } else {
            out.push(c);
        }
    }
    let out = out.trim().trim_matches('.').trim().to_string();
    if out.is_empty() || out == "." || out == ".." {
        "Divers".to_string()
    } else if out.chars().count() > 60 {
        out.chars().take(60).collect()
    } else {
        out
    }
}
