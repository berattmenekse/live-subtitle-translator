use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Which online service translates recognized text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Google,
    MyMemory,
}

impl ProviderKind {
    /// The service used while this one is not responding.
    pub fn backup(self) -> Self {
        match self {
            ProviderKind::Google => ProviderKind::MyMemory,
            ProviderKind::MyMemory => ProviderKind::Google,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ProviderKind::Google => "Google Translate",
            ProviderKind::MyMemory => "MyMemory",
        }
    }
}

/// A user selected audio source.
///
/// `exe` always has to match the foreground process name. When `title` is set,
/// the foreground window title must also contain it (case-insensitive). This is
/// how single browser tabs are targeted: a browser plays every tab through the
/// same process, but the window title follows the active tab.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRule {
    pub exe: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl SourceRule {
    pub fn matches(&self, exe: &str, title: &str) -> bool {
        if !self.enabled || !self.exe.eq_ignore_ascii_case(exe) {
            return false;
        }
        match &self.title {
            Some(needle) if !needle.trim().is_empty() => title
                .to_lowercase()
                .contains(&needle.trim().to_lowercase()),
            _ => true,
        }
    }
}

/// How the subtitles are laid out on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    /// A wide bar at the top or bottom of the screen.
    Horizontal,
    /// A tall panel at the left or right edge; sentences run top to bottom.
    Vertical,
}

/// Screen edge the subtitles stick to. `Top`/`Bottom` belong to the
/// horizontal layout, `Left`/`Right` to the vertical one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    Bottom,
    Top,
    Left,
    Right,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayStyle {
    pub orientation: Orientation,
    pub anchor: Anchor,
    /// Physical screen coordinates, only used when `anchor` is `Custom`.
    pub x: i32,
    pub y: i32,
    /// Width of the horizontal bar, in percent of the screen width.
    pub width_percent: u32,
    /// Size of the vertical panel, in percent of the screen width and height.
    pub panel_width_percent: u32,
    pub panel_height_percent: u32,
    pub font_size: u32,
    /// A system font family name, or `custom:<file name>` for a font the user
    /// added (see `fonts.rs`).
    pub font_family: String,
    pub bold: bool,
    pub text_color: String,
    pub background_color: String,
    pub background_opacity: f32,
    pub max_lines: u32,
    pub show_original: bool,
    pub hide_after_secs: u32,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        Self {
            orientation: Orientation::Horizontal,
            anchor: Anchor::Bottom,
            x: 0,
            y: 0,
            width_percent: 70,
            panel_width_percent: 24,
            panel_height_percent: 80,
            font_size: 26,
            font_family: "Segoe UI".into(),
            bold: true,
            text_color: "#ffffff".into(),
            background_color: "#000000".into(),
            background_opacity: 0.55,
            max_lines: 2,
            show_original: false,
            hide_after_secs: 6,
        }
    }
}

/// Interface languages that have translations in `ui/locales/` and in
/// [`crate::tray_labels`]. The first entry is the default.
pub const UI_LANGUAGES: [&str; 12] = [
    "en", "tr", "zh", "hi", "es", "fr", "ar", "bn", "pt", "ru", "ur", "id",
];

/// Key held together with the middle mouse button to open the history.
/// Selectable because Ctrl + wheel zooms in browsers and some other apps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum HistoryModifier {
    #[default]
    Ctrl,
    Shift,
    CtrlShift,
}

/// Color theme of the settings window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// Follow the Windows light/dark setting.
    #[default]
    System,
    Light,
    Dark,
}

/// Theme choice plus the colors the user changed, kept separately for the
/// light and the dark theme (a color picked for one rarely suits the other).
///
/// Only changed colors are stored, keyed by the token name used in the UI
/// (`ui/theme.js`), for example `"accent": "#ff7a00"`. Missing keys use the
/// built-in defaults, so new colors added in later versions just work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    pub theme: ThemeMode,
    pub light: BTreeMap<String, String>,
    pub dark: BTreeMap<String, String>,
}

impl AppearanceSettings {
    /// Keeps only well formed entries: short lowercase token names and
    /// `#rrggbb` colors. Anything else (hand edited files) is dropped.
    fn sanitize(&mut self) {
        for colors in [&mut self.light, &mut self.dark] {
            colors.retain(|key, value| {
                let key_ok = !key.is_empty()
                    && key.len() <= 32
                    && key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
                let value_ok = value.len() == 7
                    && value.starts_with('#')
                    && value[1..].chars().all(|c| c.is_ascii_hexdigit());
                key_ok && value_ok
            });
            for value in colors.values_mut() {
                value.make_ascii_lowercase();
            }
            while colors.len() > 64 {
                colors.pop_last();
            }
        }
    }
}

/// Subtitle target languages, the same codes as `TARGET_LANGUAGES` in
/// `ui/i18n.js`. Keep both lists in step.
pub const TARGET_LANGUAGES: [&str; 34] = [
    "tr", "en", "de", "fr", "es", "it", "pt", "nl", "pl", "ru", "uk", "ar", "fa", "he", "hi", "bn",
    "ur", "ja", "ko", "zh-CN", "zh-TW", "id", "vi", "th", "sv", "no", "da", "fi", "el", "cs", "ro",
    "hu", "bg", "az",
];

/// Where finished translations are written as plain text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranscriptSettings {
    pub enabled: bool,
    /// Folder for the daily files. `None` uses `Documents/Live Subtitle Translator`.
    pub folder: Option<String>,
    /// Also write the recognized original sentence under each translation.
    pub include_original: bool,
}

impl Default for TranscriptSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            folder: None,
            include_original: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Language of the app's own interface (not the subtitles).
    pub ui_language: String,
    pub enabled: bool,
    pub sources: Vec<SourceRule>,
    /// Keep translating the last matched source while an unselected window
    /// (for example a note taking app) is in the foreground.
    pub keep_last_source: bool,
    pub model_id: String,
    pub target_lang: String,
    pub provider: ProviderKind,
    /// Translate unfinished sentences while the speaker is still talking.
    /// Lower latency at the cost of a few extra requests.
    pub live_partial: bool,
    pub overlay: OverlayStyle,
    /// How many finished sentences the history view (Ctrl + middle click) keeps.
    pub history_size: u32,
    pub history_modifier: HistoryModifier,
    pub transcript: TranscriptSettings,
    pub appearance: AppearanceSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ui_language: UI_LANGUAGES[0].into(),
            enabled: false,
            sources: Vec::new(),
            keep_last_source: true,
            model_id: crate::models::DEFAULT_MODEL_ID.into(),
            target_lang: "tr".into(),
            provider: ProviderKind::Google,
            live_partial: true,
            overlay: OverlayStyle::default(),
            history_size: 20,
            history_modifier: HistoryModifier::Ctrl,
            appearance: AppearanceSettings::default(),
            transcript: TranscriptSettings::default(),
        }
    }
}

impl Settings {
    /// First run only: shows the interface in the Windows display language
    /// when it is one of the interface languages (English otherwise), and
    /// translates into it when it is a supported target language.
    /// `tag` is a BCP 47 name such as "tr-TR" or "zh-Hant-TW".
    pub fn apply_system_language(&mut self, tag: &str) {
        let lower = tag.to_ascii_lowercase();
        let primary = lower.split(['-', '_']).next().unwrap_or_default();
        // Old ISO codes that Windows may still report.
        let primary = match primary {
            "in" => "id",
            "iw" => "he",
            "nb" | "nn" => "no",
            other => other,
        };

        self.ui_language = if UI_LANGUAGES.contains(&primary) {
            primary.to_owned()
        } else {
            UI_LANGUAGES[0].to_owned()
        };

        let target = if primary == "zh" {
            let traditional = ["hant", "tw", "hk", "mo"]
                .iter()
                .any(|part| lower.split(['-', '_']).any(|p| p == *part));
            if traditional { "zh-TW" } else { "zh-CN" }
        } else {
            primary
        };
        // Translating English speech into English would be pointless, so an
        // English system keeps the default target.
        if target != "en" && TARGET_LANGUAGES.contains(&target) {
            self.target_lang = target.to_owned();
        }
    }

    pub fn file_path(config_dir: &Path) -> PathBuf {
        config_dir.join("settings.json")
    }

    /// Loads settings, falling back to defaults when the file is missing or
    /// unreadable so a corrupt file never prevents the app from starting.
    pub fn load(config_dir: &Path) -> Self {
        fs::read_to_string(Self::file_path(config_dir))
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .map(Settings::sanitized)
            .unwrap_or_default()
    }

    /// Writes to a temporary file first and renames it, so a crash in the
    /// middle of saving cannot leave a half written settings file behind.
    pub fn save(&self, config_dir: &Path) -> io::Result<()> {
        fs::create_dir_all(config_dir)?;
        let target = Self::file_path(config_dir);
        let temp = target.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(&temp, text)?;
        fs::rename(temp, target)
    }

    /// Clamps values coming from the UI or from a hand edited file.
    pub fn sanitized(mut self) -> Self {
        let o = &mut self.overlay;
        o.width_percent = o.width_percent.clamp(20, 100);
        o.panel_width_percent = o.panel_width_percent.clamp(10, 50);
        o.panel_height_percent = o.panel_height_percent.clamp(30, 100);
        o.font_size = o.font_size.clamp(12, 72);
        o.max_lines = o.max_lines.clamp(1, 15);
        // An edge that does not belong to the layout falls back to its default.
        o.anchor = match (o.orientation, o.anchor) {
            (_, Anchor::Custom) => Anchor::Custom,
            (Orientation::Horizontal, Anchor::Top) => Anchor::Top,
            (Orientation::Horizontal, _) => Anchor::Bottom,
            (Orientation::Vertical, Anchor::Left) => Anchor::Left,
            (Orientation::Vertical, _) => Anchor::Right,
        };
        o.background_opacity = o.background_opacity.clamp(0.0, 1.0);
        o.hide_after_secs = o.hide_after_secs.min(60);
        self.history_size = self.history_size.clamp(5, 200);
        self.appearance.sanitize();
        self.sources.retain(|rule| !rule.exe.trim().is_empty());
        if !UI_LANGUAGES.contains(&self.ui_language.as_str()) {
            self.ui_language = UI_LANGUAGES[0].into();
        }
        if crate::models::find(&self.model_id).is_none() {
            self.model_id = crate::models::DEFAULT_MODEL_ID.into();
        }
        self
    }
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interface_language_defaults_to_english() {
        let old_file: Settings = serde_json::from_str(r#"{ "enabled": true }"#).unwrap();
        assert_eq!(old_file.ui_language, "en");
    }

    #[test]
    fn unknown_interface_language_falls_back_to_english() {
        let settings = Settings {
            ui_language: "xx".into(),
            ..Settings::default()
        };
        assert_eq!(settings.sanitized().ui_language, "en");
    }

    #[test]
    fn invalid_theme_colors_are_dropped() {
        let mut settings = Settings::default();
        let dark = &mut settings.appearance.dark;
        dark.insert("accent".into(), "#FF7A00".into());
        dark.insert("bg".into(), "red".into());
        dark.insert("Bad Key".into(), "#000000".into());
        let dark = settings.sanitized().appearance.dark;
        assert_eq!(dark.len(), 1);
        assert_eq!(dark["accent"], "#ff7a00");
    }

    #[test]
    fn system_language_sets_interface_and_target() {
        let cases = [
            ("tr-TR", "tr", "tr"),
            ("en-US", "en", "tr"),
            ("de-DE", "en", "de"),
            ("pt-BR", "pt", "pt"),
            ("zh-CN", "zh", "zh-CN"),
            ("zh-Hant-TW", "zh", "zh-TW"),
            ("nb-NO", "en", "no"),
            ("in-ID", "id", "id"),
            ("xx", "en", "tr"),
        ];
        for (tag, ui, target) in cases {
            let mut settings = Settings::default();
            settings.apply_system_language(tag);
            assert_eq!((settings.ui_language.as_str(), settings.target_lang.as_str()), (ui, target), "{tag}");
        }
    }

    #[test]
    fn anchor_follows_orientation() {
        let mut settings = Settings::default();
        settings.overlay.orientation = Orientation::Vertical;
        settings.overlay.anchor = Anchor::Bottom;
        assert_eq!(settings.sanitized().overlay.anchor, Anchor::Right);
    }
}
