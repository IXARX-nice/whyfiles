//! Mises à jour OTA basées sur les releases GitHub (tags Git `vX.Y.Z`).
//!
//! Le client ne fait jamais de `git pull` : il interroge la dernière release,
//! compare les versions, télécharge l'asset correspondant (setup ou exe
//! portable), vérifie son SHA-256, puis délègue le remplacement à un helper
//! lancé depuis `%TEMP%` après la fermeture de l'application.

use crate::config::{self, Config};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub asset_name: String,
    pub asset_url: String,
    pub size: u64,
    pub sha256: String,
    pub html_url: String,
}

pub struct CheckResult {
    pub release: Option<ReleaseInfo>,
    pub etag: String,
}

pub enum UpdateEvent {
    Progress { done: u64, total: u64 },
    /// Résultat d'une vérification : version disponible (ou None) et ETag.
    Checked {
        release: Option<ReleaseInfo>,
        etag: String,
        error: Option<String>,
    },
    Ready(ReleaseInfo),
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallKind {
    Installed,
    Portable,
}

impl InstallKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Installed => "version installée",
            Self::Portable => "version portable",
        }
    }
}

pub fn install_kind() -> InstallKind {
    let Some(exe) = std::env::current_exe().ok() else {
        return InstallKind::Portable;
    };
    let Some(dir) = exe.parent() else {
        return InstallKind::Portable;
    };
    let Some(base) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return InstallKind::Portable;
    };
    let installed = base.join("Programs").join("whyfiles");
    if dir
        .to_string_lossy()
        .eq_ignore_ascii_case(&installed.to_string_lossy())
    {
        InstallKind::Installed
    } else {
        InstallKind::Portable
    }
}

fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    match (parse_version(remote), parse_version(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    size: u64,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

/// Interroge la dernière release GitHub. `Ok(CheckResult)` avec
/// `release: None` signifie « déjà à jour » ou « non modifiée ».
pub fn check(cfg: &Config) -> Result<CheckResult, String> {
    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        config::REPO_SLUG
    );
    let mut req = ureq::get(&url)
        .set("User-Agent", "whyfiles-updater/1.0")
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(20));
    if !cfg.update_etag.trim().is_empty() {
        req = req.set("If-None-Match", cfg.update_etag.trim());
    }
    let resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(304, _)) => {
            return Ok(CheckResult {
                release: None,
                etag: cfg.update_etag.clone(),
            });
        }
        Err(ureq::Error::Status(code, _)) => {
            return Err(match code {
                403 | 429 => "GitHub limite temporairement les vérifications. Réessaie plus tard.".into(),
                404 => "Aucune release publiée sur le dépôt.".into(),
                _ => format!("GitHub a répondu avec le code {code}."),
            });
        }
        Err(e) => return Err(format!("vérification impossible : {e}")),
    };
    let etag = resp.header("ETag").unwrap_or("").to_string();
    let text = resp.into_string().map_err(|e| e.to_string())?;
    let api: ApiRelease =
        serde_json::from_str(&text).map_err(|e| format!("réponse GitHub invalide : {e}"))?;

    if api.tag_name.contains('-') && !api.tag_name.contains("-stable") {
        // Les pré-releases ne sont pas proposées.
        return Ok(CheckResult {
            release: None,
            etag,
        });
    }
    if !is_newer(&api.tag_name, CURRENT_VERSION) {
        return Ok(CheckResult {
            release: None,
            etag,
        });
    }

    let kind = install_kind();
    let preferred = match kind {
        InstallKind::Installed => "WhyFiles-Setup.exe",
        InstallKind::Portable => "whyfiles.exe",
    };
    let asset = api
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(preferred))
        .or_else(|| {
            api.assets.iter().find(|a| {
                a.name.eq_ignore_ascii_case("WhyFiles-Setup.exe")
                    || a.name.eq_ignore_ascii_case("whyfiles.exe")
            })
        });
    let Some(asset) = asset else {
        return Err("la release ne contient aucun exécutable Windows.".into());
    };
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .unwrap_or("")
        .to_string();
    if sha256.is_empty() {
        return Err("la release ne fournit pas de SHA-256 vérifiable.".into());
    }

    Ok(CheckResult {
        release: Some(ReleaseInfo {
            version: api.tag_name.trim_start_matches('v').to_string(),
            tag: api.tag_name.clone(),
            notes: if api.name.trim().is_empty() {
                api.body.clone()
            } else {
                format!("{}\n\n{}", api.name, api.body)
            },
            asset_name: asset.name.clone(),
            asset_url: asset.browser_download_url.clone(),
            size: asset.size,
            sha256,
            html_url: api.html_url,
        }),
        etag,
    })
}

pub fn download(info: &ReleaseInfo, dest: &Path, tx: &Sender<UpdateEvent>) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let resp = ureq::get(&info.asset_url)
        .set("User-Agent", "whyfiles-updater/1.0")
        .timeout(Duration::from_secs(120))
        .call()
        .map_err(|e| format!("téléchargement impossible : {e}"))?;
    let total = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(info.size);
    if total > MAX_DOWNLOAD {
        return Err("l'archive de mise à jour est trop volumineuse.".into());
    }
    let mut reader = resp.into_reader();
    let mut file = fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > MAX_DOWNLOAD {
            let _ = fs::remove_file(dest);
            return Err("téléchargement interrompu : taille maximale dépassée.".into());
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        let _ = tx.send(UpdateEvent::Progress { done, total });
    }
    file.flush().map_err(|e| e.to_string())?;
    let actual = format!("{:x}", hasher.finalize());
    if !actual.eq_ignore_ascii_case(&info.sha256) {
        let _ = fs::remove_file(dest);
        return Err(format!(
            "SHA-256 invalide : attendu {}, obtenu {actual}.",
            info.sha256
        ));
    }
    Ok(())
}

pub fn temp_dir() -> PathBuf {
    std::env::temp_dir().join("whyfiles-update")
}

/// Prépare et lance le helper qui appliquera la mise à jour après la
/// fermeture de l'application.
pub fn launch_apply(asset: &Path, mode: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let helper = temp_dir().join("whyfiles-updater.exe");
    fs::copy(&exe, &helper).map_err(|e| format!("copie du helper impossible : {e}"))?;
    let pid = std::process::id().to_string();
    let mut cmd = Command::new(&helper);
    cmd.args([
        "--apply-update",
        &pid,
        &asset.to_string_lossy(),
        mode,
        &exe.to_string_lossy(),
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.spawn()
        .map_err(|e| format!("lancement du programme de mise à jour impossible : {e}"))?;
    Ok(())
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Supprime les restes d'une ancienne mise à jour (helper, installeur).
pub fn cleanup_stale() {
    let dir = temp_dir();
    let Ok(rd) = fs::read_dir(&dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|d| d.as_secs() > 86_400)
            .unwrap_or(false);
        if old {
            let _ = fs::remove_file(p);
        }
    }
}

#[cfg(windows)]
fn wait_for_pid(pid: u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            let _ = WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
        }
    }
    // Laisse au système le temps de libérer les handles de fichiers.
    std::thread::sleep(Duration::from_millis(400));
    let _ = WAIT_OBJECT_0;
}

#[cfg(not(windows))]
fn wait_for_pid(_pid: u32) {
    std::thread::sleep(Duration::from_secs(1));
}

/// Applique la mise à jour puis relance whyfiles. Exécuté par le helper.
pub fn apply_update(pid: u32, asset: &Path, mode: &str, target: &Path) {
    wait_for_pid(pid);
    let ok = if mode == "setup" {
        run_setup(asset)
    } else {
        replace_portable(asset, target)
    };
    let _ = fs::remove_file(asset);
    if ok {
        let _ = Command::new(target).spawn();
    }
    let _ = fs::remove_file(std::env::current_exe().unwrap_or_default());
}

fn run_setup(setup: &Path) -> bool {
    let mut cmd = Command::new(setup);
    cmd.args([
        "/VERYSILENT",
        "/SUPPRESSMSGBOXES",
        "/NORESTART",
        "/CLOSEAPPLICATIONS",
        "/FORCECLOSEAPPLICATIONS",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

fn replace_portable(asset: &Path, target: &Path) -> bool {
    let backup = target.with_extension("exe.old");
    let _ = fs::remove_file(&backup);
    if fs::rename(target, &backup).is_err() {
        return false;
    }
    if fs::copy(asset, target).is_err() {
        let _ = fs::rename(&backup, target);
        return false;
    }
    let _ = fs::remove_file(&backup);
    true
}

/// Petite aide pour la section Paramètres.
pub fn last_check_label(cfg: &Config) -> String {
    if cfg.update_last_check <= 0 {
        return "Jamais".into();
    }
    let delta = (now_secs() - cfg.update_last_check).max(0);
    if delta < 60 {
        "à l'instant".into()
    } else if delta < 3600 {
        format!("il y a {} min", delta / 60)
    } else if delta < 86_400 {
        format!("il y a {} h", delta / 3600)
    } else {
        format!("il y a {} j", delta / 86_400)
    }
}

pub fn now() -> i64 {
    now_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_semantically() {
        assert!(is_newer("v1.5.0", "1.4.0"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(!is_newer("1.4.0", "1.4.0"));
        assert!(!is_newer("1.4.0", "1.5.0"));
        assert!(!is_newer("n/a", "1.4.0"));
    }

    #[test]
    fn version_parsing_ignores_prefix_and_suffix() {
        assert_eq!(parse_version("v1.2.3-beta"), Some((1, 2, 3)));
        assert_eq!(parse_version("2.0"), Some((2, 0, 0)));
        assert_eq!(parse_version("abc"), None);
    }
}
