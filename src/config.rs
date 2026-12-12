use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_URL: &str = "https://integrate.api.nvidia.com/v1/chat/completions";
pub const DEFAULT_MODEL: &str = "nvidia/nemotron-3.5-super-vl-120b-a12b";

/// Modeles NVIDIA NIM proposes dans les parametres.
/// Liste verifiee sur l'API NVIDIA (catalogue 2026) ; l'ancien catalogue
/// Llama 3.1/3.3 n'est plus servi et renvoyait des erreurs 404.
pub const MODELS: &[(&str, &str)] = &[
    (
        "nvidia/nemotron-3.5-super-vl-120b-a12b",
        "Nemotron 3.5 Super VL 120B — recommandé (rapide et fiable)",
    ),
    (
        "nvidia/nemotron-3-ultra-550b-a55b",
        "Nemotron 3 Ultra 550B — très puissant",
    ),
    (
        "nvidia/nemotron-3.5-lightning-30b-a3b",
        "Nemotron 3.5 Lightning 30B — très rapide",
    ),
    (
        "nvidia/nemotron-3-nano-omni-30b-a3b-reasoning",
        "Nemotron 3 Nano Omni 30B — raisonnement",
    ),
];

/// Anciens identifiants qui ne fonctionnent plus chez NVIDIA. Une config
/// existante est migree automatiquement vers le modele recommande.
const OBSOLETE_MODELS: &[&str] = &[
    "meta/llama-3.3-70b-instruct",
    "meta/llama-3.1-8b-instruct",
    "meta/llama-3.1-70b-instruct",
    "nvidia/llama-3.1-nemotron-70b-instruct",
    "mistralai/mistral-small-24b-instruct",
    "qwen/qwen2.5-72b-instruct",
    "microsoft/phi-3-medium-128k-instruct",
    "google/gemma-2-27b-it",
    "deepseek-ai/deepseek-r1",
];

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData\\Roaming"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("whyfiles");
    let _ = fs::create_dir_all(&dir);
    dir
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    // --- IA NVIDIA NIM ---
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    /// true = deplacer, false = copier
    pub move_files: bool,
    /// Envoyer un court extrait du contenu des fichiers texte au modele
    pub include_snippets: bool,
    pub notify: bool,

    // --- Tri automatique ---
    pub auto_watch: bool,
    pub auto_folder: Option<PathBuf>,
    pub auto_threshold: usize,
    pub auto_delay_secs: u64,
    /// Intervalle du tri periodique (en minutes).
    pub auto_interval_mins: u64,
    /// true = le tri automatique applique le plan sans confirmation.
    pub auto_apply: bool,

    // --- WhyCode ---
    pub code_workspace: Option<PathBuf>,
    /// true = WhyCode ecrit les fichiers sans demander de confirmation.
    pub code_auto_apply: bool,
    /// Afficher la reflexion du modele en direct dans WhyCode.
    pub code_show_thinking: bool,
    /// Reduire automatiquement WhyCode au demarrage d'une tache.
    pub code_minimize_auto: bool,
    /// Autoriser l'outil terminal (commande avec validation manuelle).
    pub code_allow_terminal: bool,
    /// Notification Windows a la fin d'une tache WhyCode.
    pub notify_whycode: bool,
    /// Notification Windows a la fin du tri (manuel ou automatique).
    pub notify_sort: bool,

    // --- Apparence / comportement ---
    pub close_to_tray: bool,
    /// Identifiant du theme (voir ui::theme::THEMES).
    pub theme: String,
    /// Couleur d'accent "#RRGGBB" ; vide = accent du theme.
    pub accent: String,
    /// Suivre le mode clair/sombre de Windows.
    pub follow_system_theme: bool,
    pub dark: bool,
    pub show_preview: bool,
    pub show_hidden: bool,
    pub folders_first: bool,
    pub pinned: Vec<PathBuf>,
    pub last_folder: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            model: DEFAULT_MODEL.to_string(),
            base_url: DEFAULT_URL.to_string(),
            move_files: true,
            include_snippets: true,
            notify: true,
            auto_watch: false,
            auto_folder: None,
            auto_threshold: 5,
            auto_delay_secs: 20,
            auto_interval_mins: 10,
            auto_apply: true,
            code_workspace: None,
            code_auto_apply: true,
            code_show_thinking: true,
            code_minimize_auto: false,
            code_allow_terminal: false,
            notify_whycode: true,
            notify_sort: true,
            close_to_tray: true,
            theme: "breeze_dark".to_string(),
            accent: String::new(),
            follow_system_theme: false,
            dark: true,
            show_preview: true,
            show_hidden: false,
            folders_first: true,
            pinned: Vec::new(),
            last_folder: None,
        }
    }
}

impl Config {
    fn path() -> PathBuf {
        data_dir().join("config.json")
    }

    pub fn load() -> Self {
        let mut cfg = match fs::read_to_string(Self::path()) {
            Ok(s) => {
                let clean = s.trim_start_matches('\u{feff}');
                serde_json::from_str(clean).unwrap_or_default()
            }
            Err(_) => Self::default(),
        };
        cfg.migrate();
        cfg
    }

    /// Repare les configurations issues des anciennes versions : modeles
    /// disparus du catalogue NVIDIA, URL vide, seuils aberrants.
    pub fn migrate(&mut self) {
        if self.model.trim().is_empty()
            || OBSOLETE_MODELS
                .iter()
                .any(|m| m.eq_ignore_ascii_case(self.model.trim()))
        {
            self.model = DEFAULT_MODEL.to_string();
        }
        if self.base_url.trim().is_empty() {
            self.base_url = DEFAULT_URL.to_string();
        }
        self.auto_threshold = self.auto_threshold.clamp(1, 50);
        if self.auto_delay_secs < 5 {
            self.auto_delay_secs = 20;
        }
        self.auto_interval_mins = self.auto_interval_mins.clamp(1, 1440);
        if !crate::ui::theme::is_known(&self.theme) {
            self.theme = "breeze_dark".to_string();
        }
        if !self.accent.trim().is_empty() {
            let a = self.accent.trim().trim_start_matches('#');
            if a.len() != 6 || !a.chars().all(|c| c.is_ascii_hexdigit()) {
                self.accent.clear();
            }
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let s = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into());
        fs::write(Self::path(), s)
    }

    pub fn model_label(&self) -> String {
        MODELS
            .iter()
            .find(|(id, _)| *id == self.model)
            .map(|(_, label)| (*label).to_string())
            .unwrap_or_else(|| self.model.clone())
    }
}
