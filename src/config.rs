use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_URL: &str = "https://integrate.api.nvidia.com/v1/chat/completions";
pub const DEFAULT_MODEL: &str = "nvidia/nemotron-3.5-super-vl-120b-a12b";
pub const REPO_SLUG: &str = "IXARX-nice/whyfiles";

/// Palette du thème personnalisé, stockée en hexadécimal `#RRGGBB`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct ThemeColors {
    pub bg: String,
    pub panel: String,
    pub header: String,
    pub sidebar: String,
    pub row_alt: String,
    pub border: String,
    pub text: String,
    pub dim: String,
    pub accent: String,
    pub accent_dark: String,
    pub button: String,
    pub button_hover: String,
    pub sel: String,
    pub green: String,
    pub red: String,
    pub amber: String,
}

impl Default for ThemeColors {
    fn default() -> Self {
        Self {
            bg: "#1B1E20".into(),
            panel: "#232629".into(),
            header: "#2B2F33".into(),
            sidebar: "#1F2225".into(),
            row_alt: "#1E2124".into(),
            border: "#32383D".into(),
            text: "#EFF0F1".into(),
            dim: "#9AA3AB".into(),
            accent: "#3DAEE9".into(),
            accent_dark: "#2980B9".into(),
            button: "#2E3237".into(),
            button_hover: "#3A4046".into(),
            sel: "#28587A".into(),
            green: "#50C47E".into(),
            red: "#EA6E64".into(),
            amber: "#E2B05C".into(),
        }
    }
}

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
    /// Clé en mémoire uniquement : jamais sérialisée. Voir `secrets.rs`.
    #[serde(skip)]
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
    /// Mode explicite : "system", "light" ou "dark".
    pub theme_mode: String,
    /// Palette complète du thème « personnalisé ».
    pub theme_custom: ThemeColors,
    pub dark: bool,
    pub show_preview: bool,
    pub show_hidden: bool,
    pub folders_first: bool,
    /// Affichage des fichiers : "details", "compact", "grid".
    pub view_mode: String,
    /// Tri : "name", "size", "kind", "modified".
    pub sort_key: String,
    pub sort_desc: bool,
    pub pinned: Vec<PathBuf>,
    pub last_folder: Option<PathBuf>,
    /// Onglets ouverts à la fermeture, restaurés au démarrage.
    pub open_tabs: Vec<PathBuf>,
    pub active_tab: usize,
    pub window_size: [f32; 2],

    // --- Mises à jour ---
    pub update_auto_check: bool,
    pub update_last_check: i64,
    pub update_etag: String,
    pub notify_updates: bool,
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
            theme_mode: "dark".into(),
            theme_custom: ThemeColors::default(),
            dark: true,
            show_preview: true,
            show_hidden: false,
            folders_first: true,
            view_mode: "details".into(),
            sort_key: "name".into(),
            sort_desc: false,
            pinned: Vec::new(),
            last_folder: None,
            open_tabs: Vec::new(),
            active_tab: 0,
            window_size: [1190.0, 760.0],
            update_auto_check: true,
            update_last_check: 0,
            update_etag: String::new(),
            notify_updates: true,
        }
    }
}

impl Config {
    fn path() -> PathBuf {
        data_dir().join("config.json")
    }

    pub fn load() -> Self {
        let raw = fs::read_to_string(Self::path()).ok();
        let clean = raw
            .as_deref()
            .map(|s| s.trim_start_matches('\u{feff}').to_string());
        let mut cfg: Self = clean
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        cfg.migrate();

        // Ancienne clé en clair : on la lit avant que serde ne l'ignore.
        let legacy_key = clean.as_deref().and_then(|s| {
            serde_json::from_str::<serde_json::Value>(s)
                .ok()
                .and_then(|v| {
                    v.get("api_key")
                        .and_then(|k| k.as_str())
                        .map(|k| k.trim().to_string())
                })
                .filter(|k| !k.is_empty())
        });

        let stored = crate::secrets::load();
        let mut key = if stored.is_empty() {
            legacy_key.clone().unwrap_or_default()
        } else {
            stored
        };
        if !key.is_empty() && !crate::secrets::exists() {
            let _ = crate::secrets::save(&key);
        }
        if legacy_key.is_some() {
            // Réécrit la config sans le champ api_key en clair.
            let _ = Self::write_config(&cfg);
        }
        if let Ok(env_key) = std::env::var("NVIDIA_API_KEY") {
            if !env_key.trim().is_empty() {
                key = env_key.trim().to_string();
            }
        }
        cfg.api_key = key;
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
        if !matches!(self.theme_mode.as_str(), "system" | "light" | "dark" | "custom") {
            self.theme_mode = if self.follow_system_theme {
                "system".into()
            } else if crate::ui::theme::preset_is_light(&self.theme) {
                "light".into()
            } else {
                "dark".into()
            };
        }
        // Ancienne case « suivre Windows » : elle pilote désormais le mode.
        if self.follow_system_theme && self.theme_mode != "custom" {
            self.theme_mode = "system".into();
        }
        if !self.accent.trim().is_empty() {
            let a = self.accent.trim().trim_start_matches('#');
            if a.len() != 6 || !a.chars().all(|c| c.is_ascii_hexdigit()) {
                self.accent.clear();
            }
        }
        if !matches!(self.view_mode.as_str(), "details" | "compact" | "grid") {
            self.view_mode = "details".into();
        }
        if !matches!(
            self.sort_key.as_str(),
            "name" | "size" | "kind" | "modified"
        ) {
            self.sort_key = "name".into();
        }
        if self.open_tabs.len() > 20 {
            self.open_tabs.truncate(20);
        }
        self.active_tab = self.active_tab.min(self.open_tabs.len().saturating_sub(1));
        if self.window_size[0] < 640.0 || self.window_size[1] < 400.0 {
            self.window_size = [1190.0, 760.0];
        }
    }

    fn write_config(cfg: &Config) -> std::io::Result<()> {
        let s = serde_json::to_string_pretty(cfg).unwrap_or_else(|_| "{}".into());
        let path = Self::path();
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, s)?;
        let _ = fs::remove_file(&path);
        fs::rename(&tmp, &path)
    }

    pub fn save(&self) -> std::io::Result<()> {
        Self::write_config(self)?;
        crate::secrets::save(&self.api_key).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::Other, e)
        })
    }

    pub fn model_label(&self) -> String {
        MODELS
            .iter()
            .find(|(id, _)| *id == self.model)
            .map(|(_, label)| (*label).to_string())
            .unwrap_or_else(|| self.model.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn stored_key_decrypts_from_dpapi() {
        let cfg = Config::load();
        assert!(
            !cfg.api_key.trim().is_empty(),
            "aucune clé lisible dans secrets.bin (ou NVIDIA_API_KEY)"
        );
        assert!(cfg.api_key.trim().starts_with("nvapi-"));
    }

    #[test]
    fn api_key_is_never_serialized() {
        let mut cfg = Config::default();
        cfg.api_key = "nvapi-secret-test".into();
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(!json.contains("api_key"));
        assert!(!json.contains("nvapi-secret-test"));
    }

    #[test]
    fn display_settings_roundtrip() {
        let mut cfg = Config::default();
        cfg.view_mode = "grid".into();
        cfg.sort_key = "size".into();
        cfg.sort_desc = true;
        cfg.open_tabs = vec![PathBuf::from("C:\\Windows")];
        cfg.active_tab = 0;
        let json = serde_json::to_string(&cfg).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back.view_mode, "grid");
        assert_eq!(back.sort_key, "size");
        assert!(back.sort_desc);
        assert_eq!(back.open_tabs.len(), 1);
    }

    #[test]
    fn invalid_display_value_falls_back() {
        let mut cfg = Config::default();
        cfg.view_mode = "bogus".into();
        cfg.sort_key = "bogus".into();
        cfg.window_size = [10.0, 10.0];
        cfg.migrate();
        assert_eq!(cfg.view_mode, "details");
        assert_eq!(cfg.sort_key, "name");
        assert_eq!(cfg.window_size, [1190.0, 760.0]);
    }
}
