#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod archive;
mod config;
mod fsutil;
mod icon;
mod instance;
mod notify;
mod secrets;
pub mod trash;
pub mod ui;
mod update;
mod whycode;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    // Les modes console (--version, --check-update) doivent pouvoir écrire
    // dans le terminal parent même si le binaire est en sous-système Windows.
    if args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--version" | "--check-update" | "--apply-update"
        )
    }) {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(u32::MAX);
        }
    }

    if args.iter().any(|a| a == "--version") {
        println!("whyfiles {}", update::CURRENT_VERSION);
        return Ok(());
    }

    // Helper interne : applique la mise à jour après la fermeture de l'app.
    if let Some(pos) = args.iter().position(|a| a == "--apply-update") {
        if let (Some(pid), Some(asset), Some(mode), Some(target)) = (
            args.get(pos + 1).and_then(|v| v.parse::<u32>().ok()),
            args.get(pos + 2),
            args.get(pos + 3),
            args.get(pos + 4),
        ) {
            update::apply_update(
                pid,
                std::path::Path::new(asset),
                mode,
                std::path::Path::new(target),
            );
        }
        return Ok(());
    }

    if args.iter().any(|a| a == "--check-update") {
        let cfg = config::Config::load();
        let text = match update::check(&cfg) {
            Ok(result) => match result.release {
                Some(info) => format!(
                    "mise à jour disponible : {} ({} octets, sha256 {})",
                    info.version, info.size, info.sha256
                ),
                None => format!("whyfiles {} est à jour.", update::CURRENT_VERSION),
            },
            Err(e) => format!("vérification impossible : {e}"),
        };
        println!("{text}");
        // Trace aussi dans un fichier : utile depuis une fenêtre sans console.
        let _ = std::fs::write(
            std::env::temp_dir().join("whyfiles-update-check.txt"),
            &text,
        );
        return Ok(());
    }

    if args.iter().any(|a| a == "--export-icon") {
        let _ = std::fs::write("whyfiles.ico", icon::ico_bytes());
        return Ok(());
    }

    if std::env::args().any(|a| a == "--test-toast") {
        notify::register_app_id();
        ai::write_app_icon();
        notify::toast(
            "whyfiles · tri terminé",
            "Ceci est une notification de test : l'agent IA écrira ici le résumé du rangement.",
            notify::app_icon_path().as_deref(),
        );
        std::thread::sleep(std::time::Duration::from_secs(3));
        return Ok(());
    }

    notify::register_app_id();
    ai::write_app_icon();
    update::cleanup_stale();

    // Une seule instance : un second lancement réaffiche la fenêtre existante.
    if instance::already_running() {
        instance::request_show();
        return Ok(());
    }

    let cfg = config::Config::load();
    let size = cfg.window_size;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size([900.0, 520.0])
            .with_title("whyfiles")
            .with_icon(icon::window_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "whyfiles",
        options,
        Box::new(move |cc| Ok(Box::new(ui::WhyFiles::new(cc, cfg)))),
    )
}
