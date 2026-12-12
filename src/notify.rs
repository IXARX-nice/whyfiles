use std::path::Path;
use std::process::{Command, Stdio};
use tauri_winrt_notification::{Duration, Toast};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Windows 10 : les toasts d'une app non installee necessitent un AppUserModelID
/// enregistre. On declare le notre dans le registre utilisateur au premier lancement.
pub fn register_app_id() {
    #[cfg(windows)]
    {
        let _ = Command::new("reg")
            .args([
                "add",
                r"HKCU\Software\Classes\AppUserModelId\WhyFiles.Desktop",
                "/v",
                "DisplayName",
                "/t",
                "REG_SZ",
                "/d",
                "whyfiles",
                "/f",
            ])
            .creation_flags(0x08000000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = Command::new("reg")
            .args([
                "add",
                r"HKCU\Software\Classes\AppUserModelId\WhyFiles.Desktop",
                "/v",
                "IconUri",
                "/t",
                "REG_SZ",
                "/d",
                "shell:AppsFolder",
                "/f",
            ])
            .creation_flags(0x08000000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Affiche la notification Windows. Le texte vient de l'IA.
pub fn toast(title: &str, message: &str, icon: Option<&Path>) {
    let title = title.to_string();
    let message = message.to_string();
    let icon = icon.map(|p| p.to_path_buf());
    std::thread::spawn(move || {
        let mut toast = Toast::new("WhyFiles.Desktop")
            .title(&title)
            .text1(&message)
            .duration(Duration::Long);
        if let Some(icon) = icon.as_deref() {
            if icon.exists() {
                toast = toast.icon(icon, tauri_winrt_notification::IconCrop::Square, "whyfiles");
            }
        }
        if toast.show().is_err() {
            // Repli : l'AppID PowerShell est toujours enregistre sur Windows 10.
            let _ = Toast::new(Toast::POWERSHELL_APP_ID)
                .title(&title)
                .text1(&message)
                .duration(Duration::Long)
                .show();
        }
    });
}

pub fn app_icon_path() -> Option<std::path::PathBuf> {
    let p = crate::config::data_dir().join("whyfiles.ico");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}
