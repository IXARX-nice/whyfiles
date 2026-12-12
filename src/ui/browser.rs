use super::*;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Id, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use std::path::{Path, PathBuf};

impl WhyFiles {
    // -----------------------------------------------------------------------
    // Barre de menus
    // -----------------------------------------------------------------------
    pub fn draw_menus(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        egui::TopBottomPanel::top("menubar")
            .frame(
                egui::Frame::none()
                    .fill(crate::ui::theme::p().header)
                    .inner_margin(egui::Margin::symmetric(10.0, 3.0)),
            )
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.add(
                        egui::Image::new(egui::load::SizedTexture::new(
                            self.logo.id(),
                            Vec2::splat(18.0),
                        ))
                        .rounding(4.0),
                    );
                    ui.add_space(2.0);
                    ui.label(RichText::new("whyfiles").strong().size(14.0).color(crate::ui::theme::p().accent));
                    ui.add_space(8.0);

                    ui.menu_button("Fichier", |ui| {
                        if ui.button("Nouvel onglet        Ctrl+T").clicked() {
                            actions.push(Action::NewTab);
                            ui.close_menu();
                        }
                        if ui.button("Nouveau dossier      Ctrl+Maj+N").clicked() {
                            actions.push(Action::NewFolder);
                            ui.close_menu();
                        }
                        if ui.button("Actualiser           F5").clicked() {
                            actions.push(Action::Refresh);
                            ui.close_menu();
                        }
                        ui.separator();
                        let p = self.current_dir();
                        if ui.button("Trier ce dossier avec l'IA").clicked() {
                            actions.push(Action::SortAi(p.clone()));
                            ui.close_menu();
                        }
                        if ui.button("Ouvrir dans l'explorateur Windows").clicked() {
                            actions.push(Action::OpenExplorer(p));
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Fermer l'onglet       Ctrl+W").clicked() {
                            actions.push(Action::CloseTab(self.active));
                            ui.close_menu();
                        }
                        if ui.button("Quitter").clicked() {
                            self.quitting = true;
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });

                    ui.menu_button("Édition", |ui| {
                        if ui.button("Tout sélectionner    Ctrl+A").clicked() {
                            self.select_all();
                            ui.close_menu();
                        }
                        ui.separator();
                        let p = self.first_selected().unwrap_or_else(|| self.current_dir());
                        if ui.button("Copier le chemin").clicked() {
                            actions.push(Action::CopyPath(p.clone()));
                            ui.close_menu();
                        }
                        let selected = self.selected_entries();
                        let can_rename = selected.len() == 1;
                        let target = selected.first().map(|e| e.path.clone());
                        if ui
                            .add_enabled(can_rename, egui::Button::new("Renommer              F2"))
                            .clicked()
                        {
                            if let Some(t) = target.clone() {
                                actions.push(Action::Rename(t));
                            }
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(!selected.is_empty(), egui::Button::new("Mettre à la corbeille     Suppr"))
                            .clicked()
                        {
                            actions.push(Action::Trash(
                                selected.iter().map(|e| e.path.clone()).collect(),
                            ));
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(!selected.is_empty(), egui::Button::new("Supprimer définitivement   Maj+Suppr"))
                            .clicked()
                        {
                            actions.push(Action::Delete(
                                selected.iter().map(|e| e.path.clone()).collect(),
                            ));
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Affichage", |ui| {
                        let mut view = self.tabs[self.active].view;
                        ui.label(RichText::new("Mode d'affichage").size(11.0).color(crate::ui::theme::p().dim));
                        ui.selectable_value(&mut view, ViewMode::Details, "Détails");
                        ui.selectable_value(&mut view, ViewMode::Compact, "Compact");
                        ui.selectable_value(&mut view, ViewMode::Grid, "Grille d'icônes");
                        if self.tabs[self.active].view != view {
                            self.tabs[self.active].view = view;
                            self.cfg.view_mode = view.as_str().into();
                            self.dirty = true;
                        }
                        ui.separator();
                        let mut preview = self.cfg.show_preview;
                        if ui.checkbox(&mut preview, "Panneau d'aperçu").changed() {
                            self.cfg.show_preview = preview;
                            self.dirty = true;
                        }
                        let mut folders_first = self.cfg.folders_first;
                        if ui.checkbox(&mut folders_first, "Dossiers en premier").changed() {
                            self.cfg.folders_first = folders_first;
                            self.dirty = true;
                        }
                        let mut hidden = self.cfg.show_hidden;
                        if ui.checkbox(&mut hidden, "Fichiers cachés").changed() {
                            self.cfg.show_hidden = hidden;
                            self.dirty = true;
                            let i = self.active;
                            self.reload_tab(i);
                        }
                    });

                    ui.menu_button("Agent IA", |ui| {
                        let p = self.current_dir();
                        if ui.button("Trier ce dossier maintenant").clicked() {
                            actions.push(Action::SortAi(p.clone()));
                            ui.close_menu();
                        }
                        let journal = config::data_dir().join("last_sort.json");
                        if ui
                            .add_enabled(journal.exists(), egui::Button::new("Annuler le dernier tri"))
                            .clicked()
                        {
                            actions.push(Action::UndoSort);
                            ui.close_menu();
                        }
                        ui.separator();
                        let mut auto = self.cfg.auto_watch;
                        if ui.checkbox(&mut auto, "Tri automatique").changed() {
                            actions.push(Action::SetAuto(p.clone(), auto));
                        }
                        if let Some(folder) = self.cfg.auto_folder.clone() {
                            ui.label(
                                RichText::new(format!("Surveille : {}", elide(&folder.display().to_string(), 38)))
                                    .size(10.5)
                                    .color(crate::ui::theme::p().dim),
                            );
                        }
                        ui.label(
                            RichText::new(format!("Déclenchement : {} nouveaux fichiers", self.cfg.auto_threshold))
                                .size(10.5)
                                .color(crate::ui::theme::p().dim),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Analyse périodique : toutes les {} min{}",
                                self.cfg.auto_interval_mins,
                                if self.cfg.auto_apply { " (application automatique)" } else { " (avec confirmation)" }
                            ))
                            .size(10.5)
                            .color(crate::ui::theme::p().dim),
                        );
                        ui.separator();
                        if ui.button("WhyCode — chat et fichiers…").clicked() {
                            self.open_whycode();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Paramètres de l'agent…").clicked() {
                            self.settings_open = true;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Aide", |ui| {
                        if ui.button("Raccourcis clavier").clicked() {
                            self.show_shortcuts = true;
                            ui.close_menu();
                        }
                        if ui.button("À propos de whyfiles").clicked() {
                            self.about_open = true;
                            ui.close_menu();
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("⚙").size(15.0))
                                    .frame(false)
                                    .min_size(Vec2::splat(24.0)),
                            )
                            .on_hover_text("Paramètres")
                            .clicked()
                        {
                            self.settings_open = true;
                        }
                        let selected: Vec<PathBuf> = self
                            .selected_entries()
                            .into_iter()
                            .map(|e| e.path)
                            .collect();
                        if ui
                            .add_enabled(
                                !selected.is_empty(),
                                egui::Button::new(RichText::new("🗑").size(14.0))
                                    .frame(false)
                                    .min_size(Vec2::splat(24.0)),
                            )
                            .on_hover_text("Envoyer à la corbeille (Suppr)")
                            .clicked()
                        {
                            actions.push(Action::Trash(selected));
                        }
                        let (label, color) = if self.cfg.auto_watch {
                            ("● Tri auto", crate::ui::theme::p().green)
                        } else {
                            ("Tri auto", crate::ui::theme::p().dim)
                        };
                        ui.label(RichText::new(label).size(11.0).color(color));
                        if self.busy.is_some() {
                            ui.add(egui::Spinner::new().size(12.0));
                        }
                        if let Some(w) = &mut self.whycode {
                            if w.busy {
                                let step = w.current_step;
                                let text = if step > 0 {
                                    format!("WhyCode · agent en cours… · étape {step}")
                                } else {
                                    "WhyCode · agent en cours…".to_string()
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(text)
                                                .size(10.5)
                                                .color(crate::ui::theme::p().accent),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("Afficher WhyCode")
                                    .clicked()
                                {
                                    w.minimized = false;
                                    self.whycode_open = true;
                                }
                                ui.add(egui::Spinner::new().size(11.0));
                            } else if w.minimized {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("WhyCode")
                                                .size(10.5)
                                                .color(crate::ui::theme::p().dim),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    w.minimized = false;
                                    self.whycode_open = true;
                                }
                            }
                        }
                    });
                });
            });
    }

    // -----------------------------------------------------------------------
    // Barre d'outils : navigation + fil d'Ariane + recherche
    // -----------------------------------------------------------------------
    pub fn draw_toolbar(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::none()
                    .fill(crate::ui::theme::p().panel)
                    .inner_margin(egui::Margin::symmetric(10.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (can_back, can_fwd) = {
                        let t = &self.tabs[self.active];
                        (t.hist_pos > 0, t.hist_pos + 1 < t.history.len())
                    };
                    if nav_btn(ui, "←", can_back, "Précédent (Alt+←)").clicked() {
                        let i = self.active;
                        self.history_tab(i, -1);
                    }
                    if nav_btn(ui, "→", can_fwd, "Suivant (Alt+→)").clicked() {
                        let i = self.active;
                        self.history_tab(i, 1);
                    }
                    let has_parent = self.current_dir().parent().is_some();
                    if nav_btn(ui, "↑", has_parent, "Dossier parent (Retour arrière)").clicked() {
                        self.go_up();
                    }
                    if nav_btn(ui, "↻", true, "Actualiser (F5)").clicked() {
                        actions.push(Action::Refresh);
                    }
                    ui.add_space(2.0);
                    ui.separator();

                    let crumb_w = (ui.available_width() - 352.0).max(170.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(crumb_w, 26.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_max_width(crumb_w);
                            self.breadcrumb(ui, crumb_w, actions);
                        },
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.busy.is_some() {
                            ui.add(egui::Spinner::new().size(14.0));
                            ui.label(RichText::new("Analyse…").size(11.5).color(crate::ui::theme::p().dim));
                        } else {
                            let folder = self.current_dir();
                            if ui
                                .add(accent_button("✦  Trier avec l'IA"))
                                .on_hover_text("L'agent analyse le dossier puis te propose un rangement")
                                .clicked()
                            {
                                actions.push(Action::SortAi(folder));
                            }
                        }

                        if let Some(info) = &self.update.info {
                            let label = format!("Mise à jour {}", info.version);
                            if ui
                                .button(
                                    RichText::new(label)
                                        .size(11.0)
                                        .color(crate::ui::theme::p().green),
                                )
                                .on_hover_text("Ouvrir Paramètres → Mises à jour")
                                .clicked()
                            {
                                self.settings_open = true;
                            }
                        }

                        let search = egui::TextEdit::singleline(&mut self.tabs[self.active].filter)
                            .hint_text("Rechercher…")
                            .desired_width(168.0);
                        let resp = ui.add(search);
                        if self.filter_focus {
                            resp.request_focus();
                            self.filter_focus = false;
                        }

                        ui.menu_button("Vue", |ui| {
                            let mut view = self.tabs[self.active].view;
                            ui.selectable_value(&mut view, ViewMode::Details, "Détails");
                            ui.selectable_value(&mut view, ViewMode::Compact, "Compact");
                            ui.selectable_value(&mut view, ViewMode::Grid, "Grille");
                            if self.tabs[self.active].view != view {
                                self.tabs[self.active].view = view;
                                self.cfg.view_mode = view.as_str().into();
                                self.dirty = true;
                            }
                        });
                    });
                });
            });
    }

    fn breadcrumb(&mut self, ui: &mut Ui, width: f32, actions: &mut Vec<Action>) {
        if self.path_edit.is_some() {
            let mut buf = self.path_edit.clone().unwrap_or_default();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut buf)
                    .desired_width((width - 64.0).max(80.0))
                    .hint_text("Chemin du dossier…"),
            );
            if self.path_edit_focus {
                resp.request_focus();
                self.path_edit_focus = false;
            }
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let clicked = ui.button("Aller").clicked();
            if enter || clicked {
                actions.push(Action::Navigate(PathBuf::from(buf.trim().to_string())));
                self.path_edit = None;
            } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.path_edit = None;
            } else {
                self.path_edit = Some(buf);
            }
            return;
        }

        let current = self.current_dir();
        let all = crumbs(&current);
        let shown: Vec<(String, PathBuf)> = if all.len() > 6 {
            let mut v = vec![all[0].clone(), ("…".to_string(), current.clone())];
            v.extend(all[all.len() - 4..].iter().cloned());
            v
        } else {
            all
        };
        for (i, (label, path)) in shown.iter().enumerate() {
            if i > 0 {
                ui.label(RichText::new("›").size(12.0).color(crate::ui::theme::p().dim));
            }
            let active = path == &current;
            let text = RichText::new(elide(label, 22))
                .size(12.5)
                .color(if active { crate::ui::theme::p().text } else { crate::ui::theme::p().dim });
            let resp = ui
                .add(
                    egui::Button::new(text)
                        .frame(false)
                        .rounding(4.0)
                        .min_size(Vec2::new(0.0, 22.0)),
                )
                .on_hover_text(path.display().to_string());
            self.drop_hover(&resp, path, ui);
            if resp.clicked() {
                actions.push(Action::Navigate(path.clone()));
            }
        }
        ui.add_space(2.0);
        if ui
            .add(egui::Button::new(RichText::new("✎").size(12.0).color(crate::ui::theme::p().dim)).frame(false))
            .on_hover_text("Saisir un chemin (Ctrl+L)")
            .clicked()
        {
            self.path_edit = Some(current.to_string_lossy().to_string());
            self.path_edit_focus = true;
        }
    }

    // -----------------------------------------------------------------------
    // Barre laterale
    // -----------------------------------------------------------------------
    pub fn draw_sidebar(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(200.0)
            .frame(
                egui::Frame::none()
                    .fill(crate::ui::theme::p().sidebar)
                    .inner_margin(egui::Margin::symmetric(8.0, 10.0)),
            )
            .show(ctx, |ui| {
                section_label(ui, "EMPLACEMENTS");
                let current = self.current_dir();
                for (name, path) in self.places.clone() {
                    let resp = sidebar_item(ui, name, path == current, &path.display().to_string());
                    self.drop_hover(&resp, &path, ui);
                    if resp.clicked() {
                        actions.push(Action::Navigate(path));
                    }
                }

                ui.add_space(8.0);
                section_label(ui, "PÉRIPHÉRIQUES");
                for drive in self.drives.clone() {
                    let label = drive.display().to_string();
                    let resp = sidebar_item(ui, &format!("▣  {label}"), drive == current, &label);
                    self.drop_hover(&resp, &drive, ui);
                    if resp.clicked() {
                        actions.push(Action::Navigate(drive));
                    }
                }

                if !self.cfg.pinned.is_empty() {
                    ui.add_space(8.0);
                    section_label(ui, "ÉPINGLÉS");
                    for path in self.cfg.pinned.clone() {
                        let name = fsutil::title_for_path(&path);
                        let resp = sidebar_item(ui, &format!("★  {name}"), path == current, &path.display().to_string());
                        self.drop_hover(&resp, &path, ui);
                        if resp.clicked() {
                            actions.push(Action::Navigate(path.clone()));
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Ouvrir dans un nouvel onglet").clicked() {
                                actions.push(Action::NewTabAt(path.clone()));
                                ui.close_menu();
                            }
                            if ui.button("Retirer des épinglés").clicked() {
                                actions.push(Action::Unpin(path.clone()));
                                ui.close_menu();
                            }
                        });
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("whyfiles 1.0 · explorateur + IA")
                            .size(9.5)
                            .color(crate::ui::theme::p().dim),
                    );
                    ui.add_space(6.0);
                    egui::Frame::none()
                        .fill(crate::ui::theme::p().panel)
                        .rounding(6.0)
                        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (txt, color) = if self.cfg.auto_watch {
                                    ("● Tri auto actif", crate::ui::theme::p().green)
                                } else {
                                    ("○ Tri auto inactif", crate::ui::theme::p().dim)
                                };
                                ui.label(RichText::new(txt).size(11.0).color(color));
                            });
                            if let Some(f) = &self.cfg.auto_folder {
                                ui.label(
                                    RichText::new(elide(&f.display().to_string(), 30))
                                        .size(9.5)
                                        .color(crate::ui::theme::p().dim),
                                );
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Configurer").size(10.5))
                                        .frame(false),
                                )
                                .clicked()
                            {
                                self.settings_open = true;
                            }
                        });
                });
            });
    }

    // -----------------------------------------------------------------------
    // Panneau d'apercu
    // -----------------------------------------------------------------------
    pub fn draw_preview(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if !self.cfg.show_preview {
            return;
        }
        egui::SidePanel::right("preview")
            .resizable(true)
            .default_width(290.0)
            .min_width(238.0)
            .max_width(460.0)
            .frame(
                egui::Frame::none()
                    .fill(crate::ui::theme::p().sidebar)
                    .inner_margin(egui::Margin::symmetric(12.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("APERÇU").size(10.0).strong().color(crate::ui::theme::p().dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("×").size(14.0)).frame(false))
                            .on_hover_text("Fermer le panneau")
                            .clicked()
                        {
                            actions.push(Action::TogglePreview);
                        }
                    });
                });
                ui.add_space(4.0);
                ui.separator();

                let selected = self.selected_entries();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if selected.is_empty() {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(
                                    "Sélectionne un fichier pour voir ses détails et un aperçu de son contenu.",
                                )
                                .size(12.0)
                                .color(crate::ui::theme::p().dim),
                            );
                            if let Some(summary) = &self.last_sort_summary {
                                ui.add_space(14.0);
                                ui.label(RichText::new("DERNIER TRI").size(9.5).color(crate::ui::theme::p().dim).strong());
                                ui.label(RichText::new(summary).size(11.5).color(crate::ui::theme::p().text));
                            }
                            ui.add_space(14.0);
                            ui.label(RichText::new("TRI AUTOMATIQUE").size(9.5).color(crate::ui::theme::p().dim).strong());
                            let msg = if self.cfg.auto_watch {
                                format!(
                                    "Actif. whyfiles surveille {} et range dès {} nouveaux fichiers.",
                                    self.cfg
                                        .auto_folder
                                        .as_ref()
                                        .map(|p| elide(&p.display().to_string(), 34))
                                        .unwrap_or_else(|| "le dossier courant".into()),
                                    self.cfg.auto_threshold
                                )
                            } else {
                                "Inactif. Active-le dans le menu Agent IA ou les paramètres.".to_string()
                            };
                            ui.label(RichText::new(msg).size(11.5).color(crate::ui::theme::p().dim));
                            return;
                        }

                        if selected.len() > 1 {
                            let total: u64 = selected.iter().map(|e| e.size).sum();
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!("{} éléments sélectionnés", selected.len()))
                                    .strong()
                                    .size(13.5),
                            );
                            ui.label(
                                RichText::new(fsutil::human_size(total))
                                    .size(11.5)
                                    .color(crate::ui::theme::p().dim),
                            );
                            ui.separator();
                            for e in selected.iter().take(10) {
                                ui.label(RichText::new(elide(&e.name, 30)).size(11.5));
                            }
                            return;
                        }

                        let e = &selected[0];
                        let (r, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 58.0),
                            Sense::hover(),
                        );
                        paint_entry_icon(
                            ui.painter(),
                            Rect::from_min_size(r.min + Vec2::new(2.0, 3.0), Vec2::new(50.0, 50.0)),
                            e,
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(RichText::new(&e.name).strong().size(13.5)).wrap(),
                        );
                        ui.add_space(4.0);

                        egui::Grid::new("preview-meta")
                            .num_columns(2)
                            .spacing([10.0, 4.0])
                            .show(ui, |ui| {
                                meta_row(ui, "Type", &e.type_label());
                                meta_row(
                                    ui,
                                    "Taille",
                                    &if e.is_dir {
                                        "—".to_string()
                                    } else {
                                        fsutil::human_size(e.size)
                                    },
                                );
                                meta_row(ui, "Modifié", &fsutil::format_time(e.modified));
                                if let Some(ext) = e.path.extension() {
                                    meta_row(ui, "Extension", &ext.to_string_lossy().to_lowercase());
                                }
                                meta_row(
                                    ui,
                                    "Emplacement",
                                    &elide(
                                        &e.path
                                            .parent()
                                            .map(|p| p.display().to_string())
                                            .unwrap_or_default(),
                                        34,
                                    ),
                                );
                            });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("Ouvrir").clicked() {
                                actions.push(Action::Open(e.path.clone()));
                            }
                            if ui.button("Copier le chemin").clicked() {
                                actions.push(Action::CopyPath(e.path.clone()));
                            }
                        });

                        if !e.is_dir && fsutil::is_text_ext(&e.ext) && e.size < 2_000_000 {
                            let stale = self
                                .preview_cache
                                .as_ref()
                                .map(|c| c.path != e.path || c.modified != e.modified)
                                .unwrap_or(true);
                            if stale {
                                let text = std::fs::read(&e.path)
                                    .map(|b| {
                                        String::from_utf8_lossy(&b)
                                            .chars()
                                            .take(6000)
                                            .collect::<String>()
                                    })
                                    .unwrap_or_default();
                                self.preview_cache = Some(PreviewCache {
                                    path: e.path.clone(),
                                    modified: e.modified,
                                    text,
                                });
                            }
                            if let Some(cache) = &self.preview_cache {
                                if !cache.text.trim().is_empty() {
                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.label(
                                        RichText::new("CONTENU").size(9.5).color(crate::ui::theme::p().dim).strong(),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&cache.text).monospace().size(10.5),
                                        )
                                        .wrap(),
                                    );
                                }
                            }
                        }
                    });
            });
    }

    // -----------------------------------------------------------------------
    // Barre d'etat
    // -----------------------------------------------------------------------
    pub fn draw_status(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::none()
                    .fill(crate::ui::theme::p().header)
                    .inner_margin(egui::Margin::symmetric(10.0, 3.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (total, sel_count) = {
                        let t = &self.tabs[self.active];
                        (t.entries.len(), t.selection.len())
                    };
                    let sel_size: u64 = self.selected_entries().iter().map(|e| e.size).sum();
                    ui.label(
                        RichText::new(format!("{total} élément{}", if total > 1 { "s" } else { "" }))
                            .size(10.5)
                            .color(crate::ui::theme::p().dim),
                    );
                    if sel_count > 0 {
                        ui.label(
                            RichText::new(format!(
                                "· {sel_count} sélectionné{} · {}",
                                if sel_count > 1 { "s" } else { "" },
                                fsutil::human_size(sel_size)
                            ))
                            .size(10.5)
                            .color(crate::ui::theme::p().accent),
                        );
                    }
                    if let Some(summary) = &self.last_sort_summary {
                        ui.label(RichText::new("·").size(10.5).color(crate::ui::theme::p().dim));
                        ui.label(RichText::new(summary).size(10.5).color(crate::ui::theme::p().dim));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let model = self
                            .cfg
                            .model
                            .split('/')
                            .last()
                            .unwrap_or("—")
                            .to_string();
                        if self.cfg.api_key.trim().is_empty() {
                            ui.label(
                                RichText::new("● Clé API manquante")
                                    .size(10.5)
                                    .color(crate::ui::theme::p().amber),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!("IA · {model}"))
                                    .size(10.5)
                                    .color(crate::ui::theme::p().dim),
                            );
                        }
                        ui.label(RichText::new("·").size(10.5).color(crate::ui::theme::p().dim));
                        let (txt, color) = if self.cfg.auto_watch {
                            ("tri auto actif", crate::ui::theme::p().green)
                        } else {
                            ("tri auto inactif", crate::ui::theme::p().dim)
                        };
                        ui.label(RichText::new(txt).size(10.5).color(color));
                    });
                });
            });
    }

    // -----------------------------------------------------------------------
    // Vue centrale
    // -----------------------------------------------------------------------
    pub fn draw_central(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(crate::ui::theme::p().bg))
            .show(ctx, |ui| {
                self.draw_tab_bar(ui, actions);
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.cursor().top(),
                    Stroke::new(1.0, crate::ui::theme::p().border),
                );

                if let Some(err) = self.tabs[self.active].error.clone() {
                    ui.add_space(48.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Impossible d'ouvrir ce dossier")
                                .strong()
                                .size(14.0),
                        );
                        ui.label(RichText::new(err).size(11.5).color(crate::ui::theme::p().red));
                        ui.add_space(8.0);
                        if ui.button("Réessayer").clicked() {
                            actions.push(Action::Refresh);
                        }
                    });
                    return;
                }

                let visible = self.visible_entries();
                if visible.is_empty() {
                    ui.add_space(60.0);
                    ui.vertical_centered(|ui| {
                        let empty = self.tabs[self.active].entries.is_empty();
                        ui.label(
                            RichText::new(if empty {
                                "Ce dossier est vide"
                            } else {
                                "Aucun résultat pour ce filtre"
                            })
                            .size(14.0)
                            .color(crate::ui::theme::p().dim),
                        );
                        if !empty {
                            ui.add_space(6.0);
                            if ui.button("Effacer la recherche").clicked() {
                                self.tabs[self.active].filter.clear();
                            }
                        }
                    });
                    return;
                }

                let view = self.tabs[self.active].view;
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width = ui.available_width().max(300.0);
                        let i = self.active;
                        let bg = ui.interact(
                            ui.max_rect(),
                            Id::new(("central-bg", i)),
                            Sense::click_and_drag(),
                        );
                        let mods = ui.input(|inp| inp.modifiers);
                        if bg.drag_started() {
                            self.rubber_start = ui.input(|inp| inp.pointer.interact_pos());
                            self.rubber_additive = mods.ctrl || mods.command || mods.shift;
                            if !self.rubber_additive {
                                self.tabs[i].selection.clear();
                            }
                        } else if bg.clicked() && !mods.ctrl && !mods.command && !mods.shift {
                            self.tabs[i].selection.clear();
                        }
                        // Maj + glisser démarre une sélection rectangulaire même
                        // au-dessus d'une ligne, sans lancer le glisser-déposer.
                        if mods.shift && ui.input(|inp| inp.pointer.primary_pressed()) {
                            if let Some(pos) = ui.input(|inp| inp.pointer.interact_pos()) {
                                self.rubber_start = Some(pos);
                                self.rubber_additive = true;
                            }
                        }
                        let rects = match view {
                            ViewMode::Details => {
                                self.draw_details(ui, width, &visible, actions)
                            }
                            ViewMode::Compact => {
                                self.draw_compact(ui, width, &visible, actions)
                            }
                            ViewMode::Grid => self.draw_grid(ui, width, &visible, actions),
                        };
                        if let Some(start) = self.rubber_start {
                            if let Some(cur) = ui.input(|inp| inp.pointer.interact_pos()) {
                                let band = Rect::from_two_pos(start, cur);
                                ui.painter().rect_filled(
                                    band,
                                    1.0,
                                    Color32::from_rgba_unmultiplied(61, 174, 233, 28),
                                );
                                ui.painter().rect_stroke(
                                    band,
                                    1.0,
                                    Stroke::new(1.0, crate::ui::theme::p().accent),
                                );
                                if ui.input(|inp| inp.pointer.primary_down()) {
                                    let additive = self.rubber_additive;
                                    let sel = &mut self.tabs[i].selection;
                                    if !additive {
                                        sel.clear();
                                    }
                                    for (p, r) in &rects {
                                        if band.intersects(*r) {
                                            sel.insert(p.clone());
                                        }
                                    }
                                }
                            }
                            if !ui.input(|inp| inp.pointer.primary_down()) {
                                self.rubber_start = None;
                            }
                        }
                    });
            });
    }

    fn draw_tab_bar(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        egui::Frame::none()
            .fill(crate::ui::theme::p().panel)
            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut close_req: Option<usize> = None;
                    for i in 0..self.tabs.len() {
                        let title = fsutil::title_for_path(&self.tabs[i].path);
                        let active = i == self.active;
                        let btn = egui::Button::new(
                            RichText::new(format!("{}  {}", if active { "●" } else { "○" }, elide(&title, 20)))
                                .size(12.5)
                                .color(if active { crate::ui::theme::p().text } else { crate::ui::theme::p().dim }),
                        )
                        .fill(if active { crate::ui::theme::p().bg } else { Color32::TRANSPARENT })
                        .frame(false)
                        .rounding(5.0)
                        .min_size(Vec2::new(0.0, 23.0));
                        let resp = ui
                            .add(btn)
                            .on_hover_text(self.tabs[i].path.display().to_string());
                        if resp.clicked() {
                            self.active = i;
                        }
                        if resp.middle_clicked() {
                            close_req = Some(i);
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Fermer").clicked() {
                                close_req = Some(i);
                                ui.close_menu();
                            }
                        });
                        if active {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×").size(13.0).color(crate::ui::theme::p().dim),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Fermer l'onglet (Ctrl+W)")
                                .clicked()
                            {
                                close_req = Some(i);
                            }
                        }
                    }
                    if ui
                        .add(egui::Button::new(RichText::new("+").size(15.0)).frame(false))
                        .on_hover_text("Nouvel onglet (Ctrl+T)")
                        .clicked()
                    {
                        actions.push(Action::NewTab);
                    }
                    if let Some(i) = close_req {
                        actions.push(Action::CloseTab(i));
                    }
                });
            });
    }

    fn draw_details(
        &mut self,
        ui: &mut Ui,
        width: f32,
        visible: &[Entry],
        actions: &mut Vec<Action>,
    ) -> Vec<(PathBuf, Rect)> {
        let cols = table_cols(width);
        let i = self.active;
        let (sort_key, desc) = (self.tabs[i].sort, self.tabs[i].desc);
        let mut row_rects: Vec<(PathBuf, Rect)> = Vec::new();

        let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, 27.0), Sense::hover());
        let painter = ui.painter().clone();
        painter.rect_filled(hrect, 0.0, crate::ui::theme::p().header);
        painter.hline(
            hrect.x_range(),
            hrect.bottom() - 0.5,
            Stroke::new(1.0, crate::ui::theme::p().border),
        );

        let name_rect = Rect::from_min_max(
            egui::pos2(hrect.left(), hrect.top()),
            egui::pos2(hrect.left() + 40.0 + cols.name_width, hrect.bottom()),
        );
        let kind_rect = Rect::from_min_max(
            egui::pos2(hrect.left() + cols.kind_x, hrect.top()),
            egui::pos2(hrect.left() + cols.size_x, hrect.bottom()),
        );
        let size_rect = Rect::from_min_max(
            egui::pos2(hrect.left() + cols.size_x, hrect.top()),
            egui::pos2(
                hrect.left() + if cols.show_date { cols.date_x } else { width },
                hrect.bottom(),
            ),
        );
        let date_rect = Rect::from_min_max(
            egui::pos2(hrect.left() + cols.date_x, hrect.top()),
            egui::pos2(hrect.left() + width, hrect.bottom()),
        );

        let mut new_sort: Option<SortKey> = None;
        let mut draw_header = |label: &str,
                               key: SortKey,
                               rect: Rect,
                               align: Align2,
                               id: &'static str| {
            let resp = ui
                .interact(rect, Id::new(id), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                painter.rect_filled(
                    rect.shrink2(Vec2::new(2.0, 3.0)),
                    3.0,
                    crate::ui::theme::p().button_hover,
                );
            }
            let arrow = if sort_key == key {
                if desc {
                    " ↓"
                } else {
                    " ↑"
                }
            } else {
                ""
            };
            let x = if align == Align2::LEFT_CENTER {
                rect.left() + 10.0
            } else {
                rect.right() - 10.0
            };
            painter.text(
                egui::pos2(x, rect.center().y),
                align,
                format!("{label}{arrow}"),
                FontId::proportional(11.5),
                if sort_key == key { crate::ui::theme::p().text } else { crate::ui::theme::p().dim },
            );
            if resp.clicked() {
                new_sort = Some(key);
            }
        };

        draw_header("Nom", SortKey::Name, name_rect, Align2::LEFT_CENTER, "hdr-name");
        if cols.show_kind {
            draw_header("Type", SortKey::Kind, kind_rect, Align2::LEFT_CENTER, "hdr-kind");
        }
        draw_header("Taille", SortKey::Size, size_rect, Align2::RIGHT_CENTER, "hdr-size");
        if cols.show_date {
            draw_header(
                "Modifié",
                SortKey::Modified,
                date_rect,
                Align2::LEFT_CENTER,
                "hdr-date",
            );
        }
        if let Some(key) = new_sort {
            let t = &mut self.tabs[i];
            if t.sort == key {
                t.desc = !t.desc;
            } else {
                t.sort = key;
                t.desc = false;
            }
            self.cfg.sort_key = t.sort.as_str().into();
            self.cfg.sort_desc = t.desc;
            self.dirty = true;
        }

        let mods = ui.input(|inp| inp.modifiers);
        let anchor = self.tabs[i].anchor.clone();
        let mut new_anchor: Option<PathBuf> = None;
        let mut open_path: Option<PathBuf> = None;
        let mut drag_start: Option<PathBuf> = None;
        let row_h = 25.0;

        for (idx, e) in visible.iter().enumerate() {
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click_and_drag());
            let resp = resp.on_hover_text(e.name.clone());
            let selected = self.tabs[i].selection.contains(&e.path);
            row_rects.push((e.path.clone(), rect));

            if resp.clicked() {
                if mods.shift {
                    if let Some(a) = &anchor {
                        if let Some(a_idx) = visible.iter().position(|x| &x.path == a) {
                            let lo = a_idx.min(idx);
                            let hi = a_idx.max(idx);
                            self.tabs[i].selection.clear();
                            for v in &visible[lo..=hi] {
                                self.tabs[i].selection.insert(v.path.clone());
                            }
                        }
                    } else {
                        self.tabs[i].selection.clear();
                        self.tabs[i].selection.insert(e.path.clone());
                        new_anchor = Some(e.path.clone());
                    }
                } else if mods.ctrl || mods.command {
                    if selected {
                        self.tabs[i].selection.remove(&e.path);
                    } else {
                        self.tabs[i].selection.insert(e.path.clone());
                    }
                    new_anchor = Some(e.path.clone());
                } else {
                    self.tabs[i].selection.clear();
                    self.tabs[i].selection.insert(e.path.clone());
                    new_anchor = Some(e.path.clone());
                }
            }
            if resp.double_clicked() {
                open_path = Some(e.path.clone());
            }
            if resp.secondary_clicked() && !selected {
                self.tabs[i].selection.clear();
                self.tabs[i].selection.insert(e.path.clone());
                new_anchor = Some(e.path.clone());
            }
            if resp.drag_started() && !mods.shift {
                if !selected {
                    self.tabs[i].selection.clear();
                    self.tabs[i].selection.insert(e.path.clone());
                    new_anchor = Some(e.path.clone());
                }
                drag_start = Some(e.path.clone());
            }

            if ui.is_rect_visible(rect) {
                let p = ui.painter();
                if selected {
                    p.rect_filled(rect, 0.0, crate::ui::theme::p().sel);
                } else if resp.hovered() {
                    p.rect_filled(rect, 0.0, Color32::from_rgb(41, 46, 50));
                } else if idx % 2 == 1 {
                    p.rect_filled(rect, 0.0, crate::ui::theme::p().row_alt);
                }
                paint_entry_icon(
                    p,
                    Rect::from_min_size(rect.min + Vec2::new(7.0, 3.0), Vec2::splat(19.0)),
                    e,
                );
                let fg = if selected {
                    Color32::WHITE
                } else if e.hidden {
                    crate::ui::theme::p().dim
                } else {
                    crate::ui::theme::p().text
                };
                let name_clip = Rect::from_min_max(
                    egui::pos2(rect.left() + 33.0, rect.top()),
                    egui::pos2(rect.left() + 33.0 + cols.name_width, rect.bottom()),
                );
                p.with_clip_rect(name_clip).text(
                    egui::pos2(name_clip.left(), rect.center().y),
                    Align2::LEFT_CENTER,
                    &e.name,
                    FontId::proportional(13.0),
                    fg,
                );
                if cols.show_kind {
                    p.with_clip_rect(Rect::from_min_max(
                        egui::pos2(rect.left() + cols.kind_x + 4.0, rect.top()),
                        egui::pos2(rect.left() + cols.size_x - 4.0, rect.bottom()),
                    ))
                    .text(
                        egui::pos2(rect.left() + cols.kind_x + 4.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        e.type_label(),
                        FontId::proportional(11.5),
                        if selected { Color32::from_gray(230) } else { crate::ui::theme::p().dim },
                    );
                }
                if !e.is_dir {
                    p.with_clip_rect(Rect::from_min_max(
                        egui::pos2(rect.left() + cols.size_x, rect.top()),
                        egui::pos2(
                            rect.left() + if cols.show_date { cols.date_x } else { width } - 6.0,
                            rect.bottom(),
                        ),
                    ))
                    .text(
                        egui::pos2(
                            rect.left() + if cols.show_date { cols.date_x } else { width } - 10.0,
                            rect.center().y,
                        ),
                        Align2::RIGHT_CENTER,
                        fsutil::human_size(e.size),
                        FontId::proportional(11.5),
                        if selected { Color32::from_gray(230) } else { crate::ui::theme::p().dim },
                    );
                }
                if cols.show_date {
                    p.with_clip_rect(Rect::from_min_max(
                        egui::pos2(rect.left() + cols.date_x + 2.0, rect.top()),
                        egui::pos2(rect.left() + width - 4.0, rect.bottom()),
                    ))
                    .text(
                        egui::pos2(rect.left() + cols.date_x + 2.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        fsutil::format_time(e.modified),
                        FontId::proportional(11.5),
                        if selected { Color32::from_gray(230) } else { crate::ui::theme::p().dim },
                    );
                }
            }

            if e.is_dir {
                self.drop_hover(&resp, &e.path, ui);
            }

            resp.context_menu(|ui| {
                context_items(
                    ui,
                    e,
                    visible,
                    &self.tabs[i].selection,
                    self.cfg.pinned.contains(&e.path),
                    actions,
                )
            });
        }
        if let Some(p) = drag_start {
            self.begin_drag(&p, ui.ctx());
        }
        if let Some(a) = new_anchor {
            self.tabs[i].anchor = Some(a);
        }
        if let Some(p) = open_path {
            actions.push(Action::Open(p));
        }
        row_rects
    }

    fn draw_compact(
        &mut self,
        ui: &mut Ui,
        width: f32,
        visible: &[Entry],
        actions: &mut Vec<Action>,
    ) -> Vec<(PathBuf, Rect)> {
        let i = self.active;
        let mods = ui.input(|inp| inp.modifiers);
        let anchor = self.tabs[i].anchor.clone();
        let mut new_anchor: Option<PathBuf> = None;
        let mut open_path: Option<PathBuf> = None;
        let mut drag_start: Option<PathBuf> = None;
        let mut row_rects: Vec<(PathBuf, Rect)> = Vec::new();
        for (idx, e) in visible.iter().enumerate() {
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(width, 23.0), Sense::click_and_drag());
            let resp = resp.on_hover_text(e.name.clone());
            let selected = self.tabs[i].selection.contains(&e.path);
            row_rects.push((e.path.clone(), rect));
            if resp.clicked() {
                if mods.shift {
                    if let Some(a) = &anchor {
                        if let Some(a_idx) = visible.iter().position(|x| &x.path == a) {
                            let (lo, hi) = (a_idx.min(idx), a_idx.max(idx));
                            self.tabs[i].selection.clear();
                            for v in &visible[lo..=hi] {
                                self.tabs[i].selection.insert(v.path.clone());
                            }
                        }
                    } else {
                        self.tabs[i].selection.clear();
                        self.tabs[i].selection.insert(e.path.clone());
                        new_anchor = Some(e.path.clone());
                    }
                } else if mods.ctrl || mods.command {
                    if selected {
                        self.tabs[i].selection.remove(&e.path);
                    } else {
                        self.tabs[i].selection.insert(e.path.clone());
                    }
                    new_anchor = Some(e.path.clone());
                } else {
                    self.tabs[i].selection.clear();
                    self.tabs[i].selection.insert(e.path.clone());
                    new_anchor = Some(e.path.clone());
                }
            }
            if resp.double_clicked() {
                open_path = Some(e.path.clone());
            }
            if resp.secondary_clicked() && !selected {
                self.tabs[i].selection.clear();
                self.tabs[i].selection.insert(e.path.clone());
                new_anchor = Some(e.path.clone());
            }
            if resp.drag_started() && !mods.shift {
                if !selected {
                    self.tabs[i].selection.clear();
                    self.tabs[i].selection.insert(e.path.clone());
                    new_anchor = Some(e.path.clone());
                }
                drag_start = Some(e.path.clone());
            }
            if ui.is_rect_visible(rect) {
                let p = ui.painter();
                if selected {
                    p.rect_filled(rect, 0.0, crate::ui::theme::p().sel);
                } else if resp.hovered() {
                    p.rect_filled(rect, 0.0, Color32::from_rgb(41, 46, 50));
                } else if idx % 2 == 1 {
                    p.rect_filled(rect, 0.0, crate::ui::theme::p().row_alt);
                }
                paint_entry_icon(
                    p,
                    Rect::from_min_size(rect.min + Vec2::new(7.0, 2.0), Vec2::splat(17.0)),
                    e,
                );
                p.with_clip_rect(Rect::from_min_max(
                    egui::pos2(rect.left() + 32.0, rect.top()),
                    egui::pos2(rect.left() + width - 96.0, rect.bottom()),
                ))
                .text(
                    egui::pos2(rect.left() + 32.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &e.name,
                    FontId::proportional(12.5),
                    if selected { Color32::WHITE } else { crate::ui::theme::p().text },
                );
                if !e.is_dir {
                    p.text(
                        egui::pos2(rect.left() + width - 10.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        fsutil::human_size(e.size),
                        FontId::proportional(11.0),
                        crate::ui::theme::p().dim,
                    );
                }
            }
            if e.is_dir {
                self.drop_hover(&resp, &e.path, ui);
            }
            resp.context_menu(|ui| context_items(ui, e, visible, &self.tabs[i].selection, self.cfg.pinned.contains(&e.path), actions));
        }
        if let Some(p) = drag_start {
            self.begin_drag(&p, ui.ctx());
        }
        if let Some(a) = new_anchor {
            self.tabs[i].anchor = Some(a);
        }
        if let Some(p) = open_path {
            actions.push(Action::Open(p));
        }
        row_rects
    }

    fn draw_grid(
        &mut self,
        ui: &mut Ui,
        width: f32,
        visible: &[Entry],
        actions: &mut Vec<Action>,
    ) -> Vec<(PathBuf, Rect)> {
        let i = self.active;
        let card_w = 118.0;
        let gap = 10.0;
        let cols = (((width + gap) / (card_w + gap)).floor() as usize).max(1);
        let rows = visible.len().div_ceil(cols);
        let mut open_path: Option<PathBuf> = None;
        let mut drag_start: Option<PathBuf> = None;
        let mut row_rects: Vec<(PathBuf, Rect)> = Vec::new();
        let mods = ui.input(|inp| inp.modifiers);

        for r in 0..rows {
            let (row_rect, _) =
                ui.allocate_exact_size(Vec2::new(width, 100.0), Sense::hover());
            for c in 0..cols {
                let idx = r * cols + c;
                if idx >= visible.len() {
                    break;
                }
                let e = &visible[idx];
                let rect = Rect::from_min_size(
                    row_rect.min + Vec2::new(c as f32 * (card_w + gap), 0.0),
                    Vec2::new(card_w, 94.0),
                );
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                row_rects.push((e.path.clone(), rect));
                let resp = ui
                    .interact(rect, Id::new(("card", idx)), Sense::click_and_drag())
                    .on_hover_text(e.name.clone());
                let selected = self.tabs[i].selection.contains(&e.path);
                let p = ui.painter();
                if selected {
                    p.rect_filled(rect, 6.0, crate::ui::theme::p().sel);
                } else if resp.hovered() {
                    p.rect_filled(rect, 6.0, crate::ui::theme::p().button);
                }
                paint_entry_icon(
                    p,
                    Rect::from_min_size(
                        rect.center_top() + Vec2::new(-19.0, 10.0),
                        Vec2::splat(38.0),
                    ),
                    e,
                );
                p.with_clip_rect(Rect::from_min_max(
                    egui::pos2(rect.left() + 5.0, rect.top() + 58.0),
                    egui::pos2(rect.right() - 5.0, rect.top() + 76.0),
                ))
                .text(
                    egui::pos2(rect.center().x, rect.top() + 66.0),
                    Align2::CENTER_CENTER,
                    elide(&e.name, 17),
                    FontId::proportional(11.5),
                    if selected { Color32::WHITE } else { crate::ui::theme::p().text },
                );
                let sub = if e.is_dir {
                    "Dossier".to_string()
                } else {
                    fsutil::human_size(e.size)
                };
                p.text(
                    egui::pos2(rect.center().x, rect.top() + 81.0),
                    Align2::CENTER_CENTER,
                    sub,
                    FontId::proportional(10.0),
                    crate::ui::theme::p().dim,
                );

                if resp.clicked() {
                    let mods = ui.input(|inp| inp.modifiers);
                    if mods.ctrl || mods.command {
                        if selected {
                            self.tabs[i].selection.remove(&e.path);
                        } else {
                            self.tabs[i].selection.insert(e.path.clone());
                        }
                    } else {
                        self.tabs[i].selection.clear();
                        self.tabs[i].selection.insert(e.path.clone());
                        self.tabs[i].anchor = Some(e.path.clone());
                    }
                }
                if resp.double_clicked() {
                    open_path = Some(e.path.clone());
                }
                if resp.secondary_clicked() && !selected {
                    self.tabs[i].selection.clear();
                    self.tabs[i].selection.insert(e.path.clone());
                    self.tabs[i].anchor = Some(e.path.clone());
                }
                if resp.drag_started() && !mods.shift {
                    if !selected {
                        self.tabs[i].selection.clear();
                        self.tabs[i].selection.insert(e.path.clone());
                        self.tabs[i].anchor = Some(e.path.clone());
                    }
                    drag_start = Some(e.path.clone());
                }
                if e.is_dir {
                    self.drop_hover(&resp, &e.path, ui);
                }
                resp.context_menu(|ui| {
                    context_items(
                        ui,
                        e,
                        visible,
                        &self.tabs[i].selection,
                        self.cfg.pinned.contains(&e.path),
                        actions,
                    )
                });
            }
        }
        if let Some(p) = drag_start {
            self.begin_drag(&p, ui.ctx());
        }
        if let Some(p) = open_path {
            actions.push(Action::Open(p));
        }
        row_rects
    }
}

// ---------------------------------------------------------------------------
// Petits composants
// ---------------------------------------------------------------------------
fn nav_btn(ui: &mut Ui, label: &str, enabled: bool, tip: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).size(15.0))
            .frame(false)
            .min_size(Vec2::new(27.0, 24.0)),
    )
    .on_hover_text(tip)
}

fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(text).size(9.5).strong().color(crate::ui::theme::p().dim));
    ui.add_space(2.0);
}

fn sidebar_item(ui: &mut Ui, label: &str, active: bool, tip: &str) -> egui::Response {
    let w = ui.available_width();
    ui.add_sized(
        Vec2::new(w, 23.0),
        egui::SelectableLabel::new(active, RichText::new(label).size(12.5)),
    )
    .on_hover_text(tip)
}

fn meta_row(ui: &mut Ui, key: &str, value: &str) {
    ui.label(RichText::new(key).size(11.0).color(crate::ui::theme::p().dim));
    ui.label(RichText::new(value).size(11.0).color(crate::ui::theme::p().text));
    ui.end_row();
}

fn crumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut acc = PathBuf::new();
    for comp in path.components() {
        acc.push(comp.as_os_str());
        match comp {
            std::path::Component::Prefix(_) => {
                let s = acc.to_string_lossy().to_string();
                out.push((format!("{s}\\"), acc.clone()));
            }
            std::path::Component::RootDir | std::path::Component::CurDir => {}
            _ => {
                let label = acc
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| acc.to_string_lossy().to_string());
                out.push((label, acc.clone()));
            }
        }
    }
    if out.is_empty() {
        out.push((path.display().to_string(), path.to_path_buf()));
    }
    out
}

fn context_items(
    ui: &mut Ui,
    e: &Entry,
    visible: &[Entry],
    selection: &HashSet<PathBuf>,
    pinned: bool,
    actions: &mut Vec<Action>,
) {
    let targets: Vec<PathBuf> = if selection.contains(&e.path) {
        visible
            .iter()
            .filter(|v| selection.contains(&v.path))
            .map(|v| v.path.clone())
            .collect()
    } else {
        vec![e.path.clone()]
    };
    let single = targets.len() == 1;

    if ui.button("Ouvrir").clicked() {
        actions.push(Action::Open(e.path.clone()));
        ui.close_menu();
    }
    if e.is_dir && ui.button("Ouvrir dans un nouvel onglet").clicked() {
        actions.push(Action::NewTabAt(e.path.clone()));
        ui.close_menu();
    }
    if !e.is_dir && ui.button("Ouvrir avec…").clicked() {
        actions.push(Action::OpenWith(e.path.clone()));
        ui.close_menu();
    }
    if ui.button("Copier le chemin").clicked() {
        actions.push(Action::CopyPath(e.path.clone()));
        ui.close_menu();
    }
    if ui.button("Afficher dans l'explorateur Windows").clicked() {
        actions.push(Action::OpenExplorer(if e.is_dir {
            e.path.clone()
        } else {
            e.path.parent().unwrap_or(Path::new("C:\\")).to_path_buf()
        }));
        ui.close_menu();
    }
    if ui.button("Déplacer vers…").clicked() {
        actions.push(Action::MoveTo(targets.clone()));
        ui.close_menu();
    }
    if single && !e.is_dir && crate::archive::is_zip(&e.path) {
        let dest = crate::archive::default_dest(&e.path);
        let name = dest
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "archive".into());
        if ui.button(format!("Extraire dans « {name}/ »")).clicked() {
            actions.push(Action::Extract(e.path.clone()));
            ui.close_menu();
        }
    }
    if single {
        ui.separator();
        if ui.button("Renommer             F2").clicked() {
            actions.push(Action::Rename(e.path.clone()));
            ui.close_menu();
        }
        if e.is_dir && ui.button("Trier ce dossier avec l'IA").clicked() {
            actions.push(Action::SortAi(e.path.clone()));
            ui.close_menu();
        }
        if ui
            .button(if pinned {
                "Retirer des épinglés"
            } else {
                "Épingler dans la barre latérale"
            })
            .clicked()
        {
            actions.push(if pinned {
                Action::Unpin(e.path.clone())
            } else {
                Action::Pin(e.path.clone())
            });
            ui.close_menu();
        }
    }
    ui.separator();
    if ui
        .button(format!(
            "Mettre à la corbeille{}       Suppr",
            if targets.len() > 1 {
                format!(" ({} éléments)", targets.len())
            } else {
                String::new()
            }
        ))
        .clicked()
    {
        actions.push(Action::Trash(targets.clone()));
        ui.close_menu();
    }
    ui.style_mut().visuals.widgets.inactive.fg_stroke.color = crate::ui::theme::p().red;
    if ui.button("Supprimer définitivement   Maj+Suppr").clicked() {
        actions.push(Action::Delete(targets));
        ui.close_menu();
    }
    ui.style_mut().visuals.widgets.inactive.fg_stroke.color = crate::ui::theme::p().text;
}
