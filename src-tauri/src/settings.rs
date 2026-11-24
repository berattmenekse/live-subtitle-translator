use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Which online service translates recognized text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Google,
    MyMemory,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    Bottom,
    Top,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayStyle {
    pub anchor: Anchor,
    /// Physical screen coordinates, only used when `anchor` is `Custom`.
    pub x: i32,
    pub y: i32,
    pub width_percent: u32,
    pub font_size: u32,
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
            anchor: Anchor::Bottom,
            x: 0,
            y: 0,
            width_percent: 70,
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

/// Interface languages that have translations in `ui/i18n.js` and in
/// [`crate::tray_labels`]. The first entry is the default.
pub const UI_LANGUAGES: [&str; 2] = ["en", "tr"];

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
        }
    }
}

impl Settings {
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
        o.font_size = o.font_size.clamp(12, 72);
        o.max_lines = o.max_lines.clamp(1, 5);
        o.background_opacity = o.background_opacity.clamp(0.0, 1.0);
        o.hide_after_secs = o.hide_after_secs.min(60);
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
}
