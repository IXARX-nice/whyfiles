//! Sélecteur de fichiers et de dossiers **intégré** à l'application.
//!
//! Les boîtes de dialogue natives (`rfd`) ouvrent une fenêtre système qui
//! ressemble à l'explorateur Windows. whyfiles affiche donc son propre
//! sélecteur, dans son style et dans sa fenêtre : aucune fenêtre système
//! n'apparaît pendant que l'application tourne.

use super::*;
use crate::fsutil;
use eframe::egui::{self, Align2, FontId, RichText, Sense};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickerKind {
    /// Choix d'un ou plusieurs fichiers.
    Files,
    /// Choix du dossier courant.
    Folder,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickerTarget {
    /// Pièces jointes de WhyCode.
    Attachments,
    /// Dossier surveillé par le tri automatique.
    AutoFolder,
    /// Dossier de travail de WhyCode.
    CodeWorkspace,
}

pub struct PickerState {
    pub kind: PickerKind,
    pub target: PickerTarget,
    pub title: String,
    pub dir: PathBuf,
    pub edit: String,
    pub entries: Vec<fsutil::Entry>,
    pub selected: HashSet<PathBuf>,
    pub error: Option<String>,
}

impl PickerState {
    pub fn new(kind: PickerKind, target: PickerTarget, title: &str, start: PathBuf) -> Self {
        let mut state = Self {
            kind,
            target,
            title: title.to_string(),
            dir: start.clone(),
            edit: start.display().to_string(),
            entries: Vec::new(),
            selected: HashSet::new(),
            error: None,
        };
        state.navigate(start);
        state
    }

    /// Charge le contenu d'un dossier. Les dossiers passent avant les
    /// fichiers, puis l'ordre alphabétique (insensible à la casse).
    fn navigate(&mut self, dir: PathBuf) {
        let dir = if dir.is_file() {
            dir.parent().map(Path::to_path_buf).unwrap_or(dir)
        } else {
            dir
        };
        match fsutil::read_dir(&dir, true) {
            Ok(mut entries) => {
                entries.sort_by(|a, b| {
                    b.is_dir
                        .cmp(&a.is_dir)
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
                self.dir = dir;
                self.edit = self.dir.display().to_string();
                self.entries = entries;
                self.error = None;
            }
            Err(e) => {
                self.error = Some(format!("{} : {e}", dir.display()));
                self.edit = self.dir.display().to_string();
            }
        }
    }
}

/// Une ligne cliquable du sélecteur, avec l'icône utilisée dans le navigateur.
fn picker_row(ui: &mut egui::Ui, e: &fsutil::Entry, selected: bool) -> egui::Response {
    let p = crate::ui::theme::p();
    let width = ui.available_width().max(140.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 21.0), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 4.0, p.sel);
    } else if resp.hovered() {
        painter.rect_filled(rect, 4.0, p.button_hover);
    }
    let icon = egui::Rect::from_min_size(
        rect.min + egui::vec2(6.0, 4.0),
        egui::vec2(13.0, 13.0),
    );
    paint_entry_icon(painter, icon, e);
    let color = if selected || e.is_dir { p.accent } else { p.text };
    painter.text(
        rect.left_center() + egui::vec2(26.0, 0.0),
        Align2::LEFT_CENTER,
        elide(&e.name, 80),
        FontId::proportional(11.5),
        color,
    );
    if !e.is_dir {
        painter.text(
            rect.right_center() - egui::vec2(8.0, 0.0),
            Align2::RIGHT_CENTER,
            fsutil::human_size(e.size),
            FontId::proportional(10.0),
            p.dim,
        );
    }
    resp
}

impl WhyFiles {
    /// Ouvre le sélecteur intégré. `start` est le dossier de départ ; s'il
    /// n'existe pas, le dossier affiché est utilisé.
    pub fn open_picker(
        &mut self,
        kind: PickerKind,
        target: PickerTarget,
        title: &str,
        start: PathBuf,
    ) {
        let start = if start.is_dir() {
            start
        } else {
            self.current_dir()
        };
        self.picker = Some(PickerState::new(kind, target, title, start));
    }

    pub fn draw_picker(&mut self, ctx: &egui::Context) {
        let Some(mut pk) = self.picker.take() else {
            return;
        };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.picker = None;
            return;
        }

        let places = self.places.clone();
        let drives = self.drives.clone();
        let title = pk.title.clone();
        let mut close = false;
        let mut accept = false;
        let mut nav: Option<PathBuf> = None;
        let mut typed = false;
        let mut refresh = false;

        egui::Window::new(title)
            .id(egui::Id::new("whyfiles-picker"))
            .collapsible(false)
            .resizable(true)
            .default_size([680.0, 480.0])
            .min_size([440.0, 320.0])
            .max_width(900.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(ui.available_width());
                ui.horizontal(|ui| {
                    if ui
                        .button("↑ Parent")
                        .on_hover_text("Remonter d'un dossier")
                        .clicked()
                    {
                        if let Some(p) = pk.dir.parent() {
                            nav = Some(p.to_path_buf());
                        }
                    }
                    if ui.button("Actualiser").clicked() {
                        refresh = true;
                    }
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut pk.edit)
                            .desired_width(ui.available_width())
                            .hint_text("Chemin du dossier ou du fichier…"),
                    );
                    if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        typed = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Aller à")
                            .size(10.0)
                            .color(crate::ui::theme::p().dim),
                    );
                    for (name, path) in &places {
                        if ui.small_button(*name).clicked() {
                            nav = Some(path.clone());
                        }
                    }
                    for d in &drives {
                        let label = d.display().to_string().replace('\\', "");
                        if ui.small_button(label).clicked() {
                            nav = Some(d.clone());
                        }
                    }
                });
                ui.label(
                    RichText::new(match pk.kind {
                        PickerKind::Folder => {
                            "Clique sur un dossier pour y entrer, puis choisis le dossier courant."
                        }
                        PickerKind::Files => {
                            "Clique sur un dossier pour l'ouvrir, sur un fichier pour le sélectionner. Double-clic : ajouter ce fichier."
                        }
                    })
                    .size(9.5)
                    .color(crate::ui::theme::p().dim),
                );
                ui.add_space(4.0);

                egui::Frame::none()
                    .fill(crate::ui::theme::p().bg)
                    .rounding(6.0)
                    .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height(300.0)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if let Some(err) = &pk.error {
                                    ui.label(
                                        RichText::new(format!("✗ {err}"))
                                            .size(10.5)
                                            .color(crate::ui::theme::p().red),
                                    );
                                }
                                if pk.entries.is_empty() && pk.error.is_none() {
                                    ui.label(
                                        RichText::new("(dossier vide)")
                                            .size(10.5)
                                            .color(crate::ui::theme::p().dim),
                                    );
                                }
                                for e in &pk.entries {
                                    if e.is_dir {
                                        if picker_row(ui, e, false).clicked() {
                                            nav = Some(e.path.clone());
                                        }
                                    } else if pk.kind == PickerKind::Files {
                                        let selected = pk.selected.contains(&e.path);
                                        let resp = picker_row(ui, e, selected);
                                        if resp.clicked() {
                                            if selected {
                                                pk.selected.remove(&e.path);
                                            } else {
                                                pk.selected.insert(e.path.clone());
                                            }
                                        }
                                        if resp.double_clicked() {
                                            pk.selected.clear();
                                            pk.selected.insert(e.path.clone());
                                            accept = true;
                                        }
                                    }
                                }
                            });
                    });

                ui.add_space(4.0);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    let label = match pk.kind {
                        PickerKind::Folder => "Choisir ce dossier".to_string(),
                        PickerKind::Files if pk.selected.is_empty() => {
                            "Joindre les fichiers".to_string()
                        }
                        PickerKind::Files => {
                            format!("Joindre {} fichier(s)", pk.selected.len())
                        }
                    };
                    let enabled = pk.kind == PickerKind::Folder || !pk.selected.is_empty();
                    if ui
                        .add_enabled(enabled, accent_button(label))
                        .clicked()
                    {
                        accept = true;
                    }
                    if ui.button("Annuler").clicked() {
                        close = true;
                    }
                    if pk.kind == PickerKind::Files && !pk.selected.is_empty() {
                        if ui.small_button("Tout désélectionner").clicked() {
                            pk.selected.clear();
                        }
                    }
                });
                ui.label(
                    RichText::new(elide(&pk.dir.display().to_string(), 70))
                        .size(9.5)
                        .color(crate::ui::theme::p().dim),
                );
            });

        if close {
            self.picker = None;
            return;
        }

        if let Some(dir) = nav {
            pk.navigate(dir);
        } else if typed {
            let raw = pk.edit.trim().trim_matches('"').to_string();
            let p = PathBuf::from(&raw);
            if p.is_dir() {
                pk.navigate(p);
            } else if p.is_file() {
                if pk.kind == PickerKind::Files {
                    pk.selected.insert(p.clone());
                }
                if let Some(parent) = p.parent() {
                    pk.navigate(parent.to_path_buf());
                }
            } else {
                pk.error = Some(format!("Introuvable : {raw}"));
                pk.edit = pk.dir.display().to_string();
            }
        } else if refresh {
            pk.navigate(pk.dir.clone());
        }

        if accept {
            match pk.target {
                PickerTarget::Attachments => {
                    let mut files: Vec<PathBuf> = pk
                        .selected
                        .iter()
                        .filter(|p| p.is_file())
                        .cloned()
                        .collect();
                    files.sort();
                    if let Some(w) = &mut self.whycode {
                        for f in files {
                            if !w.attachments.contains(&f) {
                                w.attachments.push(f);
                            }
                        }
                    }
                }
                PickerTarget::AutoFolder => {
                    self.cfg.auto_folder = Some(pk.dir.clone());
                    self.cfg.auto_watch = true;
                    self.auto_last_count = 0;
                    self.auto_last_check = Instant::now();
                    self.dirty = true;
                }
                PickerTarget::CodeWorkspace => {
                    self.cfg.code_workspace = Some(pk.dir.clone());
                    if let Some(w) = &mut self.whycode {
                        w.workspace = pk.dir.clone();
                    }
                    self.dirty = true;
                }
            }
            self.picker = None;
            return;
        }

        self.picker = Some(pk);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "whyfiles-picker-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dossier")).unwrap();
        std::fs::write(dir.join("a.txt"), b"a").unwrap();
        std::fs::write(dir.join("z.txt"), b"z").unwrap();
        dir
    }

    #[test]
    fn picker_lists_folders_first() {
        let dir = sample("ordre");
        let pk = PickerState::new(
            PickerKind::Files,
            PickerTarget::Attachments,
            "test",
            dir.clone(),
        );
        assert_eq!(pk.dir, dir);
        assert!(pk.entries[0].is_dir, "le dossier doit venir en premier");
        let names: Vec<&str> = pk.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["dossier", "a.txt", "z.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn picker_starts_from_file_parent() {
        let dir = sample("parent");
        let pk = PickerState::new(
            PickerKind::Files,
            PickerTarget::Attachments,
            "test",
            dir.join("a.txt"),
        );
        assert_eq!(pk.dir, dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
