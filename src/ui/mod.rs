use crate::ai::{self, AgentEvent, SortPlan};
use crate::config::{self, Config};
use crate::fsutil::{self, Entry};
use crate::icon;
use crate::notify;
use eframe::egui::{self, Color32, RichText, Stroke};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod browser;
mod panels;
mod picker;
pub mod theme;

use crate::whycode::CodeAction;

// ---------------------------------------------------------------------------
// Palette : voir ui/theme.rs (plusieurs thèmes + accent personnalisé).
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Details,
    Compact,
    Grid,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Size,
    Kind,
    Modified,
}

impl ViewMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Details => "details",
            Self::Compact => "compact",
            Self::Grid => "grid",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "compact" => Self::Compact,
            "grid" => Self::Grid,
            _ => Self::Details,
        }
    }
}

impl SortKey {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Size => "size",
            Self::Kind => "kind",
            Self::Modified => "modified",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "size" => Self::Size,
            "kind" => Self::Kind,
            "modified" => Self::Modified,
            _ => Self::Name,
        }
    }
}

pub struct Tab {
    pub path: PathBuf,
    pub entries: Vec<Entry>,
    pub error: Option<String>,
    pub selection: HashSet<PathBuf>,
    pub anchor: Option<PathBuf>,
    pub history: Vec<PathBuf>,
    pub hist_pos: usize,
    pub filter: String,
    pub sort: SortKey,
    pub desc: bool,
    pub view: ViewMode,
}

impl Tab {
    fn new(path: PathBuf, cfg: &Config) -> Self {
        Self {
            history: vec![path.clone()],
            path,
            entries: Vec::new(),
            error: None,
            selection: HashSet::new(),
            anchor: None,
            hist_pos: 0,
            filter: String::new(),
            sort: SortKey::from_str(&cfg.sort_key),
            desc: cfg.sort_desc,
            view: ViewMode::from_str(&cfg.view_mode),
        }
    }
}

pub struct Busy {
    pub folder: PathBuf,
    pub label: String,
    pub auto: bool,
    pub started: Instant,
}

pub struct Notice {
    pub title: String,
    pub body: String,
    pub until: f64,
    pub error: bool,
}

pub struct RenameState {
    pub path: PathBuf,
    pub value: String,
    pub focus: bool,
}

pub struct DeleteState {
    pub paths: Vec<PathBuf>,
}

pub struct MoveDialog {
    pub paths: Vec<PathBuf>,
    pub current: PathBuf,
    pub input: String,
    pub error: Option<String>,
}

pub struct PreviewCache {
    pub path: PathBuf,
    pub modified: Option<std::time::SystemTime>,
    pub text: String,
}

pub struct ChatLine {
    pub role: String,
    pub text: String,
}

/// État de la vérification/téléchargement OTA (GitHub Releases).
#[derive(Default)]
pub struct UpdateState {
    pub checking: bool,
    pub info: Option<crate::update::ReleaseInfo>,
    pub error: Option<String>,
    pub progress: Option<(u64, u64)>,
    pub downloaded: Option<PathBuf>,
    pub rx: Option<Receiver<crate::update::UpdateEvent>>,
    pub auto_checked: bool,
}

pub struct WhyCodeState {
    pub workspace: PathBuf,
    pub messages: Vec<ChatLine>,
    pub input: String,
    pub attachments: Vec<PathBuf>,
    pub pending: Vec<CodeAction>,
    pub busy: bool,
    pub rx: Option<Receiver<crate::whycode::CodeEvent>>,
    pub status: String,
    pub error: Option<String>,
    pub auto_apply: bool,
    pub current_step: u32,
    pub log: Vec<String>,
    pub minimized: bool,
}

pub struct TrayState {
    pub _icon: tray_icon::TrayIcon,
    pub show_flag: Arc<AtomicBool>,
    pub quit_flag: Arc<AtomicBool>,
    /// Handle natif de la fenêtre principale (0 tant que la première frame n'a pas eu lieu).
    pub hwnd: Arc<AtomicIsize>,
    /// Dernière position connue de la fenêtre avant masquage.
    pub saved_pos: Arc<Mutex<(i32, i32)>>,
}

#[derive(Serialize, Deserialize)]
struct JournalMove {
    from: PathBuf,
    to: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Journal {
    folder: PathBuf,
    at: String,
    copy: bool,
    moves: Vec<JournalMove>,
    created: Vec<PathBuf>,
}

pub enum Action {
    Navigate(PathBuf),
    Open(PathBuf),
    OpenWith(PathBuf),
    CopyPath(PathBuf),
    Rename(PathBuf),
    Delete(Vec<PathBuf>),
    Trash(Vec<PathBuf>),
    Extract(PathBuf),
    MoveTo(Vec<PathBuf>),
    NewFolder,
    Refresh,
    SortAi(PathBuf),
    UndoSort,
    OpenSettings,
    NewTab,
    NewTabAt(PathBuf),
    CloseTab(usize),
    Pin(PathBuf),
    Unpin(PathBuf),
    SetAuto(PathBuf, bool),
    TogglePreview,
    Reveal(PathBuf),
    About,
}

pub struct WhyFiles {
    pub cfg: Config,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub places: Vec<(&'static str, PathBuf)>,
    pub drives: Vec<PathBuf>,
    pub logo: egui::TextureHandle,
    pub settings_open: bool,
    pub about_open: bool,
    pub show_shortcuts: bool,
    pub api_key_visible: bool,
    pub test_result: Option<Result<String, String>>,
    pub test_rx: Option<Receiver<AgentEvent>>,
    pub plan: Option<SortPlan>,
    pub busy: Option<Busy>,
    pub rx: Option<Receiver<AgentEvent>>,
    pub notice: Option<Notice>,
    pub renaming: Option<RenameState>,
    pub deleting: Option<DeleteState>,
    pub move_dialog: Option<MoveDialog>,
    /// Sélecteur de fichiers/dossiers intégré (aucune fenêtre système).
    pub picker: Option<picker::PickerState>,
    /// Actions WhyCode en attente d'une confirmation (terminal).
    pub code_confirm: Option<Vec<crate::whycode::CodeAction>>,
    /// Historique des notifications Windows envoyées pendant la session.
    pub notification_log: Vec<String>,
    pub filter_focus: bool,
    pub path_edit: Option<String>,
    pub path_edit_focus: bool,
    pub preview_cache: Option<PreviewCache>,
    pub drag_paths: Vec<PathBuf>,
    pub drop_target: Option<PathBuf>,
    pub auto_last_check: Instant,
    pub auto_last_count: usize,
    pub auto_last_run: Instant,
    pub auto_cooldown_until: Instant,
    pub dirty: bool,
    pub last_config_save: Instant,
    pub update: UpdateState,
    pub last_sort_summary: Option<String>,
    pub whycode: Option<WhyCodeState>,
    pub whycode_open: bool,
    pub rubber_start: Option<egui::Pos2>,
    pub rubber_additive: bool,
    pub tray: Option<TrayState>,
    pub quitting: bool,
    pub hidden_to_tray: bool,
}

impl WhyFiles {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config) -> Self {
        setup_style(&cc.egui_ctx, &cfg);

        let places = fsutil::known_places();
        let drives = fsutil::drives();
        let start = cfg
            .last_folder
            .clone()
            .filter(|p| p.exists())
            .or_else(|| places.first().map(|(_, p)| p.clone()))
            .or_else(|| drives.first().cloned())
            .unwrap_or_else(|| PathBuf::from("C:\\"));

        let mut tabs: Vec<Tab> = cfg
            .open_tabs
            .iter()
            .filter(|p| p.is_dir())
            .take(20)
            .map(|p| Tab::new(p.clone(), &cfg))
            .collect();
        if tabs.is_empty() {
            tabs.push(Tab::new(start.clone(), &cfg));
        }
        let active = cfg.active_tab.min(tabs.len() - 1);

        let mut app = Self {
            cfg,
            tabs,
            active,
            places,
            drives,
            logo: {
                let image =
                    egui::ColorImage::from_rgba_unmultiplied([64, 64], &icon::rgba(64));
                cc.egui_ctx
                    .load_texture("whyfiles-logo", image, egui::TextureOptions::LINEAR)
            },
            settings_open: std::env::args().any(|a| a == "--settings"),
            about_open: false,
            show_shortcuts: false,
            api_key_visible: false,
            test_result: None,
            test_rx: None,
            plan: None,
            busy: None,
            rx: None,
            notice: None,
            renaming: None,
            deleting: None,
            move_dialog: None,
            picker: None,
            code_confirm: None,
            notification_log: Vec::new(),
            filter_focus: false,
            path_edit: None,
            path_edit_focus: false,
            preview_cache: None,
            drag_paths: Vec::new(),
            drop_target: None,
            auto_last_check: Instant::now(),
            auto_last_count: 0,
            auto_last_run: Instant::now(),
            auto_cooldown_until: Instant::now(),
            dirty: false,
            last_config_save: Instant::now(),
            update: UpdateState::default(),
            last_sort_summary: None,
            whycode: None,
            whycode_open: false,
            rubber_start: None,
            rubber_additive: false,
            tray: build_tray(cc.egui_ctx.clone()),
            quitting: false,
            hidden_to_tray: false,
        }
        .with_loaded();

        app.auto_last_count = fsutil::count_root_files(&app.tabs[0].path);
        app.cfg.last_folder = Some(start);
        app
    }

    fn with_loaded(mut self) -> Self {
        for i in 0..self.tabs.len() {
            self.reload_tab(i);
        }
        self.places.retain(|(_, p)| p.exists());
        self.cfg.pinned.retain(|p| p.exists());
        self
    }

    // -----------------------------------------------------------------------
    // Navigation / donnees
    // -----------------------------------------------------------------------
    pub fn current_dir(&self) -> PathBuf {
        self.tabs
            .get(self.active)
            .map(|t| t.path.clone())
            .unwrap_or_else(|| PathBuf::from("C:\\"))
    }

    pub fn reload_active(&mut self) {
        let i = self.active;
        self.reload_tab(i);
    }

    pub fn reload_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        let path = self.tabs[i].path.clone();
        match fsutil::read_dir(&path, self.cfg.show_hidden) {
            Ok(entries) => {
                self.tabs[i].entries = entries;
                self.tabs[i].error = None;
            }
            Err(e) => {
                self.tabs[i].entries.clear();
                self.tabs[i].error = Some(format!("{} : {}", path.display(), e));
            }
        }
        let existing: HashSet<PathBuf> = self.tabs[i]
            .entries
            .iter()
            .map(|e| e.path.clone())
            .collect();
        self.tabs[i].selection.retain(|p| existing.contains(p));
        if self.tabs[i]
            .anchor
            .as_ref()
            .map(|a| !existing.contains(a))
            .unwrap_or(false)
        {
            self.tabs[i].anchor = None;
        }
    }

    pub fn navigate_tab(&mut self, i: usize, path: PathBuf, push_history: bool) {
        if i >= self.tabs.len() {
            return;
        }
        let path = clean_input_path(&path);
        if !path.exists() {
            let msg = format!("Chemin introuvable : {}", path.display());
            self.set_error_later(msg);
            return;
        }
        if path.is_file() {
            self.tabs[i].selection.clear();
            self.tabs[i].selection.insert(path);
            return;
        }
        if push_history {
            let t = &mut self.tabs[i];
            t.history.truncate(t.hist_pos + 1);
            t.history.push(path.clone());
            t.hist_pos = t.history.len() - 1;
        }
        self.tabs[i].path = path.clone();
        self.tabs[i].filter.clear();
        self.tabs[i].selection.clear();
        self.tabs[i].anchor = None;
        self.tabs[i].error = None;
        self.reload_tab(i);
        if i == self.active {
            self.cfg.last_folder = Some(path);
            self.dirty = true;
        }
    }

    pub fn history_tab(&mut self, i: usize, delta: isize) {
        if i >= self.tabs.len() {
            return;
        }
        let t = &self.tabs[i];
        let target = t.hist_pos as isize + delta;
        if target < 0 || target as usize >= t.history.len() {
            return;
        }
        let pos = target as usize;
        self.tabs[i].hist_pos = pos;
        let path = self.tabs[i].history[pos].clone();
        self.navigate_tab(i, path, false);
    }

    pub fn go_up(&mut self) {
        let path = self.current_dir();
        if let Some(parent) = path.parent() {
            let parent = parent.to_path_buf();
            if parent.as_os_str().is_empty() {
                return;
            }
            self.navigate_tab(self.active, parent, true);
        }
    }

    pub fn visible_entries(&self) -> Vec<Entry> {
        use std::cmp::Ordering;
        let Some(t) = self.tabs.get(self.active) else {
            return Vec::new();
        };
        let filter = t.filter.to_lowercase();
        let mut items: Vec<Entry> = t
            .entries
            .iter()
            .filter(|e| {
                filter.is_empty()
                    || e.name.to_lowercase().contains(&filter)
                    || e.ext.to_lowercase().contains(&filter)
            })
            .cloned()
            .collect();
        let folders_first = self.cfg.folders_first;
        let key = t.sort;
        let desc = t.desc;
        items.sort_by(|a, b| {
            if folders_first && a.is_dir != b.is_dir {
                return if a.is_dir {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            let ord = match key {
                SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortKey::Size => a.size.cmp(&b.size),
                SortKey::Kind => a
                    .ext
                    .to_lowercase()
                    .cmp(&b.ext.to_lowercase())
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                SortKey::Modified => a.modified.cmp(&b.modified),
            };
            if desc {
                ord.reverse()
            } else {
                ord
            }
        });
        items
    }

    pub fn selected_entries(&self) -> Vec<Entry> {
        let Some(t) = self.tabs.get(self.active) else {
            return Vec::new();
        };
        t.entries
            .iter()
            .filter(|e| t.selection.contains(&e.path))
            .cloned()
            .collect()
    }

    pub fn first_selected(&self) -> Option<PathBuf> {
        self.selected_entries().into_iter().next().map(|e| e.path)
    }

    pub fn select_all(&mut self) {
        let visible = self.visible_entries();
        let i = self.active;
        self.tabs[i].selection = visible.into_iter().map(|e| e.path).collect();
    }

    // -----------------------------------------------------------------------
    // Glisser-deposer
    // -----------------------------------------------------------------------
    /// Demarre un glisser-deposer avec la selection courante (ou l'element
    /// survole s'il n'est pas encore selectionne).
    pub fn begin_drag(&mut self, path: &Path, ctx: &egui::Context) {
        let i = self.active;
        if !self.tabs[i].selection.contains(path) {
            self.tabs[i].selection.clear();
            self.tabs[i].selection.insert(path.to_path_buf());
            self.tabs[i].anchor = Some(path.to_path_buf());
        }
        let mut paths: Vec<PathBuf> = self.tabs[i].selection.iter().cloned().collect();
        paths.sort();
        if paths.is_empty() {
            paths.push(path.to_path_buf());
        }
        self.drag_paths = paths;
        self.drop_target = None;
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }

    /// Vrai si au moins un element glisse peut aller dans `dest`.
    pub fn can_drop_into(&self, dest: &Path) -> bool {
        if !dest.is_dir() {
            return false;
        }
        self.drag_paths.iter().any(|src| {
            src != dest
                && !(src.is_dir() && dest.starts_with(src))
                && src.parent() != Some(dest)
        })
    }

    /// Met en surbrillance une cible de depot survolee.
    pub fn drop_hover(&mut self, resp: &egui::Response, path: &Path, ui: &egui::Ui) -> bool {
        if self.drag_paths.is_empty()
            || !resp.contains_pointer()
            || !self.can_drop_into(path)
        {
            return false;
        }
        self.drop_target = Some(path.to_path_buf());
        ui.painter().rect_stroke(
            resp.rect.shrink(1.0),
            4.0,
            Stroke::new(1.5, crate::ui::theme::p().accent),
        );
        true
    }

    fn finish_drag(&mut self, ctx: &egui::Context) {
        let dest = self.drop_target.take();
        let paths = std::mem::take(&mut self.drag_paths);
        if let Some(dest) = dest {
            if !paths.is_empty() {
                self.move_paths(ctx, &paths, &dest);
            }
        }
    }

    fn move_paths(&mut self, ctx: &egui::Context, paths: &[PathBuf], dest: &Path) -> usize {
        if !dest.is_dir() {
            self.set_notice(
                ctx,
                "Déplacement impossible",
                format!("{} n'est pas un dossier.", dest.display()),
                true,
            );
            return 0;
        }
        let mut moved = 0usize;
        let mut already = 0usize;
        let mut errors: Vec<String> = Vec::new();
        for from in paths {
            if from == dest || (from.is_dir() && dest.starts_with(from)) {
                errors.push(format!(
                    "{} : un dossier ne peut pas aller dans lui-même",
                    from.display()
                ));
                continue;
            }
            if from.parent() == Some(dest) {
                already += 1;
                continue;
            }
            let Some(name) = from.file_name() else {
                continue;
            };
            let target = fsutil::unique_target(dest, &name.to_string_lossy());
            match fsutil::move_file(from, &target) {
                Ok(_) => moved += 1,
                Err(e) => errors.push(format!("{} : {e}", from.display())),
            }
        }
        if moved > 0 {
            self.reload_active();
            self.preview_cache = None;
            self.tabs[self.active].selection.clear();
        }
        if !errors.is_empty() {
            self.set_notice(
                ctx,
                if moved > 0 {
                    "Déplacement partiel"
                } else {
                    "Déplacement impossible"
                },
                errors.join("\n"),
                true,
            );
        } else if moved > 0 {
            self.set_notice(
                ctx,
                "Déplacement terminé",
                format!(
                    "{} élément{} déplacé{} vers {}.",
                    moved,
                    if moved > 1 { "s" } else { "" },
                    if moved > 1 { "s" } else { "" },
                    dest.display()
                ),
                false,
            );
        } else if already > 0 {
            self.set_notice(
                ctx,
                "Aucun déplacement",
                "Les fichiers sont déjà dans ce dossier.",
                false,
            );
        }
        moved
    }

    fn trash_paths(&mut self, ctx: &egui::Context, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        match crate::trash::to_recycle_bin(paths) {
            Ok(n) => {
                self.preview_cache = None;
                self.reload_active();
                self.set_notice(
                    ctx,
                    "Mis à la corbeille",
                    format!(
                        "{} élément{} envoyé{} à la corbeille Windows.",
                        n,
                        if n > 1 { "s" } else { "" },
                        if n > 1 { "s" } else { "" }
                    ),
                    false,
                );
            }
            Err(e) => self.set_notice(ctx, "Corbeille impossible", e, true),
        }
    }

    fn extract_zip(&mut self, ctx: &egui::Context, zip_path: &Path) {
        if !crate::archive::is_zip(zip_path) {
            self.set_notice(ctx, "Extraction impossible", "Ce fichier n'est pas une archive ZIP.", true);
            return;
        }
        let dest = crate::archive::default_dest(zip_path);
        match crate::archive::extract(zip_path, &dest) {
            Ok((files, bytes)) => {
                self.reload_active();
                self.set_notice(
                    ctx,
                    "Archive extraite",
                    format!(
                        "{} fichier{} extrait{} ({:.1} Mo) dans {}.",
                        files,
                        if files > 1 { "s" } else { "" },
                        if files > 1 { "s" } else { "" },
                        bytes as f64 / 1_048_576.0,
                        dest.display()
                    ),
                    false,
                );
            }
            Err(e) => self.set_notice(ctx, "Extraction impossible", e, true),
        }
    }

    fn move_to_dialog(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let start = paths
            .first()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.current_dir());
        self.move_dialog = Some(MoveDialog {
            paths,
            current: start.clone(),
            input: start.display().to_string(),
            error: None,
        });
        ctx.request_repaint();
    }

    fn draw_drag_ghost(&self, ctx: &egui::Context) {
        if self.drag_paths.is_empty() {
            return;
        }
        let Some(pos) = ctx.pointer_interact_pos() else {
            return;
        };
        let label = if self.drag_paths.len() == 1 {
            self.drag_paths[0]
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "1 élément".into())
        } else {
            format!("{} éléments", self.drag_paths.len())
        };
        egui::Area::new(egui::Id::new("whyfiles-drag-ghost"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos + egui::vec2(14.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(crate::ui::theme::p().accent)
                    .rounding(6.0)
                    .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                    .stroke(Stroke::new(1.0, Color32::WHITE))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(elide(&label, 42))
                                .size(11.5)
                                .strong()
                                .color(Color32::from_rgb(12, 30, 42)),
                        );
                    });
            });
    }

    pub fn new_tab(&mut self, path: Option<PathBuf>) {
        let path = path.unwrap_or_else(|| self.current_dir());
        let tab = Tab::new(path, &self.cfg);
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
        let i = self.active;
        self.reload_tab(i);
        self.sync_session();
    }

    pub fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            let home = self
                .places
                .first()
                .map(|(_, p)| p.clone())
                .unwrap_or_else(|| PathBuf::from("C:\\"));
            self.tabs.push(Tab::new(home, &self.cfg));
            self.active = 0;
            self.reload_tab(0);
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        } else if self.active > i {
            self.active -= 1;
        }
        self.sync_session();
    }

    /// Mémorise les onglets, l'onglet actif et la taille de fenêtre.
    pub fn sync_session(&mut self) {
        let paths: Vec<PathBuf> = self.tabs.iter().map(|t| t.path.clone()).collect();
        if self.cfg.open_tabs != paths {
            self.cfg.open_tabs = paths;
            self.dirty = true;
        }
        if self.cfg.active_tab != self.active {
            self.cfg.active_tab = self.active;
            self.dirty = true;
        }
        // Conserve aussi le dossier courant pour les anciennes versions.
        if let Some(p) = self.tabs.get(self.active).map(|t| t.path.clone()) {
            if self.cfg.last_folder.as_ref() != Some(&p) {
                self.cfg.last_folder = Some(p);
                self.dirty = true;
            }
        }
    }

    pub fn toggle_pin(&mut self, path: PathBuf) {
        if let Some(pos) = self.cfg.pinned.iter().position(|p| p == &path) {
            self.cfg.pinned.remove(pos);
        } else {
            self.cfg.pinned.push(path);
        }
        self.dirty = true;
    }

    // -----------------------------------------------------------------------
    // Notifications
    // -----------------------------------------------------------------------
    pub fn set_error_later(&mut self, msg: String) {
        self.notice = Some(Notice {
            title: "whyfiles".to_string(),
            body: msg,
            until: now_secs() + 10.0,
            error: true,
        });
    }

    pub fn set_notice(
        &mut self,
        _ctx: &egui::Context,
        title: impl Into<String>,
        body: impl Into<String>,
        error: bool,
    ) {
        self.notice = Some(Notice {
            title: title.into(),
            body: body.into(),
            until: now_secs() + 10.0,
            error,
        });
    }

    /// Mémorise une notification pour l'historique affiché dans les réglages.
    pub fn log_notification(&mut self, title: &str, body: &str) {
        self.notification_log
            .insert(0, format!("[{}] {title} — {}", clock(), body));
        self.notification_log.truncate(60);
    }

    pub fn notify_done(&mut self, _ctx: &egui::Context, body: &str, auto: bool) {
        let title = if auto {
            "whyfiles · tri automatique"
        } else {
            "whyfiles · tri terminé"
        };
        if self.cfg.notify && self.cfg.notify_sort {
            notify::toast(title, body, notify::app_icon_path().as_deref());
            self.log_notification(title, body);
        }
        self.set_notice(_ctx, title, body, false);
    }

    // -----------------------------------------------------------------------
    // Agent IA
    // -----------------------------------------------------------------------
    pub fn start_sort(&mut self, ctx: &egui::Context, folder: PathBuf, auto: bool) {
        if self.busy.is_some() {
            return;
        }
        if self.cfg.api_key.trim().is_empty() {
            self.settings_open = true;
            self.set_notice(
                ctx,
                "Clé API manquante",
                "Renseigne ta clé NVIDIA dans Paramètres → Agent IA, puis relance le tri.",
                true,
            );
            return;
        }
        if !folder.is_dir() {
            self.set_notice(
                ctx,
                "Dossier invalide",
                format!("{} n'est pas un dossier.", folder.display()),
                true,
            );
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.busy = Some(Busy {
            folder: folder.clone(),
            label: "Lecture du dossier…".to_string(),
            auto,
            started: Instant::now(),
        });
        ai::spawn_sort(folder, self.cfg.clone(), tx);
        ctx.request_repaint();
    }

    fn handle_agent_events(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(e) => events.push(e),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for ev in events {
            match ev {
                AgentEvent::Progress(label) => {
                    if let Some(b) = &mut self.busy {
                        b.label = label;
                    }
                }
                AgentEvent::Plan(Ok(plan)) => {
                    let auto = self.busy.as_ref().map(|b| b.auto).unwrap_or(false);
                    self.busy = None;
                    self.rx = None;
                    if auto && self.cfg.auto_apply {
                        self.apply_plan(ctx, plan, true);
                    } else {
                        self.plan = Some(plan);
                        ctx.request_repaint();
                    }
                }
                AgentEvent::Plan(Err(err)) => {
                    let auto = self.busy.as_ref().map(|b| b.auto).unwrap_or(false);
                    self.busy = None;
                    self.rx = None;
                    self.set_notice(
                        ctx,
                        if auto {
                            "Tri automatique interrompu"
                        } else {
                            "Tri impossible"
                        },
                        err,
                        true,
                    );
                    if auto {
                        self.auto_cooldown_until = Instant::now() + Duration::from_secs(90);
                    }
                }
                AgentEvent::Test(_) => {}
            }
        }
        if self.rx.is_some() {
            if disconnected {
                self.rx = None;
                if self.busy.is_some() {
                    self.busy = None;
                    self.set_notice(
                        ctx,
                        "Agent interrompu",
                        "Le thread de l'agent s'est arrêté de façon inattendue.",
                        true,
                    );
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }

        let mut test_done: Option<Result<String, String>> = None;
        if let Some(rx) = &self.test_rx {
            while let Ok(ev) = rx.try_recv() {
                if let AgentEvent::Test(res) = ev {
                    test_done = Some(res);
                }
            }
        }
        if let Some(res) = test_done {
            self.test_rx = None;
            self.test_result = Some(res);
            ctx.request_repaint();
        } else if self.test_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    pub fn apply_plan(&mut self, ctx: &egui::Context, plan: SortPlan, auto: bool) {
        let copy = !self.cfg.move_files;
        let mut moves: Vec<JournalMove> = Vec::new();
        let mut created: Vec<PathBuf> = Vec::new();
        let mut errors = 0usize;
        let mut groups_done = 0usize;

        for group in plan.groups.iter().filter(|g| g.enabled) {
            let dir = plan.folder.join(&group.folder);
            if !dir.exists() {
                if fs::create_dir_all(&dir).is_err() {
                    errors += group.files.len();
                    continue;
                }
                created.push(dir.clone());
            }
            let mut any = false;
            for f in &group.files {
                if !f.from.exists() {
                    continue;
                }
                let target = fsutil::unique_target(&dir, &f.name);
                let res = if copy {
                    fsutil::copy_file(&f.from, &target)
                } else {
                    fsutil::move_file(&f.from, &target)
                };
                match res {
                    Ok(to) => {
                        moves.push(JournalMove {
                            from: f.from.clone(),
                            to,
                        });
                        any = true;
                    }
                    Err(_) => errors += 1,
                }
            }
            if any {
                groups_done += 1;
            }
        }

        let moved = moves.len();
        if moved > 0 {
            let journal = Journal {
                folder: plan.folder.clone(),
                at: fsutil::format_time(Some(std::time::SystemTime::now())),
                copy,
                moves,
                created,
            };
            if let Ok(json) = serde_json::to_string_pretty(&journal) {
                let _ = fs::write(config::data_dir().join("last_sort.json"), json);
            }
            self.last_sort_summary = Some(format!(
                "Dernier tri : {moved} fichiers → {groups_done} dossiers{}",
                if copy { " (copie)" } else { "" }
            ));
        }

        // Rafraichit les onglets ouverts sur le dossier trie (ou ses sous-dossiers).
        for i in 0..self.tabs.len() {
            if self.tabs[i].path == plan.folder
                || self.tabs[i].path.starts_with(&plan.folder)
            {
                self.reload_tab(i);
            }
        }
        self.auto_last_count = fsutil::count_root_files(&plan.folder);
        self.auto_last_check = Instant::now();
        self.auto_last_run = Instant::now();
        self.auto_cooldown_until = Instant::now() + Duration::from_secs(120);

        if moved == 0 {
            self.set_notice(
                ctx,
                "Aucun fichier déplacé",
                "Les fichiers proposés n'étaient plus disponibles.",
                true,
            );
            return;
        }

        let mut body = plan.notification.clone();
        if errors > 0 {
            body.push_str(&format!(
                " ({errors} fichier{} n'ont pas pu être rangés)",
                if errors > 1 { "s" } else { "" }
            ));
        }
        self.notify_done(ctx, &body, auto);
    }

    pub fn undo_last(&mut self, ctx: &egui::Context) {
        let path = config::data_dir().join("last_sort.json");
        let Ok(raw) = fs::read_to_string(&path) else {
            self.set_notice(
                ctx,
                "Rien à annuler",
                "Aucun tri IA récent n'a été trouvé.",
                true,
            );
            return;
        };
        let Ok(journal) = serde_json::from_str::<Journal>(&raw) else {
            self.set_notice(ctx, "Annulation impossible", "Journal de tri illisible.", true);
            return;
        };

        let mut restored = 0usize;
        for m in journal.moves.iter().rev() {
            if journal.copy {
                if fs::remove_file(&m.to).is_ok() {
                    restored += 1;
                }
            } else if m.to.exists() {
                let parent = m.from.parent().unwrap_or(Path::new("C:\\"));
                let target = if m.from.exists() {
                    fsutil::unique_target(parent, &m.from.file_name().unwrap_or_default().to_string_lossy())
                } else {
                    m.from.clone()
                };
                if let Some(p) = target.parent() {
                    let _ = fs::create_dir_all(p);
                }
                if fsutil::move_file(&m.to, &target).is_ok() {
                    restored += 1;
                }
            }
        }
        for dir in journal.created.iter().rev() {
            let _ = fs::remove_dir(dir);
        }
        let _ = fs::remove_file(&path);

        for i in 0..self.tabs.len() {
            if self.tabs[i].path == journal.folder || self.tabs[i].path.starts_with(&journal.folder) {
                self.reload_tab(i);
            }
        }
        self.auto_last_count = fsutil::count_root_files(&journal.folder);
        self.last_sort_summary = Some("Dernier tri annulé".to_string());
        self.set_notice(
            ctx,
            "Tri annulé",
            format!(
                "J'ai remis {restored} fichier{} à leur place.",
                if restored > 1 { "s" } else { "" }
            ),
            false,
        );
    }

    // -----------------------------------------------------------------------
    // WhyCode
    // -----------------------------------------------------------------------
    pub fn open_whycode(&mut self) {
        if self.whycode.is_none() {
            let workspace = self
                .cfg
                .code_workspace
                .clone()
                .filter(|p| p.is_dir())
                .unwrap_or_else(|| self.current_dir());
            self.whycode = Some(WhyCodeState {
                workspace,
                messages: Vec::new(),
                input: String::new(),
                attachments: Vec::new(),
                pending: Vec::new(),
                busy: false,
                rx: None,
                status: String::new(),
                error: None,
                auto_apply: self.cfg.code_auto_apply,
                current_step: 0,
                log: Vec::new(),
                minimized: false,
            });
        }
        self.whycode_open = true;
    }

    pub fn whycode_send(&mut self, ctx: &egui::Context) {
        let Some(w) = &mut self.whycode else {
            return;
        };
        if w.busy || w.input.trim().is_empty() {
            return;
        }
        let question = w.input.trim().to_string();
        w.input.clear();
        w.error = None;
        w.pending.clear();
        w.current_step = 0;
        w.messages.push(ChatLine {
            role: "user".into(),
            text: question.clone(),
        });
        let start = w.messages.len().saturating_sub(13);
        let mut transcript = String::new();
        for m in &w.messages[start..] {
            transcript.push_str(&format!(
                "{}: {}\n",
                if m.role == "user" {
                    "Utilisateur"
                } else {
                    "Assistant"
                },
                m.text
            ));
        }
        let (tx, rx) = mpsc::channel();
        w.rx = Some(rx);
        w.busy = true;
        w.status = "Envoi au modèle…".to_string();
        if self.cfg.code_minimize_auto {
            w.minimized = true;
        }
        let cfg = self.cfg.clone();
        let workspace = w.workspace.clone();
        let attachments = w.attachments.clone();
        crate::whycode::spawn(
            cfg,
            workspace,
            question,
            attachments,
            transcript,
            w.auto_apply,
            self.cfg.code_show_thinking,
            tx,
        );
        ctx.request_repaint();
    }

    pub fn apply_code_actions(&mut self, ctx: &egui::Context) {
        // Une ou plusieurs commandes terminal : confirmation obligatoire même
        // si l'utilisateur a activé l'application automatique.
        let terminal_pending = self
            .whycode
            .as_ref()
            .map(|w| w.pending.iter().any(|a| a.is_terminal()))
            .unwrap_or(false);
        if terminal_pending {
            if let Some(w) = &mut self.whycode {
                let pending = std::mem::take(&mut w.pending);
                self.code_confirm = Some(pending);
            }
            ctx.request_repaint();
            return;
        }
        self.run_code_actions(ctx);
    }

    pub fn run_code_actions(&mut self, ctx: &egui::Context) {
        let mut reveals: Vec<PathBuf> = Vec::new();
        let (done, failed, workspace) = {
            let Some(w) = &mut self.whycode else {
                return;
            };
            if w.pending.is_empty() {
                return;
            }
            let pending = std::mem::take(&mut w.pending);
            let allow_terminal = self.cfg.code_allow_terminal;
            let mut done = 0usize;
            let mut errors: Vec<String> = Vec::new();
            let mut logs: Vec<String> = Vec::new();
            for a in pending {
                w.messages.push(ChatLine {
                    role: "action".into(),
                    text: format!("[{}] ▶ {}", clock(), a.summary()),
                });
                match crate::whycode::execute_action_opts(&w.workspace, &a, allow_terminal) {
                    Ok(detail) => {
                        done += 1;
                        if a.op == "reveal" {
                            if let Some(p) =
                                crate::whycode::resolve(&w.workspace, &a.path)
                            {
                                reveals.push(p);
                            }
                        }
                        logs.push(format!("{} · {}", a.op, a.path));
                        w.messages.push(ChatLine {
                            role: "result_ok".into(),
                            text: format!(
                                "[{}] ✓ {} — {}",
                                clock(),
                                a.summary(),
                                elide(&detail, 400)
                            ),
                        });
                    }
                    Err(e) => {
                        errors.push(format!("{} : {e}", a.path));
                        w.messages.push(ChatLine {
                            role: "result_err".into(),
                            text: format!(
                                "[{}] ✗ {} — {}",
                                clock(),
                                a.summary(),
                                elide(&e, 400)
                            ),
                        });
                    }
                }
            }
            w.log.extend(logs);
            if !errors.is_empty() {
                w.error = Some(errors.join("\n"));
            }
            (done, !errors.is_empty(), w.workspace.display().to_string())
        };
        for p in reveals {
            self.reveal_in_app(&p);
        }
        self.reload_active();
        self.preview_cache = None;
        self.set_notice(
            ctx,
            "WhyCode",
            format!(
                "{} opération{} appliquée{} dans {}.",
                done,
                if done > 1 { "s" } else { "" },
                if done > 1 { "s" } else { "" },
                workspace
            ),
            failed,
        );
    }

    fn handle_whycode_events(&mut self, ctx: &egui::Context) {
        let mut events: Vec<crate::whycode::CodeEvent> = Vec::new();
        let mut disconnected = false;
        if let Some(w) = &mut self.whycode {
            if let Some(rx) = &w.rx {
                loop {
                    match rx.try_recv() {
                        Ok(e) => events.push(e),
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            disconnected = true;
                            break;
                        }
                    }
                }
            }
        }
        let Some(w) = &mut self.whycode else {
            return;
        };
        let mut reveals: Vec<PathBuf> = Vec::new();
        let mut notify_done: Option<String> = None;
        let mut notify_err: Option<String> = None;
        if disconnected && events.is_empty() {
            events.push(crate::whycode::CodeEvent::Error(
                "L'assistant s'est arrêté de façon inattendue.".to_string(),
            ));
        }
        let mut acted = false;
        for ev in events {
            match ev {
                crate::whycode::CodeEvent::Step(n) => {
                    w.current_step = n;
                    w.messages.push(ChatLine {
                        role: "step".into(),
                        text: format!("[{}] Étape {n}", clock()),
                    });
                }
                crate::whycode::CodeEvent::Reasoning(chunk) => {
                    if let Some(last) = w.messages.last_mut() {
                        if last.role == "reasoning" {
                            last.text.push_str(&chunk);
                            if last.text.chars().count() > 14_000 {
                                last.text = last.text.chars().take(14_000).collect();
                                last.text.push('…');
                            }
                            continue;
                        }
                    }
                    w.messages.push(ChatLine {
                        role: "reasoning".into(),
                        text: chunk,
                    });
                }
                crate::whycode::CodeEvent::Content(_) => {
                    w.status = "Génération de la réponse…".to_string();
                }
                crate::whycode::CodeEvent::ActionStarted(a) => {
                    acted = true;
                    w.messages.push(ChatLine {
                        role: "action".into(),
                        text: format!("[{}] ▶ {}", clock(), a.summary()),
                    });
                }
                crate::whycode::CodeEvent::ActionResult {
                    action,
                    ok,
                    detail,
                } => {
                    if ok && action.op == "reveal" {
                        if let Some(p) = crate::whycode::resolve(&w.workspace, &action.path) {
                            reveals.push(p);
                        }
                    }
                    w.messages.push(ChatLine {
                        role: if ok { "result_ok".into() } else { "result_err".into() },
                        text: format!(
                            "[{}] {} {} — {}",
                            clock(),
                            if ok { "✓" } else { "✗" },
                            action.summary(),
                            elide(&detail, 400)
                        ),
                    });
                }
                crate::whycode::CodeEvent::Done(reply) => {
                    w.rx = None;
                    w.busy = false;
                    w.status.clear();
                    let message = reply.message;
                    if !message.trim().is_empty() {
                        w.messages.push(ChatLine {
                            role: "assistant".into(),
                            text: message.clone(),
                        });
                    }
                    w.pending = reply.actions;
                    if !w.pending.is_empty() {
                        w.log.push(format!("{} action(s) proposée(s).", w.pending.len()));
                    }
                    notify_done = Some(message);
                }
                crate::whycode::CodeEvent::Error(e) => {
                    w.rx = None;
                    w.busy = false;
                    w.status.clear();
                    notify_err = Some(e.clone());
                    w.error = Some(e);
                }
            }
        }
        if w.messages.len() > 500 {
            w.messages.drain(0..100);
        }
        if w.rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        if acted {
            self.reload_active();
            self.preview_cache = None;
        }
        for p in reveals {
            self.reveal_in_app(&p);
        }
        if self.cfg.notify && self.cfg.notify_whycode {
            if let Some(msg) = notify_err {
                let body = elide(&msg, 180);
                notify::toast(
                    "WhyCode - erreur",
                    &body,
                    notify::app_icon_path().as_deref(),
                );
                self.log_notification("WhyCode - erreur", &body);
            } else if let Some(msg) = notify_done {
                let text = if msg.trim().is_empty() {
                    "Tâche terminée.".to_string()
                } else {
                    elide(&msg, 180)
                };
                notify::toast(
                    "WhyCode",
                    &text,
                    notify::app_icon_path().as_deref(),
                );
                self.log_notification("WhyCode", &text);
            }
        }
    }

    fn poll_tray(&mut self, ctx: &egui::Context) {
        let (show, quit) = match &self.tray {
            Some(t) => (
                t.show_flag.swap(false, Ordering::SeqCst),
                t.quit_flag.swap(false, Ordering::SeqCst),
            ),
            None => return,
        };
        if show {
            self.hidden_to_tray = false;
            if let Some(t) = &self.tray {
                show_from_tray(t);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
            ctx.request_repaint();
        }
        if quit {
            let _ = self.cfg.save();
            std::process::exit(0);
        }
    }

    fn update_tick(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(rx) = &self.update.rx {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        let mut finished = false;
        for ev in events {
            match ev {
                crate::update::UpdateEvent::Progress { done, total } => {
                    self.update.progress = Some((done, total));
                }
                crate::update::UpdateEvent::Checked {
                    release,
                    etag,
                    error,
                } => {
                    self.update.checking = false;
                    finished = true;
                    if error.is_none() {
                        self.cfg.update_last_check = crate::update::now();
                    }
                    if !etag.is_empty() {
                        self.cfg.update_etag = etag;
                    }
                    self.dirty = true;
                    if let Some(e) = error {
                        self.update.error = Some(e);
                    } else {
                        if let Some(info) = &release {
                            if self.cfg.notify && self.cfg.notify_updates {
                                let body = format!(
                                    "La version {} est disponible. Ouvre Paramètres → Mises à jour.",
                                    info.version
                                );
                                notify::toast(
                                    "whyfiles · mise à jour",
                                    &body,
                                    notify::app_icon_path().as_deref(),
                                );
                                self.log_notification("Mise à jour", &body);
                            }
                        }
                        self.update.info = release;
                    }
                }
                crate::update::UpdateEvent::Ready(info) => {
                    self.update.downloaded =
                        Some(crate::update::temp_dir().join(&info.asset_name));
                    self.update.info = Some(info);
                    self.update.progress = None;
                    finished = true;
                }
                crate::update::UpdateEvent::Error(e) => {
                    self.update.error = Some(e);
                    self.update.progress = None;
                    self.update.checking = false;
                    finished = true;
                }
            }
        }
        if finished || self.update.rx.is_none() {
            self.update.rx = None;
        }
        if self.update.rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }

        if self.cfg.update_auto_check
            && !self.update.auto_checked
            && self.update.rx.is_none()
        {
            self.update.auto_checked = true;
            if crate::update::now() - self.cfg.update_last_check >= 86_400 {
                self.start_update_check(ctx);
            }
        }
    }

    /// Lance une vérification GitHub en arrière-plan.
    pub fn start_update_check(&mut self, ctx: &egui::Context) {
        if self.update.rx.is_some() {
            return;
        }
        self.update.checking = true;
        self.update.error = None;
        self.update.downloaded = None;
        self.update.progress = None;
        let cfg = self.cfg.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.update.rx = Some(rx);
        std::thread::spawn(move || {
            let event = match crate::update::check(&cfg) {
                Ok(result) => crate::update::UpdateEvent::Checked {
                    release: result.release,
                    etag: result.etag,
                    error: None,
                },
                Err(e) => crate::update::UpdateEvent::Checked {
                    release: None,
                    etag: String::new(),
                    error: Some(e),
                },
            };
            let _ = tx.send(event);
        });
        ctx.request_repaint();
    }

    /// Télécharge l'asset de la release détectée et vérifie le SHA-256.
    pub fn start_update_download(&mut self, ctx: &egui::Context) {
        let Some(info) = self.update.info.clone() else {
            return;
        };
        if self.update.rx.is_some() {
            return;
        }
        self.update.error = None;
        self.update.downloaded = None;
        self.update.progress = Some((0, info.size));
        let dest = crate::update::temp_dir().join(&info.asset_name);
        let (tx, rx) = std::sync::mpsc::channel();
        self.update.rx = Some(rx);
        let path = dest.clone();
        std::thread::spawn(move || {
            match crate::update::download(&info, &path, &tx) {
                Ok(()) => {
                    let _ = tx.send(crate::update::UpdateEvent::Ready(info));
                }
                Err(e) => {
                    let _ = tx.send(crate::update::UpdateEvent::Error(e));
                }
            }
        });
        ctx.request_repaint();
    }

    /// Lance le helper qui installera la mise à jour après fermeture.
    pub fn install_update(&mut self, ctx: &egui::Context) {
        let Some(path) = self.update.downloaded.clone() else {
            return;
        };
        let mode = if self.update.info.as_ref().map(|i| {
            i.asset_name.eq_ignore_ascii_case("WhyFiles-Setup.exe")
        }).unwrap_or(false)
        {
            "setup"
        } else {
            "portable"
        };
        match crate::update::launch_apply(&path, mode) {
            Ok(()) => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.update.error = Some(e),
        }
    }

    fn auto_tick(&mut self, ctx: &egui::Context) {
        if !self.cfg.auto_watch || self.busy.is_some() {
            return;
        }
        let now = Instant::now();
        if now.duration_since(self.auto_last_check) < Duration::from_secs(4) {
            ctx.request_repaint_after(Duration::from_secs(4));
            return;
        }
        self.auto_last_check = now;
        let folder = self
            .cfg
            .auto_folder
            .clone()
            .unwrap_or_else(|| self.current_dir());
        if !folder.is_dir() {
            return;
        }
        let interval = Duration::from_secs(self.cfg.auto_interval_mins.max(1) * 60);
        let periodic_due = now.duration_since(self.auto_last_run) >= interval;
        let count = fsutil::count_root_files(&folder);
        if count == 0 {
            self.auto_last_count = 0;
            if periodic_due {
                self.auto_last_run = now;
            }
            return;
        }
        if now < self.auto_cooldown_until {
            return;
        }
        let threshold_hit = count >= self.cfg.auto_threshold && count != self.auto_last_count;
        if threshold_hit || periodic_due {
            self.auto_last_count = count;
            self.auto_last_run = now;
            self.start_sort(ctx, folder, true);
        }
    }

    // -----------------------------------------------------------------------
    // Raccourcis clavier
    // -----------------------------------------------------------------------
    fn handle_keys(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        use egui::Key;
        let (
            enter,
            del,
            f2,
            f5,
            backspace,
            ctrl,
            shift,
            alt,
            key_l,
            key_f,
            key_a,
            key_t,
            key_w,
            key_n,
            left,
            right,
            escape,
            mouse_back,
            mouse_forward,
        ) = ctx.input(|i| {
            (
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::Delete),
                i.key_pressed(Key::F2),
                i.key_pressed(Key::F5),
                i.key_pressed(Key::Backspace),
                i.modifiers.command,
                i.modifiers.shift,
                i.modifiers.alt,
                i.key_pressed(Key::L),
                i.key_pressed(Key::F),
                i.key_pressed(Key::A),
                i.key_pressed(Key::T),
                i.key_pressed(Key::W),
                i.key_pressed(Key::N),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::Escape),
                i.pointer.button_pressed(egui::PointerButton::Extra1),
                i.pointer.button_pressed(egui::PointerButton::Extra2),
            )
        });

        if escape {
            if self.plan.is_some() {
                self.plan = None;
            }
            self.tabs[self.active].selection.clear();
            self.path_edit = None;
            self.drag_paths.clear();
            self.drop_target = None;
            return;
        }
        if self.plan.is_some() || self.settings_open || self.renaming.is_some() || self.deleting.is_some() {
            return;
        }
        // Boutons lateraux de la souris : precedent / suivant.
        if mouse_back {
            let i = self.active;
            self.history_tab(i, -1);
            return;
        }
        if mouse_forward {
            let i = self.active;
            self.history_tab(i, 1);
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }

        if ctrl && key_l {
            self.path_edit = Some(self.current_dir().to_string_lossy().to_string());
            self.path_edit_focus = true;
            return;
        }
        if ctrl && key_f {
            self.filter_focus = true;
            return;
        }
        if ctrl && key_a {
            self.select_all();
            return;
        }
        if ctrl && key_t {
            actions.push(Action::NewTab);
            return;
        }
        if ctrl && key_w {
            actions.push(Action::CloseTab(self.active));
            return;
        }
        if ctrl && shift && key_n {
            actions.push(Action::NewFolder);
            return;
        }
        if alt && left {
            let i = self.active;
            self.history_tab(i, -1);
            return;
        }
        if alt && right {
            let i = self.active;
            self.history_tab(i, 1);
            return;
        }
        if f5 {
            actions.push(Action::Refresh);
            return;
        }
        if backspace {
            actions.push(Action::Navigate(
                self.current_dir()
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| self.current_dir()),
            ));
            return;
        }
        if enter {
            if let Some(p) = self.first_selected() {
                actions.push(Action::Open(p));
            }
            return;
        }
        if del {
            let sel: Vec<PathBuf> = self.selected_entries().into_iter().map(|e| e.path).collect();
            if !sel.is_empty() {
                if shift {
                    actions.push(Action::Delete(sel));
                } else {
                    actions.push(Action::Trash(sel));
                }
            }
            return;
        }
        if f2 {
            if let Some(p) = self.first_selected() {
                actions.push(Action::Rename(p));
            }
        }
    }

    // -----------------------------------------------------------------------
    // Actions
    // -----------------------------------------------------------------------
    /// Affiche un élément dans whyfiles : navigue vers son dossier puis le
    /// sélectionne. Aucune fenêtre de l'explorateur Windows n'est ouverte.
    fn reveal_in_app(&mut self, path: &Path) {
        let dir = if path.is_dir() {
            path.to_path_buf()
        } else {
            path.parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| path.to_path_buf())
        };
        if !dir.is_dir() {
            return;
        }
        let i = self.active;
        if self.tabs.get(i).map(|t| t.path != dir).unwrap_or(true) {
            self.navigate_tab(i, dir, true);
        }
        if path.is_file() {
            if let Some(t) = self.tabs.get_mut(i) {
                t.selection.clear();
                t.selection.insert(path.to_path_buf());
                t.anchor = Some(path.to_path_buf());
            }
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Navigate(path) => {
                if path.is_file() {
                    self.apply(ctx, Action::Open(path));
                } else {
                    let i = self.active;
                    self.navigate_tab(i, path, true);
                }
            }
            Action::Open(path) => {
                if path.is_dir() {
                    let i = self.active;
                    self.navigate_tab(i, path, true);
                } else if let Err(e) = open::that(&path) {
                    self.set_notice(
                        ctx,
                        "Ouverture impossible",
                        format!("{} : {e}", path.display()),
                        true,
                    );
                }
            }
            Action::OpenWith(path) => {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("rundll32.exe")
                        .arg("shell32.dll,OpenAs_RunDLL")
                        .arg(&path)
                        .creation_flags(0x08000000)
                        .spawn();
                }
            }
            Action::CopyPath(path) => {
                ctx.copy_text(path.to_string_lossy().to_string());
                self.set_notice(ctx, "Chemin copié", path.display().to_string(), false);
            }
            Action::Rename(path) => {
                if let Some(name) = path.file_name() {
                    let value = name.to_string_lossy().to_string();
                    self.renaming = Some(RenameState {
                        path,
                        value,
                        focus: true,
                    });
                }
            }
            Action::Delete(paths) => {
                self.deleting = Some(DeleteState { paths });
            }
            Action::Trash(paths) => self.trash_paths(ctx, &paths),
            Action::Extract(path) => self.extract_zip(ctx, &path),
            Action::MoveTo(paths) => {
                self.move_to_dialog(ctx, paths);
            }
            Action::NewFolder => {
                let dir = self.current_dir();
                let target = fsutil::unique_target(&dir, "Nouveau dossier");
                match fs::create_dir(&target) {
                    Ok(()) => {
                        self.reload_active();
                        self.renaming = Some(RenameState {
                            value: target
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| "Nouveau dossier".into()),
                            path: target,
                            focus: true,
                        });
                    }
                    Err(e) => self.set_notice(
                        ctx,
                        "Création impossible",
                        e.to_string(),
                        true,
                    ),
                }
            }
            Action::Refresh => {
                self.reload_active();
            }
            Action::SortAi(path) => {
                self.start_sort(ctx, path, false);
            }
            Action::UndoSort => self.undo_last(ctx),
            Action::OpenSettings => {
                self.settings_open = true;
            }
            Action::NewTab => {
                self.new_tab(None);
            }
            Action::NewTabAt(path) => {
                self.new_tab(Some(path));
            }
            Action::CloseTab(i) => self.close_tab(i),
            Action::Pin(path) => self.toggle_pin(path),
            Action::Unpin(path) => self.toggle_pin(path),
            Action::SetAuto(path, on) => {
                self.cfg.auto_watch = on;
                if on {
                    self.cfg.auto_folder = Some(path.clone());
                    self.auto_last_count = fsutil::count_root_files(&path);
                    self.auto_last_check = Instant::now();
                    self.set_notice(
                        ctx,
                        "Tri automatique activé",
                        format!(
                            "whyfiles surveille {} et rangera les nouveaux fichiers dès qu'il y en aura {}.",
                            path.display(),
                            self.cfg.auto_threshold
                        ),
                        false,
                    );
                } else {
                    self.set_notice(
                        ctx,
                        "Tri automatique désactivé",
                        "Les nouveaux fichiers ne seront plus rangés automatiquement.",
                        false,
                    );
                }
                self.dirty = true;
            }
            Action::TogglePreview => {
                self.cfg.show_preview = !self.cfg.show_preview;
                self.dirty = true;
            }
            Action::Reveal(path) => self.reveal_in_app(&path),
            Action::About => {
                self.about_open = true;
            }
        }
    }
}

fn show_from_tray(t: &TrayState) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let raw = t.hwnd.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let h = raw as HWND;
    let (x, y) = {
        let p = t.saved_pos.lock().unwrap();
        *p
    };
    // Position de secours si elle n'a jamais été mémorisée.
    let (x, y) = if x < -10_000 || y < -10_000 {
        (120, 90)
    } else {
        (x, y)
    };
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(
            h,
            GWL_EXSTYLE,
            (ex | WS_EX_APPWINDOW as isize) & !(WS_EX_TOOLWINDOW as isize),
        );
        SetWindowPos(
            h,
            std::ptr::null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        ShowWindow(h, SW_RESTORE);
        SetForegroundWindow(h);
    }
}

fn hide_to_tray(t: &TrayState) {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let raw = t.hwnd.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let h = raw as HWND;
    unsafe {
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(h, &mut r) != 0 {
            if let Ok(mut p) = t.saved_pos.lock() {
                *p = (r.left, r.top);
            }
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(
            h,
            GWL_EXSTYLE,
            (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize),
        );
        // On ne cache pas la fenêtre (Windows cesserait de la repeindre, donc
        // le tri automatique et le tray ne répondraient plus) : on la déplace
        // hors écran en la retirant de la barre des tâches.
        SetWindowPos(
            h,
            std::ptr::null_mut(),
            -32000,
            -32000,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

fn build_tray(ctx: egui::Context) -> Option<TrayState> {
    use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
    let menu = Menu::new();
    let open = MenuItem::new("Ouvrir whyfiles", true, None);
    let quit = MenuItem::new("Quitter whyfiles", true, None);
    menu.append(&open).ok()?;
    let _ = menu.append(&PredefinedMenuItem::separator());
    menu.append(&quit).ok()?;
    let rgba = icon::rgba(32);
    let icon = tray_icon::Icon::from_rgba(rgba, 32, 32).ok()?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_tooltip("whyfiles — l'agent IA continue en arrière-plan")
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .build()
        .ok()?;

    let show_flag = Arc::new(AtomicBool::new(false));
    let quit_flag = Arc::new(AtomicBool::new(false));
    let hwnd = Arc::new(AtomicIsize::new(0));
    let saved_pos = Arc::new(Mutex::new((0, 0)));
    let show = show_flag.clone();
    let quit_flag_thread = quit_flag.clone();
    let open_id = open.id().clone();
    let quit_id = quit.id().clone();
    let ctx_thread = ctx.clone();

    // Les événements du menu sont lus dans leur propre thread : même quand la
    // fenêtre est masquée (donc sans boucle de rendu), « Ouvrir » et « Quitter »
    // fonctionnent toujours et réveillent l'interface.
    std::thread::spawn(move || {
        use tray_icon::menu::MenuEvent;
        loop {
            match MenuEvent::receiver().recv_timeout(Duration::from_millis(250)) {
                Ok(ev) if ev.id == open_id => {
                    show.store(true, Ordering::SeqCst);
                    ctx_thread.request_repaint();
                }
                Ok(ev) if ev.id == quit_id => {
                    quit_flag_thread.store(true, Ordering::SeqCst);
                    ctx_thread.request_repaint();
                }
                Ok(_) => {}
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
            }
            // Relancer l'application (raccourci) dépose cette demande.
            if crate::instance::consume_show() {
                show.store(true, Ordering::SeqCst);
                ctx_thread.request_repaint();
            }
        }
    });

    Some(TrayState {
        _icon: tray,
        show_flag,
        quit_flag,
        hwnd,
        saved_pos,
    })
}

// ---------------------------------------------------------------------------
// Boucle principale
// ---------------------------------------------------------------------------
impl eframe::App for WhyFiles {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Mémorise le handle natif pour pouvoir réafficher la fenêtre depuis le tray.
        if let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(frame) {
            if let raw_window_handle::RawWindowHandle::Win32(w) = handle.as_raw() {
                if let Some(t) = &self.tray {
                    t.hwnd.store(w.hwnd.get(), Ordering::SeqCst);
                }
            }
        }
        self.handle_agent_events(ctx);
        self.handle_whycode_events(ctx);
        self.poll_tray(ctx);
        self.update_tick(ctx);

        if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
            let size = [rect.width(), rect.height()];
            if (self.cfg.window_size[0] - size[0]).abs() > 1.0
                || (self.cfg.window_size[1] - size[1]).abs() > 1.0
            {
                self.cfg.window_size = size;
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            self.sync_session();
            self.dirty = true;
            if !self.quitting && self.cfg.close_to_tray && self.tray.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if let Some(t) = &self.tray {
                    hide_to_tray(t);
                }
                if !self.hidden_to_tray {
                    self.hidden_to_tray = true;
                }
            }
        }
        if self.hidden_to_tray {
            ctx.request_repaint_after(Duration::from_secs(2));
        }

        let now = now_secs();
        if let Some(n) = &self.notice {
            if now >= n.until {
                self.notice = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }

        let mut actions: Vec<Action> = Vec::new();
        self.handle_keys(ctx, &mut actions);
        self.auto_tick(ctx);

        if !self.drag_paths.is_empty() {
            self.drop_target = None;
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }

        self.draw_menus(ctx, &mut actions);
        self.draw_toolbar(ctx, &mut actions);
        self.draw_sidebar(ctx, &mut actions);
        self.draw_preview(ctx, &mut actions);
        self.draw_status(ctx);
        self.draw_central(ctx, &mut actions);

        self.draw_plan(ctx);
        self.draw_settings(ctx);
        self.draw_whycode(ctx);
        self.draw_dialogs(ctx, &mut actions);
        self.draw_picker(ctx);
        self.draw_about(ctx);
        self.draw_busy(ctx);
        self.draw_notice(ctx);

        self.draw_drag_ghost(ctx);
        if !self.drag_paths.is_empty() && ctx.input(|i| i.pointer.any_released()) {
            self.finish_drag(ctx);
        }

        for action in actions {
            self.apply(ctx, action);
        }

        if self.last_config_save.elapsed() >= Duration::from_secs(2) {
            self.sync_session();
        }
        if self.dirty && self.last_config_save.elapsed() >= Duration::from_millis(500) {
            if self.cfg.save().is_ok() {
                self.dirty = false;
                self.last_config_save = Instant::now();
            }
        }

        if self.cfg.auto_watch {
            ctx.request_repaint_after(Duration::from_secs(4));
        }
        if self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.whycode.as_ref().map(|w| w.busy).unwrap_or(false) {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
        if !self.drag_paths.is_empty() {
            ctx.request_repaint();
        }
    }
}

// ---------------------------------------------------------------------------
// Utilitaires
// ---------------------------------------------------------------------------
fn clock() -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    format!("{:02}:{:02}:{:02}", now.hour(), now.minute(), now.second())
}

fn now_secs() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn clean_input_path(path: &Path) -> PathBuf {
    let s = path.to_string_lossy().trim().trim_matches('"').to_string();
    if s.is_empty() {
        return path.to_path_buf();
    }
    let expanded = if let Some(rest) = s.strip_prefix("~/") {
        std::env::var("USERPROFILE")
            .map(|h| format!("{h}\\{rest}"))
            .unwrap_or(s)
    } else {
        s
    };
    PathBuf::from(expanded)
}

pub fn setup_style(ctx: &egui::Context, cfg: &Config) {
    let p = crate::ui::theme::apply(cfg);
    use egui::{FontFamily, FontId, TextStyle};

    // Police native Windows + police de symboles en secours. Segoe UI Symbol
    // fournit les flèches, engrenage, étoiles et coches utilisés dans l'interface
    // (la police par défaut d'egui n'en contient qu'une partie).
    let mut fonts = egui::FontDefinitions::default();
    if let Ok(bytes) = fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe".to_owned(), egui::FontData::from_owned(bytes));
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "segoe".to_owned());
    }
    if let Ok(bytes) = fs::read("C:\\Windows\\Fonts\\seguisym.ttf") {
        fonts
            .font_data
            .insert("seguisym".to_owned(), egui::FontData::from_owned(bytes));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            if let Some(list) = fonts.families.get_mut(&family) {
                list.push("seguisym".to_owned());
            }
        }
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.interact_size.y = 24.0;
    style.spacing.scroll.bar_width = 10.0;

    let mut v = if p.bg.r() > 128 {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.row_alt;
    v.override_text_color = Some(p.text);
    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.bg_fill = p.button;
    v.widgets.inactive.weak_bg_fill = p.button;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.rounding = 5.0.into();
    v.widgets.hovered.bg_fill = p.button_hover;
    v.widgets.hovered.weak_bg_fill = p.button_hover;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.rounding = 5.0.into();
    v.widgets.active.bg_fill = p.accent_dark;
    v.widgets.active.weak_bg_fill = p.accent_dark;
    v.widgets.active.rounding = 5.0.into();
    v.selection.bg_fill = p.sel;
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.hyperlink_color = p.accent;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_rounding = 8.0.into();
    v.menu_rounding = 6.0.into();
    style.visuals = v;

    style.text_styles = [
        (TextStyle::Heading, FontId::new(17.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
        (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
    ]
    .into();
    ctx.set_style(style);
}

pub fn elide(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn accent_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text.into())
            .strong()
            .color(Color32::from_rgb(12, 30, 42)),
    )
    .fill(crate::ui::theme::p().accent)
    .rounding(6.0)
}

pub fn paint_entry_icon(painter: &egui::Painter, rect: egui::Rect, entry: &Entry) {
    let color = entry.category_color();
    if entry.is_dir {
        let body = egui::Rect::from_min_max(
            rect.min + egui::vec2(0.0, rect.height() * 0.18),
            rect.max - egui::vec2(rect.width() * 0.02, rect.height() * 0.04),
        );
        let tab = egui::Rect::from_min_size(
            body.min + egui::vec2(rect.width() * 0.06, -rect.height() * 0.10),
            egui::vec2(rect.width() * 0.46, rect.height() * 0.18),
        );
        painter.rect_filled(tab, 1.5, color);
        painter.rect_filled(body, 2.5, color);
        let shine = egui::Rect::from_min_size(
            body.min + egui::vec2(2.0, 1.5),
            egui::vec2(body.width() - 4.0, 2.0),
        );
        painter.rect_filled(shine, 1.0, Color32::from_white_alpha(40));
    } else {
        let r = egui::Rect::from_min_max(
            rect.min + egui::vec2(rect.width() * 0.12, rect.height() * 0.04),
            rect.max - egui::vec2(rect.width() * 0.12, rect.height() * 0.03),
        );
        painter.rect_filled(r, 2.5, Color32::from_rgb(48, 54, 60));
        painter.rect_stroke(r, 2.5, Stroke::new(1.0, color));
        let band = egui::Rect::from_min_size(r.min, egui::vec2(r.width(), r.height() * 0.22));
        painter.rect_filled(band, 2.5, color);
        let label = if entry.ext.is_empty() {
            "?".to_string()
        } else {
            entry.ext.chars().take(3).collect::<String>().to_uppercase()
        };
        if r.height() >= 16.0 {
            painter.text(
                r.center() + egui::vec2(0.0, r.height() * 0.10),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(7.5),
                Color32::from_rgb(235, 240, 244),
            );
        }
    }
}

pub struct Cols {
    pub kind_x: f32,
    pub size_x: f32,
    pub date_x: f32,
    pub show_kind: bool,
    pub show_date: bool,
    pub name_width: f32,
}

pub fn table_cols(width: f32) -> Cols {
    let show_date = width >= 640.0;
    let show_kind = width >= 520.0;
    let date_x = width - 132.0;
    let size_x = if show_date { date_x - 84.0 } else { width - 84.0 };
    let kind_x = size_x - 150.0;
    Cols {
        kind_x,
        size_x,
        date_x,
        show_kind: show_kind && kind_x > 190.0,
        show_date,
        name_width: (if show_kind { kind_x } else { size_x }) - 40.0,
    }
}
