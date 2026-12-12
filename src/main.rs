#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod archive;
mod config;
mod fsutil;
mod icon;
mod instance;
mod notify;
pub mod trash;
pub mod ui;
mod whycode;

use eframe::egui;

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--export-icon") {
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

    // Une seule instance : un second lancement réaffiche la fenêtre existante.
    if instance::already_running() {
        instance::request_show();
        return Ok(());
    }

    let cfg = config::Config::load();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1190.0, 760.0])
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
