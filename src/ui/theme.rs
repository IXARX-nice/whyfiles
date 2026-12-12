//! Thèmes de whyfiles : palettes complètes, accent personnalisable et suivi
//! du thème clair/sombre de Windows. Toute l'interface lit les couleurs via
//! `theme::p()`, ce qui permet de changer de thème sans redémarrer.

use crate::config::Config;
use eframe::egui::Color32;
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub header: Color32,
    pub sidebar: Color32,
    pub row_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub accent_dark: Color32,
    pub button: Color32,
    pub button_hover: Color32,
    pub sel: Color32,
    pub green: Color32,
    pub red: Color32,
    pub amber: Color32,
}

/// (identifiant stocké, libellé affiché)
pub const THEMES: &[(&str, &str)] = &[
    ("breeze_dark", "Breeze sombre (par défaut)"),
    ("breeze_light", "Breeze clair"),
    ("nord", "Nord"),
    ("dracula", "Dracula"),
    ("solarized_light", "Solarized clair"),
    ("contrast", "Contraste élevé"),
    ("custom", "Personnalisé"),
];

/// Vrai pour les thèmes à fond clair.
pub fn preset_is_light(id: &str) -> bool {
    matches!(id, "breeze_light" | "solarized_light")
}

fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Palette {
    fn breeze_dark() -> Self {
        Self {
            bg: rgb(27, 30, 32),
            panel: rgb(35, 38, 41),
            header: rgb(43, 47, 51),
            sidebar: rgb(31, 34, 37),
            row_alt: rgb(30, 33, 36),
            border: rgb(50, 56, 61),
            text: rgb(239, 240, 241),
            dim: rgb(154, 163, 171),
            accent: rgb(61, 174, 233),
            accent_dark: rgb(41, 128, 185),
            button: rgb(46, 50, 55),
            button_hover: rgb(58, 64, 70),
            sel: rgb(40, 88, 122),
            green: rgb(80, 196, 126),
            red: rgb(234, 110, 100),
            amber: rgb(226, 176, 92),
        }
    }

    fn breeze_light() -> Self {
        Self {
            bg: rgb(244, 246, 248),
            panel: rgb(252, 253, 254),
            header: rgb(232, 236, 240),
            sidebar: rgb(238, 241, 244),
            row_alt: rgb(247, 249, 251),
            border: rgb(205, 212, 219),
            text: rgb(31, 36, 41),
            dim: rgb(96, 106, 116),
            accent: rgb(22, 128, 196),
            accent_dark: rgb(14, 96, 152),
            button: rgb(233, 237, 241),
            button_hover: rgb(219, 226, 233),
            sel: rgb(198, 224, 242),
            green: rgb(32, 145, 82),
            red: rgb(192, 54, 47),
            amber: rgb(168, 118, 22),
        }
    }

    fn nord() -> Self {
        Self {
            bg: rgb(36, 41, 51),
            panel: rgb(46, 52, 64),
            header: rgb(59, 66, 82),
            sidebar: rgb(40, 46, 58),
            row_alt: rgb(43, 49, 61),
            border: rgb(76, 86, 106),
            text: rgb(236, 239, 244),
            dim: rgb(160, 170, 186),
            accent: rgb(136, 192, 208),
            accent_dark: rgb(94, 129, 172),
            button: rgb(59, 66, 82),
            button_hover: rgb(76, 86, 106),
            sel: rgb(67, 96, 128),
            green: rgb(163, 190, 140),
            red: rgb(191, 97, 106),
            amber: rgb(235, 203, 139),
        }
    }

    fn dracula() -> Self {
        Self {
            bg: rgb(40, 42, 54),
            panel: rgb(48, 50, 64),
            header: rgb(56, 58, 74),
            sidebar: rgb(44, 46, 59),
            row_alt: rgb(45, 47, 60),
            border: rgb(68, 71, 90),
            text: rgb(248, 248, 242),
            dim: rgb(162, 166, 190),
            accent: rgb(139, 233, 253),
            accent_dark: rgb(98, 114, 164),
            button: rgb(68, 71, 90),
            button_hover: rgb(80, 84, 106),
            sel: rgb(68, 71, 120),
            green: rgb(80, 250, 123),
            red: rgb(255, 85, 85),
            amber: rgb(241, 250, 140),
        }
    }

    fn solarized_light() -> Self {
        Self {
            bg: rgb(253, 246, 227),
            panel: rgb(238, 232, 213),
            header: rgb(222, 216, 197),
            sidebar: rgb(233, 226, 207),
            row_alt: rgb(245, 239, 220),
            border: rgb(196, 190, 172),
            text: rgb(40, 52, 58),
            dim: rgb(101, 116, 121),
            accent: rgb(38, 139, 210),
            accent_dark: rgb(28, 105, 158),
            button: rgb(226, 220, 201),
            button_hover: rgb(210, 204, 185),
            sel: rgb(202, 224, 235),
            green: rgb(92, 145, 45),
            red: rgb(203, 75, 22),
            amber: rgb(181, 137, 0),
        }
    }

    fn contrast() -> Self {
        Self {
            bg: rgb(0, 0, 0),
            panel: rgb(10, 10, 10),
            header: rgb(20, 20, 20),
            sidebar: rgb(5, 5, 5),
            row_alt: rgb(14, 14, 14),
            border: rgb(120, 120, 120),
            text: rgb(255, 255, 255),
            dim: rgb(210, 210, 210),
            accent: rgb(255, 220, 0),
            accent_dark: rgb(200, 170, 0),
            button: rgb(28, 28, 28),
            button_hover: rgb(55, 55, 55),
            sel: rgb(120, 100, 0),
            green: rgb(0, 255, 120),
            red: rgb(255, 80, 80),
            amber: rgb(255, 190, 0),
        }
    }

    pub fn preset(id: &str) -> Self {
        match id {
            "breeze_light" => Self::breeze_light(),
            "nord" => Self::nord(),
            "dracula" => Self::dracula(),
            "solarized_light" => Self::solarized_light(),
            "contrast" => Self::contrast(),
            _ => Self::breeze_dark(),
        }
    }
}

static CURRENT: OnceLock<RwLock<Palette>> = OnceLock::new();

fn lock() -> &'static RwLock<Palette> {
    CURRENT.get_or_init(|| RwLock::new(Palette::breeze_dark()))
}

/// Palette active. Retournée par valeur (Copy) pour être utilisée partout
/// comme un `Color32` classique.
pub fn p() -> Palette {
    *lock().read().unwrap_or_else(|e| e.into_inner())
}

fn hex(color: &str) -> Option<Color32> {
    let s = color.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(rgb(r, g, b))
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn scale(c: Color32, t: f32) -> Color32 {
    rgb(
        (c.r() as f32 * t).round() as u8,
        (c.g() as f32 * t).round() as u8,
        (c.b() as f32 * t).round() as u8,
    )
}

/// Applique le thème choisi dans la configuration et renvoie la palette.
pub fn apply(cfg: &Config) -> Palette {
    let mut pal = if cfg.theme == "custom" {
        custom_palette(&cfg.theme_custom)
    } else {
        Palette::preset(cfg.theme.as_str())
    };

    // Le mode clair/sombre/système pilote les thèmes Breeze (les autres
    // préréglages gardent leur ambiance propre).
    let breeze = matches!(
        cfg.theme.as_str(),
        "breeze_dark" | "breeze_light" | ""
    );
    if breeze {
        pal = match cfg.theme_mode.as_str() {
            "light" => Palette::breeze_light(),
            "system" => {
                if system_is_light() {
                    Palette::breeze_light()
                } else {
                    Palette::breeze_dark()
                }
            }
            _ => Palette::breeze_dark(),
        };
        if cfg.follow_system_theme {
            pal = if system_is_light() {
                Palette::breeze_light()
            } else {
                Palette::breeze_dark()
            };
        }
    }

    if let Some(accent) = hex(&cfg.accent) {
        pal.accent = accent;
        pal.accent_dark = scale(accent, 0.68);
        pal.sel = mix(accent, pal.bg, 0.55);
    }
    if let Ok(mut w) = lock().write() {
        *w = pal;
    }
    pal
}

/// Palette personnalisée stockée en hexadécimal, avec repli couleur par
/// couleur sur Breeze sombre si une valeur est invalide.
pub fn custom_palette(c: &crate::config::ThemeColors) -> Palette {
    let base = Palette::breeze_dark();
    let get = |v: &str, fallback: Color32| hex(v).unwrap_or(fallback);
    Palette {
        bg: get(&c.bg, base.bg),
        panel: get(&c.panel, base.panel),
        header: get(&c.header, base.header),
        sidebar: get(&c.sidebar, base.sidebar),
        row_alt: get(&c.row_alt, base.row_alt),
        border: get(&c.border, base.border),
        text: get(&c.text, base.text),
        dim: get(&c.dim, base.dim),
        accent: get(&c.accent, base.accent),
        accent_dark: get(&c.accent_dark, base.accent_dark),
        button: get(&c.button, base.button),
        button_hover: get(&c.button_hover, base.button_hover),
        sel: get(&c.sel, base.sel),
        green: get(&c.green, base.green),
        red: get(&c.red, base.red),
        amber: get(&c.amber, base.amber),
    }
}

/// Lit le réglage Windows « Applications : clair/sombre ».
fn system_is_light() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        if let Ok(out) = Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .creation_flags(0x08000000)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if text.contains("0x1") {
                return true;
            }
        }
    }
    false
}

pub fn is_known(id: &str) -> bool {
    THEMES.iter().any(|(t, _)| *t == id)
}
