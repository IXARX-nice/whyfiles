use super::*;
use eframe::egui::{
    self, Align, Align2, Color32, Layout, RichText, Vec2,
};
use std::fs;
use std::sync::mpsc;

impl WhyFiles {
    // -----------------------------------------------------------------------
    // Fenetre de proposition de tri
    // -----------------------------------------------------------------------
    pub fn draw_plan(&mut self, ctx: &egui::Context) {
        if self.plan.is_none() {
            return;
        }
        let copy = !self.cfg.move_files;
        let mut apply = false;
        let mut cancel = false;

        {
            let plan = self.plan.as_mut().unwrap();
            egui::Window::new("Proposition de tri — agent IA")
                .collapsible(false)
                .resizable(true)
                .default_width(600.0)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} fichiers analysés", plan.total))
                                .strong()
                                .size(13.0),
                        );
                        ui.label(
                            RichText::new(format!("· modèle {}", plan.model))
                                .size(10.5)
                                .color(crate::ui::theme::p().dim),
                        );
                    });
                    if plan.untouched > 0 {
                        ui.label(
                            RichText::new(format!(
                                "{} fichiers resteront à la racine (inclassables selon l'IA)",
                                plan.untouched
                            ))
                            .size(10.5)
                            .color(crate::ui::theme::p().dim),
                        );
                    }
                    ui.add_space(6.0);
                    egui::Frame::none()
                        .fill(crate::ui::theme::p().bg)
                        .rounding(6.0)
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!("« {} »", plan.notification))
                                    .italics()
                                    .size(12.0)
                                    .color(crate::ui::theme::p().accent),
                            );
                        });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Décoche les dossiers que tu ne veux pas créer :")
                            .size(11.0)
                            .color(crate::ui::theme::p().dim),
                    );
                    ui.add_space(2.0);

                    let rename = "Renommer les fichiers";
                    let _ = rename;
                    egui::ScrollArea::vertical()
                        .max_height(330.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for group in &mut plan.groups {
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut group.enabled, "");
                                    ui.label(
                                        RichText::new(&group.folder).strong().size(12.5),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} fichier{}",
                                            group.files.len(),
                                            if group.files.len() > 1 { "s" } else { "" }
                                        ))
                                        .size(10.5)
                                        .color(crate::ui::theme::p().dim),
                                    );
                                    if group.existing {
                                        ui.label(
                                            RichText::new("dossier existant")
                                                .size(9.5)
                                                .color(crate::ui::theme::p().green),
                                        );
                                    }
                                });
                                for f in group.files.iter().take(6) {
                                    ui.label(
                                        RichText::new(format!("      {}", f.name))
                                            .size(10.5)
                                            .color(crate::ui::theme::p().dim),
                                    );
                                }
                                if group.files.len() > 6 {
                                    ui.label(
                                        RichText::new(format!(
                                            "      … et {} autres",
                                            group.files.len() - 6
                                        ))
                                        .size(10.5)
                                        .color(crate::ui::theme::p().dim),
                                    );
                                }
                                ui.add_space(5.0);
                            }
                        });

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} fichiers seront {} dans {} dossiers",
                                plan.enabled_moves(),
                                if copy { "copiés" } else { "déplacés" },
                                plan.groups.iter().filter(|g| g.enabled).count()
                            ))
                            .size(11.0)
                            .color(crate::ui::theme::p().dim),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(accent_button("Appliquer le tri")).clicked() {
                                apply = true;
                            }
                            if ui.button("Ignorer").clicked() {
                                cancel = true;
                            }
                        });
                    });
                });
        }

        if cancel {
            self.plan = None;
        }
        if apply {
            if let Some(plan) = self.plan.take() {
                if plan.enabled_moves() == 0 {
                    self.set_notice(
                        ctx,
                        "Rien à faire",
                        "Aucun dossier n'est coché : le dossier reste tel quel.",
                        true,
                    );
                    self.plan = Some(plan);
                } else {
                    self.apply_plan(ctx, plan, false);
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Parametres
    // -----------------------------------------------------------------------
    pub fn draw_settings(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Paramètres")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(580.0)
            .default_height(620.0)
            .show(ctx, |ui| {
                self.settings_ui(ui);
            });
        if !open {
            self.settings_open = false;
            self.dirty = true;
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(550.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Image::new(egui::load::SizedTexture::new(
                            self.logo.id(),
                            Vec2::splat(40.0),
                        ))
                        .rounding(8.0),
                    );
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Agent IA — NVIDIA NIM")
                                .strong()
                                .size(15.0)
                                .color(crate::ui::theme::p().accent),
                        );
                        ui.label(
                            RichText::new(
                                "whyfiles envoie les noms, tailles et types des fichiers au modèle choisi, qui propose un rangement.",
                            )
                            .size(10.5)
                            .color(crate::ui::theme::p().dim),
                        );
                    });
                });
                ui.add_space(6.0);
                ui.hyperlink_to(
                    "Obtenir une clé API sur build.nvidia.com ↗",
                    "https://build.nvidia.com",
                );
                ui.add_space(8.0);

                let mut key = self.cfg.api_key.clone();
                ui.horizontal(|ui| {
                    ui.label("Clé API NVIDIA");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if self.api_key_visible {
                                "Masquer"
                            } else {
                                "Afficher"
                            })
                            .clicked()
                        {
                            self.api_key_visible = !self.api_key_visible;
                        }
                    });
                });
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut key)
                        .password(!self.api_key_visible)
                        .desired_width(f32::INFINITY)
                        .hint_text("nvapi-…"),
                );
                if resp.changed() {
                    self.cfg.api_key = key;
                    changed = true;
                }
                ui.horizontal(|ui| {
                    if ui.button("Supprimer la clé").clicked() {
                        self.cfg.api_key.clear();
                        let _ = crate::secrets::clear();
                        changed = true;
                    }
                    ui.label(
                        RichText::new(
                            "Chiffrée avec DPAPI dans %APPDATA%\\whyfiles\\secrets.bin (compte Windows).",
                        )
                        .size(9.5)
                        .color(crate::ui::theme::p().dim),
                    );
                });

                ui.add_space(10.0);
                ui.label(RichText::new("Modèle").strong());
                let before = self.cfg.model.clone();
                egui::ComboBox::from_id_salt("model-combo")
                    .selected_text(self.cfg.model_label())
                    .width(360.0)
                    .show_ui(ui, |ui| {
                        for (id, label) in config::MODELS {
                            ui.selectable_value(&mut self.cfg.model, id.to_string(), *label);
                        }
                    });
                if self.cfg.model != before {
                    changed = true;
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("ID du modèle").size(10.5).color(crate::ui::theme::p().dim));
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Réinitialiser").size(9.5).color(crate::ui::theme::p().dim),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        self.cfg.model = config::DEFAULT_MODEL.to_string();
                        changed = true;
                    }
                });
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.cfg.model)
                        .desired_width(400.0)
                        .hint_text("ex. nvidia/nemotron-3.5-super-vl-120b-a12b"),
                );
                changed |= resp.changed();
                ui.label(
                    RichText::new(
                        "Liste vérifiée sur le catalogue NVIDIA NIM 2026. Les anciens modèles Llama 3.1/3.3 ne sont plus servis (erreur 404).",
                    )
                    .size(9.5)
                    .color(crate::ui::theme::p().dim),
                );

                egui::CollapsingHeader::new("Avancé — point d'accès de l'API")
                    .default_open(false)
                    .show(ui, |ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.cfg.base_url)
                                .desired_width(f32::INFINITY),
                        );
                        changed |= resp.changed();
                        if ui.button("Réinitialiser l'URL").clicked() {
                            self.cfg.base_url = config::DEFAULT_URL.to_string();
                            changed = true;
                        }
                    });

                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new("Options de tri").strong());
                changed |= ui
                    .checkbox(
                        &mut self.cfg.move_files,
                        "Déplacer les fichiers (sinon les copier)",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.cfg.include_snippets,
                        "Envoyer un court extrait des fichiers texte (meilleur classement)",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.cfg.notify,
                        "Activer les notifications Windows",
                    )
                    .changed();
                ui.indent("notif-detail", |ui| {
                    changed |= ui
                        .checkbox(
                            &mut self.cfg.notify_sort,
                            "Fin du tri (manuel ou automatique)",
                        )
                        .changed();
                    changed |= ui
                        .checkbox(
                            &mut self.cfg.notify_whycode,
                            "Fin de tâche ou erreur WhyCode",
                        )
                        .changed();
                    ui.label(
                        RichText::new(
                            "Aucune notification n'est envoyée quand whyfiles passe simplement en arrière-plan.",
                        )
                        .size(9.5)
                        .color(crate::ui::theme::p().dim),
                    );
                });
                ui.collapsing("Historique des notifications", |ui| {
                    if self.notification_log.is_empty() {
                        ui.label(
                            RichText::new("Aucune notification envoyée pendant cette session.")
                                .size(10.0)
                                .color(crate::ui::theme::p().dim),
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .max_height(120.0)
                            .show(ui, |ui| {
                                for line in &self.notification_log {
                                    ui.label(
                                        RichText::new(line)
                                            .size(9.5)
                                            .color(crate::ui::theme::p().dim),
                                    );
                                }
                            });
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let testing = self.test_rx.is_some();
                    if ui
                        .add_enabled(!testing, egui::Button::new("Tester la connexion"))
                        .clicked()
                    {
                        self.test_result = None;
                        let (tx, rx) = mpsc::channel();
                        self.test_rx = Some(rx);
                        ai::spawn_test(self.cfg.clone(), tx);
                    }
                    if testing {
                        ui.add(egui::Spinner::new().size(14.0));
                        ui.label(RichText::new("Appel du modèle…").size(10.5).color(crate::ui::theme::p().dim));
                    }
                });
                if let Some(res) = &self.test_result {
                    match res {
                        Ok(msg) => {
                            ui.label(
                                RichText::new(format!("✓ Connexion réussie — réponse : {msg}"))
                                    .size(10.5)
                                    .color(crate::ui::theme::p().green),
                            );
                        }
                        Err(err) => {
                            ui.label(RichText::new(format!("✗ {err}")).size(10.5).color(crate::ui::theme::p().red));
                        }
                    }
                }

                ui.add_space(12.0);
                ui.separator();
                ui.label(RichText::new("Tri automatique").strong());
                ui.label(
                    RichText::new(
                        "whyfiles analyse le dossier toutes les N minutes (10 min par défaut) et dès que le seuil de nouveaux fichiers est atteint. L'application peut rester en arrière-plan pour continuer à travailler.",
                    )
                    .size(10.5)
                    .color(crate::ui::theme::p().dim),
                );
                changed |= ui
                    .checkbox(
                        &mut self.cfg.auto_watch,
                        "Activer le tri automatique",
                    )
                    .changed();
                ui.horizontal(|ui| {
                    ui.label("Dossier surveillé");
                    let label = self
                        .cfg
                        .auto_folder
                        .as_ref()
                        .map(|p| elide(&p.display().to_string(), 38))
                        .unwrap_or_else(|| "(dossier courant)".to_string());
                    ui.label(RichText::new(label).size(10.5).color(crate::ui::theme::p().accent));
                });
                ui.horizontal(|ui| {
                    if ui.button("Choisir un dossier…").clicked() {
                        let mut dialog = rfd::FileDialog::new();
                        if let Some(start) = self.cfg.auto_folder.clone().or_else(|| Some(self.current_dir())) {
                            dialog = dialog.set_directory(start);
                        }
                        if let Some(dir) = dialog.pick_folder() {
                            self.cfg.auto_folder = Some(dir);
                            self.cfg.auto_watch = true;
                            self.auto_last_count = 0;
                            changed = true;
                        }
                    }
                    if ui.button("Dossier affiché").clicked() {
                        self.cfg.auto_folder = Some(self.current_dir());
                        self.cfg.auto_watch = true;
                        self.auto_last_count = 0;
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Seuil de déclenchement");
                    changed |= ui
                        .add(egui::Slider::new(&mut self.cfg.auto_threshold, 1..=50))
                        .changed();
                    ui.label(
                        RichText::new("nouveaux fichiers").size(10.5).color(crate::ui::theme::p().dim),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Analyse périodique");
                    changed |= ui
                        .add(egui::Slider::new(&mut self.cfg.auto_interval_mins, 1..=120))
                        .changed();
                    ui.label(RichText::new("minutes").size(10.5).color(crate::ui::theme::p().dim));
                });
                changed |= ui
                    .checkbox(
                        &mut self.cfg.auto_apply,
                        "Appliquer automatiquement, sans confirmation",
                    )
                    .changed();
                ui.label(
                    RichText::new(
                        "Décoche cette option pour recevoir une proposition à valider avant chaque rangement automatique.",
                    )
                    .size(9.5)
                    .color(crate::ui::theme::p().dim),
                );

                ui.add_space(12.0);
                ui.separator();
                ui.label(RichText::new("WhyCode — assistant de code").strong());
                ui.label(
                    RichText::new(
                        "Un chat pour créer ou modifier des fichiers dans un dossier de travail. L'IA peut joindre et lire les fichiers que tu lui donnes.",
                    )
                    .size(10.5)
                    .color(crate::ui::theme::p().dim),
                );
                ui.horizontal(|ui| {
                    ui.label("Dossier de travail");
                    let label = self
                        .cfg
                        .code_workspace
                        .as_ref()
                        .map(|p| elide(&p.display().to_string(), 42))
                        .unwrap_or_else(|| "(dossier affiché)".to_string());
                    ui.label(RichText::new(label).size(10.5).color(crate::ui::theme::p().accent));
                });
                ui.horizontal(|ui| {
                    if ui.button("Choisir un dossier…").clicked() {
                        let mut dialog = rfd::FileDialog::new();
                        if let Some(start) = self
                            .cfg
                            .code_workspace
                            .clone()
                            .or_else(|| Some(self.current_dir()))
                        {
                            dialog = dialog.set_directory(start);
                        }
                        if let Some(dir) = dialog.pick_folder() {
                            self.cfg.code_workspace = Some(dir.clone());
                            if let Some(w) = &mut self.whycode {
                                w.workspace = dir;
                            }
                            changed = true;
                        }
                    }
                    if ui.button("Ouvrir WhyCode").clicked() {
                        self.open_whycode();
                    }
                });
                changed |= ui
                    .checkbox(
                        &mut self.cfg.code_auto_apply,
                        "WhyCode applique les créations sans confirmation",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.cfg.code_show_thinking,
                        "Afficher la réflexion du modèle en direct",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.cfg.code_minimize_auto,
                        "Réduire WhyCode automatiquement pendant une tâche",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.cfg.code_allow_terminal,
                        "Autoriser l'outil terminal (chaque commande doit être validée)",
                    )
                    .changed();
                if let Some(w) = &mut self.whycode {
                    w.auto_apply = self.cfg.code_auto_apply;
                }

                ui.add_space(12.0);
                ui.separator();
                ui.label(RichText::new("Thème").strong());
                ui.label(
                    RichText::new(
                        "Mode clair, sombre ou suivi de Windows. « Personnalisé » permet d'éditer chaque couleur.",
                    )
                    .size(10.0)
                    .color(crate::ui::theme::p().dim),
                );
                ui.horizontal(|ui| {
                    let mode = self.cfg.theme_mode.clone();
                    if ui.selectable_label(mode == "light", "Clair").clicked() {
                        self.cfg.theme_mode = "light".into();
                        self.cfg.follow_system_theme = false;
                        if matches!(self.cfg.theme.as_str(), "breeze_dark" | "breeze_light" | "") {
                            self.cfg.theme = "breeze_light".into();
                        }
                        changed = true;
                    }
                    if ui.selectable_label(mode == "dark", "Sombre").clicked() {
                        self.cfg.theme_mode = "dark".into();
                        self.cfg.follow_system_theme = false;
                        if matches!(self.cfg.theme.as_str(), "breeze_dark" | "breeze_light" | "") {
                            self.cfg.theme = "breeze_dark".into();
                        }
                        changed = true;
                    }
                    if ui.selectable_label(mode == "system", "Système").clicked() {
                        self.cfg.theme_mode = "system".into();
                        self.cfg.follow_system_theme = true;
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    let current = crate::ui::theme::THEMES
                        .iter()
                        .find(|(id, _)| *id == self.cfg.theme)
                        .map(|(_, label)| *label)
                        .unwrap_or("Breeze sombre (par défaut)");
                    egui::ComboBox::from_id_salt("theme-picker")
                        .selected_text(current)
                        .width(280.0)
                        .show_ui(ui, |ui| {
                            for (id, label) in crate::ui::theme::THEMES {
                                if ui
                                    .selectable_label(self.cfg.theme == *id, *label)
                                    .clicked()
                                {
                                    self.cfg.theme = (*id).to_string();
                                    if *id == "custom" {
                                        self.cfg.theme_mode = "custom".into();
                                        self.cfg.follow_system_theme = false;
                                    } else {
                                        self.cfg.theme_mode = if crate::ui::theme::preset_is_light(id)
                                        {
                                            "light".into()
                                        } else {
                                            "dark".into()
                                        };
                                        self.cfg.follow_system_theme = false;
                                    }
                                    changed = true;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Accent");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.cfg.accent)
                            .desired_width(90.0)
                            .hint_text("#3DAEE9"),
                    );
                    changed |= resp.changed();
                    if ui.button("Couleur par défaut").clicked() {
                        self.cfg.accent.clear();
                        changed = true;
                    }
                    let p = crate::ui::theme::p();
                    let swatch = |ui: &mut egui::Ui, c: eframe::egui::Color32| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(22.0, 16.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, 3.0, c);
                    };
                    for c in [p.bg, p.panel, p.accent, p.accent_dark, p.text, p.green, p.red, p.amber] {
                        swatch(ui, c);
                    }
                });
                ui.label(
                    RichText::new("Format : #RRGGBB. Les couleurs sont enregistrées dans la configuration.")
                        .size(9.0)
                        .color(crate::ui::theme::p().dim),
                );

                if self.cfg.theme == "custom" {
                    let mut tc = self.cfg.theme_custom.clone();
                    egui::CollapsingHeader::new("Éditeur du thème personnalisé")
                        .default_open(true)
                        .show(ui, |ui| {
                            let mut field = |ui: &mut egui::Ui, label: &str, value: &mut String| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(label).size(10.5));
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(value)
                                            .desired_width(86.0)
                                            .hint_text("#RRGGBB"),
                                    );
                                    if resp.changed() {
                                        changed = true;
                                    }
                                });
                            };
                            field(ui, "Fond", &mut tc.bg);
                            field(ui, "Panneaux", &mut tc.panel);
                            field(ui, "En-tête", &mut tc.header);
                            field(ui, "Barre latérale", &mut tc.sidebar);
                            field(ui, "Lignes alternées", &mut tc.row_alt);
                            field(ui, "Bordures", &mut tc.border);
                            field(ui, "Texte", &mut tc.text);
                            field(ui, "Texte secondaire", &mut tc.dim);
                            field(ui, "Accent", &mut tc.accent);
                            field(ui, "Accent foncé", &mut tc.accent_dark);
                            field(ui, "Boutons", &mut tc.button);
                            field(ui, "Survol", &mut tc.button_hover);
                            field(ui, "Sélection", &mut tc.sel);
                            field(ui, "Succès", &mut tc.green);
                            field(ui, "Erreur", &mut tc.red);
                            field(ui, "Alerte", &mut tc.amber);
                            if ui.button("Réinitialiser le thème personnalisé").clicked() {
                                self.cfg.theme_custom = Default::default();
                                changed = true;
                            }
                        });
                    if tc != self.cfg.theme_custom {
                        self.cfg.theme_custom = tc;
                        changed = true;
                    }
                }

                ui.add_space(12.0);
                ui.separator();
                ui.label(RichText::new("Affichage").strong());
                changed |= ui
                    .checkbox(&mut self.cfg.show_preview, "Panneau d'aperçu")
                    .changed();
                changed |= ui
                    .checkbox(&mut self.cfg.folders_first, "Dossiers en premier")
                    .changed();
                let mut hidden = self.cfg.show_hidden;
                if ui.checkbox(&mut hidden, "Afficher les fichiers cachés").changed() {
                    self.cfg.show_hidden = hidden;
                    let i = self.active;
                    self.reload_tab(i);
                    changed = true;
                }
                changed |= ui
                    .checkbox(
                        &mut self.cfg.close_to_tray,
                        "Fermer dans la barre d'état (continuer en arrière-plan)",
                    )
                    .changed();
                ui.label(
                    RichText::new(
                        "Quand cette option est active, la croix masque la fenêtre : whyfiles continue le tri automatique et reste accessible par son icône près de l'horloge.",
                    )
                    .size(9.5)
                    .color(crate::ui::theme::p().dim),
                );

                ui.add_space(12.0);
                ui.separator();
                ui.label(RichText::new("Mises à jour").strong());
                changed |= ui
                    .checkbox(
                        &mut self.cfg.update_auto_check,
                        "Vérifier automatiquement au démarrage (une fois par 24 h)",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.cfg.notify_updates,
                        "Notifier quand une mise à jour est disponible",
                    )
                    .changed();
                ui.label(
                    RichText::new(format!(
                        "Version {} — {}. Dernière vérification : {}.",
                        crate::update::CURRENT_VERSION,
                        crate::update::install_kind().label(),
                        crate::update::last_check_label(&self.cfg)
                    ))
                    .size(10.0)
                    .color(crate::ui::theme::p().dim),
                );
                let checking = self.update.checking || self.update.rx.is_some();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!checking, egui::Button::new("Vérifier maintenant"))
                        .clicked()
                    {
                        self.start_update_check(ui.ctx());
                    }
                    if let Some(info) = self.update.info.clone() {
                        if self.update.downloaded.is_some() {
                            if ui.button("Installer et redémarrer").clicked() {
                                self.install_update(ui.ctx());
                            }
                        } else if self.update.progress.is_none() {
                            if ui.button("Télécharger la mise à jour").clicked() {
                                self.start_update_download(ui.ctx());
                            }
                        }
                        ui.hyperlink_to(
                            format!("Notes de la {}", info.tag),
                            info.html_url.clone(),
                        );
                    }
                    if checking {
                        ui.spinner();
                    }
                });
                if let Some((done, total)) = self.update.progress {
                    let frac = if total > 0 {
                        done as f32 / total as f32
                    } else {
                        0.0
                    };
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .desired_width(360.0)
                            .text(format!(
                                "{} / {} Ko",
                                done / 1024,
                                total / 1024
                            )),
                    );
                }
                if let Some(err) = &self.update.error {
                    ui.label(
                        RichText::new(err)
                            .size(10.0)
                            .color(crate::ui::theme::p().red),
                    );
                }
                if let Some(info) = &self.update.info {
                    ui.label(
                        RichText::new(format!(
                            "Version {} disponible ({} Ko, SHA-256 vérifié).",
                            info.version,
                            info.size / 1024
                        ))
                        .size(10.5)
                        .color(crate::ui::theme::p().green),
                    );
                    egui::CollapsingHeader::new("Notes de version")
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(crate::ui::elide(&info.notes, 4000))
                                    .size(10.0)
                                    .color(crate::ui::theme::p().dim),
                            );
                        });
                }

                ui.add_space(12.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Enregistrer maintenant").clicked() {
                        let _ = self.cfg.save();
                        self.dirty = false;
                        self.set_notice(
                            ui.ctx(),
                            "Paramètres enregistrés",
                            "La configuration de whyfiles a été sauvegardée.",
                            false,
                        );
                    }
                    ui.label(
                        RichText::new("Les changements sont aussi sauvegardés automatiquement.")
                            .size(9.5)
                            .color(crate::ui::theme::p().dim),
                    );
                });
            });

        if changed {
            self.dirty = true;
            super::setup_style(ui.ctx(), &self.cfg);
        }
    }

    // -----------------------------------------------------------------------
    // WhyCode
    // -----------------------------------------------------------------------
    pub fn draw_whycode(&mut self, ctx: &egui::Context) {
        if !self.whycode_open {
            return;
        }
        if self
            .whycode
            .as_ref()
            .map(|w| w.minimized)
            .unwrap_or(false)
        {
            return;
        }
        let mut open = true;
        let mut send = false;
        let mut apply = false;
        let mut clear = false;
        let mut choose_ws = false;
        let mut detach: Option<usize> = None;
        let mut attach: Vec<PathBuf> = Vec::new();

        {
            let Some(w) = self.whycode.as_mut() else {
                return;
            };
            egui::Window::new("WhyCode — assistant IA de fichiers")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_size([760.0, 640.0])
                .min_size([520.0, 420.0])
                .max_width(880.0)
                .show(ctx, |ui| {
                    // egui agrandit une fenêtre redimensionnable pour contenir son
                    // contenu. On borne donc la largeur disponible : les rangées
                    // passent à la ligne au lieu d'élargir la fenêtre.
                    ui.set_max_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Dossier de travail")
                                .size(10.5)
                                .color(crate::ui::theme::p().dim),
                        );
                        ui.label(
                            RichText::new(elide(&w.workspace.display().to_string(), 55))
                                .size(10.5)
                                .color(crate::ui::theme::p().accent),
                        );
                        if ui.button("Changer…").clicked() {
                            choose_ws = true;
                        }
                        if ui.button("Nouvelle conversation").clicked() {
                            clear = true;
                        }
                        if ui
                            .button("Réduire")
                            .on_hover_text("Masquer WhyCode : la pastille « agent en cours… » reste visible")
                            .clicked()
                        {
                            w.minimized = true;
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut w.auto_apply, "Appliquer sans confirmation");
                        ui.checkbox(&mut self.cfg.code_show_thinking, "Réflexion en direct");
                    });
                    ui.label(
                        RichText::new(
                            "Demande à l'IA de créer ou modifier des fichiers. Elle répond avec un plan que tu peux valider avant écriture.",
                        )
                        .size(9.5)
                        .color(crate::ui::theme::p().dim),
                    );
                    ui.add_space(6.0);

                    egui::Frame::none()
                        .fill(crate::ui::theme::p().bg)
                        .rounding(6.0)
                        .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            egui::ScrollArea::vertical()
                                .stick_to_bottom(true)
                                .max_height(260.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    if w.messages.is_empty() {
                                        ui.label(
                                            RichText::new(
                                                "Ex. « Crée une page index.html avec un titre et un fichier style.css assorti. »\nTu peux joindre des fichiers pour donner du contexte.",
                                            )
                                            .size(11.5)
                                            .color(crate::ui::theme::p().dim),
                                        );
                                    }
                                    for m in &w.messages {
                                        match m.role.as_str() {
                                            "step" => {
                                                ui.add_space(4.0);
                                                ui.separator();
                                                ui.label(
                                                    RichText::new(format!("— {} —", m.text))
                                                        .size(9.5)
                                                        .color(crate::ui::theme::p().dim),
                                                );
                                            }
                                            "reasoning" => {
                                                ui.label(
                                                    RichText::new("Réflexion")
                                                        .strong()
                                                        .size(9.5)
                                                        .color(crate::ui::theme::p().amber),
                                                );
                                                ui.label(
                                                    RichText::new(&m.text)
                                                        .size(10.5)
                                                        .italics()
                                                        .color(crate::ui::theme::p().dim),
                                                );
                                                ui.add_space(4.0);
                                            }
                                            "action" => {
                                                ui.label(
                                                    RichText::new(&m.text)
                                                        .monospace()
                                                        .size(10.5)
                                                        .color(crate::ui::theme::p().accent),
                                                );
                                            }
                                            "result_ok" => {
                                                ui.label(
                                                    RichText::new(&m.text)
                                                        .size(10.0)
                                                        .color(crate::ui::theme::p().green),
                                                );
                                            }
                                            "result_err" => {
                                                ui.label(
                                                    RichText::new(&m.text)
                                                        .size(10.0)
                                                        .color(crate::ui::theme::p().red),
                                                );
                                            }
                                            role => {
                                                let (who, color) = if role == "user" {
                                                    ("Toi", crate::ui::theme::p().accent)
                                                } else {
                                                    ("WhyCode", crate::ui::theme::p().green)
                                                };
                                                ui.label(
                                                    RichText::new(who)
                                                        .strong()
                                                        .size(10.5)
                                                        .color(color),
                                                );
                                                ui.label(
                                                    RichText::new(&m.text).size(11.5),
                                                );
                                                ui.add_space(6.0);
                                            }
                                        }
                                    }
                                    if !w.pending.is_empty() {
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(format!(
                                                "{} modification(s) en attente",
                                                w.pending.len()
                                            ))
                                            .strong()
                                            .size(11.0)
                                            .color(crate::ui::theme::p().amber),
                                        );
                                        for a in w.pending.iter().take(14) {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(format!(
                                                        "  {} · {}",
                                                        a.op, a.path
                                                    ))
                                                    .size(10.5)
                                                    .color(crate::ui::theme::p().dim),
                                                )
                                                .truncate(),
                                            );
                                        }
                                    }
                                });
                        });

                    if !w.pending.is_empty() {
                        ui.horizontal(|ui| {
                            if ui.add(accent_button("Appliquer les modifications")).clicked() {
                                apply = true;
                            }
                            if ui.button("Ignorer").clicked() {
                                w.pending.clear();
                            }
                        });
                    }

                    if !w.log.is_empty() {
                        egui::CollapsingHeader::new("Journal des opérations")
                            .default_open(false)
                            .show(ui, |ui| {
                                for line in w.log.iter().rev().take(30) {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(line)
                                                .size(10.0)
                                                .color(crate::ui::theme::p().dim),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                    }
                    if let Some(err) = &w.error {
                        ui.label(RichText::new(format!("✗ {err}")).size(10.5).color(crate::ui::theme::p().red));
                    }

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button("Joindre des fichiers…").clicked() {
                            let mut dialog = rfd::FileDialog::new();
                            if w.workspace.is_dir() {
                                dialog = dialog.set_directory(&w.workspace);
                            }
                            if let Some(files) = dialog.pick_files() {
                                attach = files;
                            }
                        }
                        if ui
                            .add_enabled(
                                !w.busy,
                                egui::Button::new("Vider les pièces jointes"),
                            )
                            .clicked()
                        {
                            w.attachments.clear();
                        }
                    });
                    if !w.attachments.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for (i, p) in w.attachments.iter().enumerate() {
                                let name = p
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| p.display().to_string());
                                let resp = ui.add(
                                    egui::Button::new(
                                        RichText::new(format!("📎 {} ×", elide(&name, 26)))
                                            .size(10.0)
                                            .color(crate::ui::theme::p().accent),
                                    )
                                    .frame(true),
                                );
                                if resp.clicked() {
                                    detach = Some(i);
                                }
                            }
                        });
                    }

                    let resp = ui.add(
                        egui::TextEdit::multiline(&mut w.input)
                            .desired_width(ui.available_width())
                            .desired_rows(3)
                            .hint_text("Décris ce que tu veux créer ou modifier…"),
                    );
                    let enter = resp.has_focus()
                        && ui.input(|i| {
                            i.key_pressed(egui::Key::Enter) && !i.modifiers.shift
                        });
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !w.busy && !w.input.trim().is_empty(),
                                accent_button("Envoyer"),
                            )
                            .clicked()
                            || enter
                        {
                            send = true;
                        }
                        ui.label(
                            RichText::new("Entrée pour envoyer · Maj+Entrée pour une nouvelle ligne")
                                .size(9.5)
                                .color(crate::ui::theme::p().dim),
                        );
                        if w.busy {
                            ui.add(egui::Spinner::new().size(13.0));
                            if !w.status.is_empty() {
                                ui.label(RichText::new(&w.status).size(10.0).color(crate::ui::theme::p().dim));
                            }
                        }
                    });
                });
        }

        if !open {
            self.whycode_open = false;
        }
        if choose_ws {
            if let Some(dir) = rfd::FileDialog::new()
                .set_title("Dossier de travail WhyCode")
                .pick_folder()
            {
                if let Some(w) = &mut self.whycode {
                    w.workspace = dir.clone();
                }
                self.cfg.code_workspace = Some(dir);
                self.dirty = true;
            }
        }
        if let Some(files) = (!attach.is_empty()).then_some(attach) {
            if let Some(w) = &mut self.whycode {
                for f in files {
                    if !w.attachments.contains(&f) {
                        w.attachments.push(f);
                    }
                }
            }
        }
        if let Some(i) = detach {
            if let Some(w) = &mut self.whycode {
                if i < w.attachments.len() {
                    w.attachments.remove(i);
                }
            }
        }
        if clear {
            if let Some(w) = &mut self.whycode {
                w.messages.clear();
                w.pending.clear();
                w.log.clear();
                w.error = None;
                w.status.clear();
            }
        }
        if let Some(w) = &mut self.whycode {
            if self.cfg.code_auto_apply != w.auto_apply {
                self.cfg.code_auto_apply = w.auto_apply;
                self.dirty = true;
            }
            if self.cfg.code_workspace.as_ref() != Some(&w.workspace) {
                self.cfg.code_workspace = Some(w.workspace.clone());
                self.dirty = true;
            }
        }
        if apply {
            self.apply_code_actions(ctx);
        }
        if send {
            self.whycode_send(ctx);
        }
    }

    // -----------------------------------------------------------------------
    // Boites de dialogue
    // -----------------------------------------------------------------------
    pub fn draw_dialogs(&mut self, ctx: &egui::Context, _actions: &mut Vec<Action>) {
        self.draw_rename(ctx);
        self.draw_delete(ctx);
        self.draw_move_dialog(ctx);
        self.draw_code_confirm(ctx);
    }

    fn draw_code_confirm(&mut self, ctx: &egui::Context) {
        let Some(actions) = self.code_confirm.take() else {
            return;
        };
        let mut confirm = false;
        let mut cancel = false;
        egui::Window::new("WhyCode — confirmer les commandes")
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .max_width(760.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(ui.available_width());
                ui.label(
                    RichText::new("Ces commandes vont s'exécuter dans le dossier de travail :")
                        .strong(),
                );
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for a in &actions {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("• {}", a.content))
                                        .monospace()
                                        .size(11.0)
                                        .color(crate::ui::theme::p().amber),
                                )
                                .truncate(),
                            );
                        }
                    });
                ui.label(
                    RichText::new(
                        "Délai maximal : 30 secondes. La sortie est limitée et affichée dans WhyCode.",
                    )
                    .size(10.0)
                    .color(crate::ui::theme::p().dim),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Exécuter").clicked() {
                        confirm = true;
                    }
                    if ui.button("Annuler").clicked() {
                        cancel = true;
                    }
                });
            });
        if cancel {
            return;
        }
        if confirm {
            if let Some(w) = &mut self.whycode {
                w.pending = actions;
            }
            self.run_code_actions(ctx);
        } else {
            self.code_confirm = Some(actions);
        }
    }

    fn draw_move_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.move_dialog.take() else {
            return;
        };
        let mut confirm = false;
        let mut cancel = false;
        let drives = self.drives.clone();
        egui::Window::new("Déplacer vers…")
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .default_height(420.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} élément{} à déplacer.",
                        d.paths.len(),
                        if d.paths.len() > 1 { "s" } else { "" }
                    ))
                    .strong(),
                );
                ui.horizontal(|ui| {
                    if ui.button("◀ Dossier parent").clicked() {
                        if let Some(p) = d.current.parent() {
                            d.current = p.to_path_buf();
                            d.input = d.current.display().to_string();
                        }
                    }
                    for dr in &drives {
                        if ui
                            .small_button(dr.display().to_string())
                            .clicked()
                        {
                            d.current = dr.clone();
                            d.input = d.current.display().to_string();
                        }
                    }
                });
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut d.input)
                            .desired_width(ui.available_width() - 70.0),
                    );
                    let go = resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("Aller").clicked() || go {
                        let p = PathBuf::from(d.input.trim().trim_matches('"'));
                        if p.is_dir() {
                            d.current = p;
                            d.input = d.current.display().to_string();
                            d.error = None;
                        } else {
                            d.error = Some(format!("{} n'est pas un dossier.", p.display()));
                        }
                    }
                });
                ui.label(
                    RichText::new(elide(&d.current.display().to_string(), 72))
                        .size(10.0)
                        .color(crate::ui::theme::p().accent),
                );
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(250.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let mut dirs: Vec<(String, PathBuf)> = Vec::new();
                        if let Ok(rd) = fs::read_dir(&d.current) {
                            for e in rd.flatten() {
                                if e.path().is_dir() {
                                    dirs.push((
                                        e.file_name().to_string_lossy().to_string(),
                                        e.path(),
                                    ));
                                }
                            }
                        }
                        dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                        for (name, path) in dirs.iter().take(300) {
                            if ui
                                .add(
                                    egui::Button::new(format!("📁 {name}"))
                                        .frame(false)
                                        .min_size(Vec2::new(ui.available_width(), 22.0)),
                                )
                                .clicked()
                            {
                                d.current = path.clone();
                                d.input = d.current.display().to_string();
                                d.error = None;
                            }
                        }
                        if dirs.is_empty() {
                            ui.label(
                                RichText::new("(aucun sous-dossier)")
                                    .size(10.5)
                                    .color(crate::ui::theme::p().dim),
                            );
                        }
                    });
                if let Some(err) = &d.error {
                    ui.label(
                        RichText::new(err)
                            .size(10.0)
                            .color(crate::ui::theme::p().red),
                    );
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("Nouveau dossier").clicked() {
                        let target = crate::fsutil::unique_target(&d.current, "Nouveau dossier");
                        match fs::create_dir(&target) {
                            Ok(()) => {
                                d.current = target.clone();
                                d.input = target.display().to_string();
                            }
                            Err(e) => d.error = Some(e.to_string()),
                        }
                    }
                    ui.add_space(10.0);
                    ui.style_mut().visuals.widgets.inactive.bg_fill =
                        crate::ui::theme::p().accent_dark;
                    if ui.button("Déplacer ici").clicked() {
                        confirm = true;
                    }
                    if ui.button("Annuler").clicked() {
                        cancel = true;
                    }
                });
            });

        if cancel {
            return;
        }
        if confirm {
            let dest = d.current.clone();
            self.move_paths(ctx, &d.paths, &dest);
        } else {
            self.move_dialog = Some(d);
        }
    }

    fn draw_rename(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.renaming.take() else {
            return;
        };
        let mut do_it = false;
        let mut cancel = false;
        egui::Window::new("Renommer")
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, -20.0))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(
                        r.path
                            .parent()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default(),
                    )
                    .size(9.5)
                    .color(crate::ui::theme::p().dim),
                );
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut r.value)
                        .desired_width(400.0)
                        .hint_text("Nouveau nom"),
                );
                if r.focus {
                    resp.request_focus();
                    r.focus = false;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    do_it = true;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("Renommer").clicked() {
                        do_it = true;
                    }
                    if ui.button("Annuler").clicked() {
                        cancel = true;
                    }
                });
            });

        if cancel {
            return;
        }
        if do_it {
            let name = r.value.trim().to_string();
            let invalid = name.is_empty()
                || name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
                || name == "."
                || name == "..";
            if invalid {
                self.set_notice(
                    ctx,
                    "Nom invalide",
                    "Choisis un nom sans caractère interdit et non vide.",
                    true,
                );
                self.renaming = Some(r);
                return;
            }
            let parent = r.path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("C:\\"));
            let target = parent.join(&name);
            if target != r.path && target.exists() {
                self.set_notice(
                    ctx,
                    "Déjà utilisé",
                    format!("« {name} » existe déjà dans ce dossier."),
                    true,
                );
                self.renaming = Some(r);
                return;
            }
            match fs::rename(&r.path, &target) {
                Ok(()) => {
                    let i = self.active;
                    self.tabs[i].selection.clear();
                    self.tabs[i].selection.insert(target);
                    self.reload_active();
                    self.preview_cache = None;
                }
                Err(e) => {
                    self.set_notice(ctx, "Renommage impossible", e.to_string(), true);
                    self.renaming = Some(r);
                }
            }
        } else {
            self.renaming = Some(r);
        }
    }

    fn draw_delete(&mut self, ctx: &egui::Context) {
        let Some(d) = self.deleting.take() else {
            return;
        };
        let mut confirm = false;
        let mut cancel = false;
        egui::Window::new("Supprimer définitivement")
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} élément{} vont être supprimés.",
                        d.paths.len(),
                        if d.paths.len() > 1 { "s" } else { "" }
                    ))
                    .strong(),
                );
                ui.label(
                    RichText::new("Cette action est irréversible : les fichiers ne passent pas par la corbeille.")
                        .size(10.5)
                        .color(crate::ui::theme::p().amber),
                );
                ui.add_space(4.0);
                for p in d.paths.iter().take(8) {
                    ui.label(
                        RichText::new(format!("• {}", elide(&p.display().to_string(), 62)))
                            .size(10.5)
                            .color(crate::ui::theme::p().dim),
                    );
                }
                if d.paths.len() > 8 {
                    ui.label(
                        RichText::new(format!("… et {} autres", d.paths.len() - 8))
                            .size(10.5)
                            .color(crate::ui::theme::p().dim),
                    );
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.style_mut().visuals.widgets.inactive.bg_fill = Color32::from_rgb(150, 62, 58);
                    if ui.button("Supprimer").clicked() {
                        confirm = true;
                    }
                    if ui.button("Annuler").clicked() {
                        cancel = true;
                    }
                });
            });

        if cancel {
            return;
        }
        if confirm {
            let mut errors = Vec::new();
            for p in &d.paths {
                if let Err(e) = crate::trash::delete_permanently(p) {
                    errors.push(format!("{} : {e}", p.display()));
                }
            }
            self.preview_cache = None;
            self.reload_active();
            if errors.is_empty() {
                self.set_notice(
                    ctx,
                    "Suppression effectuée",
                    format!(
                        "{} élément{} supprimé{}.",
                        d.paths.len(),
                        if d.paths.len() > 1 { "s" } else { "" },
                        if d.paths.len() > 1 { "s" } else { "" }
                    ),
                    false,
                );
            } else {
                self.set_notice(
                    ctx,
                    "Suppression partielle",
                    errors.join("\n"),
                    true,
                );
            }
        } else {
            self.deleting = Some(d);
        }
    }

    // -----------------------------------------------------------------------
    // A propos / raccourcis
    // -----------------------------------------------------------------------
    pub fn draw_about(&mut self, ctx: &egui::Context) {
        if self.about_open {
            let mut open = true;
            egui::Window::new("À propos de whyfiles")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(460.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Image::new(egui::load::SizedTexture::new(
                                self.logo.id(),
                                Vec2::splat(64.0),
                            ))
                            .rounding(12.0),
                        );
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("whyfiles {}", env!("CARGO_PKG_VERSION")))
                                    .strong()
                                    .size(19.0)
                                    .color(crate::ui::theme::p().accent),
                            );
                            ui.label(
                                RichText::new("L'explorateur de fichiers boosté à l'IA")
                                    .size(11.5)
                                    .color(crate::ui::theme::p().dim),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Un explorateur léger pour Windows 10, inspiré de Dolphin sur KDE Plasma : onglets, fil d'Ariane, panneau d'aperçu, filtres, vue détaillée/grille, annulation du dernier tri.",
                        )
                        .size(11.5),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Le tri automatique utilise un modèle NVIDIA NIM : il analyse les noms, tailles, types et extraits de fichiers, crée des dossiers thématiques, déplace les fichiers, puis rédige lui-même la notification Windows.",
                        )
                        .size(11.5),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Rust · egui · NVIDIA NIM · 100 % local pour tes fichiers")
                            .size(10.0)
                            .color(crate::ui::theme::p().dim),
                    );
                    ui.add_space(8.0);
                    if ui.button("Fermer").clicked() {
                        self.about_open = false;
                    }
                });
            if !open {
                self.about_open = false;
            }
        }

        if self.show_shortcuts {
            let mut open = true;
            egui::Window::new("Raccourcis clavier")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(380.0)
                .show(ctx, |ui| {
                    egui::Grid::new("shortcuts")
                        .num_columns(2)
                        .spacing([24.0, 4.0])
                        .show(ui, |ui| {
                            for (k, v) in [
                                ("Ctrl+T", "Nouvel onglet"),
                                ("Ctrl+W", "Fermer l'onglet"),
                                ("Ctrl+L", "Saisir un chemin"),
                                ("Ctrl+F", "Filtrer le dossier"),
                                ("Ctrl+A", "Tout sélectionner"),
                                ("Ctrl+Maj+N", "Nouveau dossier"),
                                ("F2", "Renommer"),
                                ("F5", "Actualiser"),
                                ("Suppr", "Supprimer"),
                                ("Entrée", "Ouvrir"),
                                ("Retour arrière", "Dossier parent"),
                                ("Alt+← / →", "Précédent / suivant"),
                                ("Souris préc./suiv.", "Précédent / suivant"),
                                ("Glisser-déposer", "Déplacer vers un dossier ou la barre latérale"),
                                ("Échap", "Fermer / désélectionner"),
                            ] {
                                ui.label(RichText::new(k).monospace().size(11.0).color(crate::ui::theme::p().accent));
                                ui.label(RichText::new(v).size(11.0));
                                ui.end_row();
                            }
                        });
                });
            if !open {
                self.show_shortcuts = false;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Indicateur de travail de l'agent
    // -----------------------------------------------------------------------
    pub fn draw_busy(&mut self, ctx: &egui::Context) {
        let Some(busy) = &self.busy else { return };
        if busy.auto {
            return;
        }
        let folder = fsutil::title_for_path(&busy.folder);
        let elapsed = busy.started.elapsed().as_secs();
        egui::Window::new("whyfiles-agent")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(egui::Frame::window(&ctx.style()))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(26.0));
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("L'agent IA range le dossier")
                                .strong()
                                .size(13.5),
                        );
                        ui.label(
                            RichText::new(format!("« {folder} »"))
                                .size(11.5)
                                .color(crate::ui::theme::p().accent),
                        );
                        ui.label(
                            RichText::new(&busy.label).size(10.5).color(crate::ui::theme::p().dim),
                        );
                    });
                });
                ui.add_space(6.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Modèle : {}", self.cfg.model_label()))
                            .size(9.5)
                            .color(crate::ui::theme::p().dim),
                    );
                    if elapsed > 8 {
                        ui.label(
                            RichText::new("· cela peut prendre 10 à 60 s")
                                .size(9.5)
                                .color(crate::ui::theme::p().dim),
                        );
                    }
                });
            });
    }

    // -----------------------------------------------------------------------
    // Notification interne
    // -----------------------------------------------------------------------
    pub fn draw_notice(&mut self, ctx: &egui::Context) {
        if self.notice.is_none() {
            return;
        }
        let mut close = false;
        let n = self.notice.as_ref().unwrap();
        let (fill, border) = if n.error {
            (Color32::from_rgb(64, 34, 34), crate::ui::theme::p().red)
        } else {
            (Color32::from_rgb(28, 48, 40), crate::ui::theme::p().green)
        };
        egui::Area::new(egui::Id::new("whyfiles-notice"))
            .anchor(Align2::RIGHT_TOP, Vec2::new(-18.0, 62.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(fill)
                    .rounding(8.0)
                    .stroke(Stroke::new(1.0, border))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_max_width(370.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if n.error { "⚠" } else { "✦" })
                                    .size(14.0)
                                    .color(border),
                            );
                            ui.label(RichText::new(&n.title).strong().size(12.0));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("×").size(13.0).color(crate::ui::theme::p().dim),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    close = true;
                                }
                            });
                        });
                        ui.add_space(2.0);
                        ui.label(RichText::new(&n.body).size(11.0).color(crate::ui::theme::p().text));
                    });
            });
        if close {
            self.notice = None;
        }
    }
}
