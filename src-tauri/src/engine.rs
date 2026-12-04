use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::asr::Asr;
use crate::capture::Capture;
use crate::focus::{FocusWatcher, WindowInfo};
use crate::models;
use crate::overlay;
use crate::settings::Settings;
use crate::transcript::Transcript;
use crate::translate::{Job, Translator};

/// Every event the engine reacts to. All state lives on the engine thread and
/// is only changed through these messages, so no locks are needed around it.
pub enum EngineMsg {
    Focus(WindowInfo),
    Speech { segment: u64, text: String, is_final: bool },
    Translated { segment: u64, text: String, is_final: bool },
    TranslateFailed(String),
    /// The chosen translation service stopped responding and the backup is
    /// used (`Some("Google Translate → MyMemory")`), or it works again (`None`).
    TranslateFallback(Option<String>),
    CaptureFailed { pid: u32, error: String },
    AsrFailed,
    /// Boxed because settings are large and every other message is small.
    SettingsChanged(Box<Settings>),
    /// A model finished downloading; retry starting if one was missing.
    ModelInstalled,
    /// Ctrl + middle click: show or hide the list of earlier sentences.
    ToggleHistory,
    CloseHistory,
    /// Start or stop dragging the overlay to a new position.
    Edit(bool),
    Shutdown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Off,
    /// Enabled, but the foreground window is not a selected source.
    Waiting,
    Listening,
    NoModel,
    Error,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Status {
    pub state: State,
    pub source: Option<String>,
    pub message: Option<Notice>,
}

/// A problem shown to the user. `key` selects the localized text in the UI
/// (`error.<key>` in `ui/i18n.js`); `detail` carries the technical reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Notice {
    pub key: &'static str,
    pub detail: Option<String>,
}

impl Notice {
    fn new(key: &'static str, detail: Option<String>) -> Option<Self> {
        Some(Self { key, detail })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Line {
    pub id: u64,
    pub original: String,
    pub translation: String,
    pub is_final: bool,
    #[serde(skip)]
    translation_final: bool,
}

/// Lines kept beyond the history size, so a late translation of a sentence
/// that just scrolled out can still find its line.
const EXTRA_LINES: usize = 3;

/// Unfinished sentences are re-translated at most this often.
const PARTIAL_INTERVAL: Duration = Duration::from_millis(600);

/// Partial text with fewer words is not worth a request: translations of two
/// word fragments are mostly wrong and change completely a moment later.
const PARTIAL_MIN_WORDS: usize = 3;

/// Chinese and Japanese are written without spaces. For counting, two of
/// their characters are treated as roughly one word.
fn word_count(text: &str) -> usize {
    let is_cjk = |c: char| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}');
    let cjk = text.chars().filter(|&c| is_cjk(c)).count();
    let words = text
        .split_whitespace()
        .filter(|word| !word.chars().any(is_cjk))
        .count();
    words + cjk / 2
}

/// The speech model is released after this long without a capture source, so
/// an enabled but idle app gives back the ~100 MB the model occupies.
const MODEL_IDLE_UNLOAD: Duration = Duration::from_secs(90);

pub struct Engine {
    app: AppHandle,
    tx: Sender<EngineMsg>,
    status: Arc<Mutex<Status>>,
    models_root: PathBuf,
    /// Used when the user did not choose a folder for saved translations.
    default_transcript_dir: PathBuf,
    settings: Settings,
    focus: Option<FocusWatcher>,
    // Field order matters for shutdown: the capture feeds the recognizer, so
    // it has to stop first. `stop_all` drops them explicitly in that order.
    capture: Option<Capture>,
    capture_exe: String,
    asr: Option<Asr>,
    translator: Option<Translator>,
    foreground: Option<WindowInfo>,
    /// Recent sentences: the newest are shown as subtitles, all of them in the
    /// history view. Capped at `history_size` plus a few spare lines.
    lines: VecDeque<Line>,
    history_open: bool,
    editing: bool,
    transcript: Option<Transcript>,
    last_partial: Option<(u64, Instant)>,
    idle_since: Instant,
}

impl Engine {
    pub fn new(
        app: AppHandle,
        tx: Sender<EngineMsg>,
        status: Arc<Mutex<Status>>,
        models_root: PathBuf,
        default_transcript_dir: PathBuf,
        settings: Settings,
    ) -> Self {
        Self {
            app,
            tx,
            status,
            models_root,
            default_transcript_dir,
            settings,
            focus: None,
            capture: None,
            capture_exe: String::new(),
            asr: None,
            translator: None,
            foreground: None,
            lines: VecDeque::new(),
            history_open: false,
            editing: false,
            transcript: None,
            last_partial: None,
            idle_since: Instant::now(),
        }
    }

    pub fn run(mut self, rx: Receiver<EngineMsg>) {
        self.refresh();
        loop {
            match rx.recv_timeout(Duration::from_secs(10)) {
                Ok(EngineMsg::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(msg) => self.handle(msg),
                Err(RecvTimeoutError::Timeout) => self.unload_if_idle(),
            }
        }
        self.stop_all();
    }

    fn handle(&mut self, msg: EngineMsg) {
        match msg {
            EngineMsg::Focus(info) => {
                self.foreground = Some(info);
                self.refresh();
            }
            EngineMsg::Speech {
                segment,
                text,
                is_final,
            } => self.on_speech(segment, text, is_final),
            EngineMsg::Translated {
                segment,
                text,
                is_final,
            } => self.on_translated(segment, text, is_final),
            EngineMsg::TranslateFailed(error) => {
                self.set_message(Notice::new("translate_failed", Some(error)));
            }
            EngineMsg::TranslateFallback(Some(detail)) => {
                self.set_message(Notice::new("translate_fallback", Some(detail)));
            }
            EngineMsg::TranslateFallback(None) => self.clear_message("translate_fallback"),
            EngineMsg::CaptureFailed { pid, error } => {
                if self.capture.as_ref().is_some_and(|c| c.pid == pid) {
                    self.capture = None;
                    self.set_status(State::Error, None, Notice::new("capture_failed", Some(error)));
                }
            }
            EngineMsg::AsrFailed => {
                self.capture = None;
                self.asr = None;
                self.set_status(State::Error, None, Notice::new("model_load_failed", None));
            }
            EngineMsg::SettingsChanged(new) => self.apply_settings(*new),
            EngineMsg::ModelInstalled => self.refresh(),
            EngineMsg::ToggleHistory if !self.editing => self.set_history(!self.history_open),
            EngineMsg::ToggleHistory => {}
            EngineMsg::CloseHistory => self.set_history(false),
            EngineMsg::Edit(editing) => {
                self.set_history(false);
                self.editing = editing;
                let _ = overlay::set_edit_mode(&self.app, editing);
            }
            EngineMsg::Shutdown => {}
        }
    }

    fn apply_settings(&mut self, new: Settings) {
        let model_changed = new.model_id != self.settings.model_id;
        let style_changed = new.overlay != self.settings.overlay;
        let language_changed = new.target_lang != self.settings.target_lang;
        let transcript_changed = new.transcript != self.settings.transcript;
        self.settings = new;

        if transcript_changed {
            self.transcript = None;
        }
        self.trim_lines();

        if model_changed {
            self.capture = None;
            self.asr = None;
            self.lines.clear();
        }
        if language_changed {
            self.lines.clear();
            self.push_lines();
        }
        if style_changed {
            let _ = overlay::apply_style(&self.app, &self.settings.overlay, self.history_open);
        }
        self.refresh();
    }

    /// Brings the running components in line with the settings and the
    /// foreground window. Called after every relevant change.
    fn refresh(&mut self) {
        if !self.settings.enabled {
            self.stop_all();
            self.history_open = false;
            self.editing = false;
            overlay::close(&self.app);
            self.set_status(State::Off, None, None);
            return;
        }

        crate::focus::set_history_modifier(self.settings.history_modifier);
        if self.focus.is_none() {
            self.focus = FocusWatcher::start(self.tx.clone());
        }
        if self.translator.is_none() {
            self.translator = Some(Translator::start(self.tx.clone()));
        }
        let _ = overlay::open(&self.app, &self.settings.overlay);
        self.open_transcript();

        let matched = self.foreground.as_ref().filter(|fg| {
            self.settings
                .sources
                .iter()
                .any(|rule| rule.matches(&fg.exe, &fg.title))
        });

        let Some(target) = matched.cloned() else {
            // A different application took the foreground (for example a note
            // taking app): optionally keep listening to the last source. The
            // same process with an unselected title (another browser tab) must
            // stop, because its audio cannot be separated from the selected one.
            let other_app = self
                .foreground
                .as_ref()
                .is_some_and(|fg| !fg.exe.eq_ignore_ascii_case(&self.capture_exe));
            if self.settings.keep_last_source && self.capture.is_some() && other_app {
                return;
            }
            self.stop_capture();
            self.set_status(State::Waiting, None, None);
            return;
        };

        if self.capture.as_ref().is_some_and(|c| c.pid == target.pid) {
            self.set_status(State::Listening, Some(label(&target)), None);
            return;
        }

        if self.asr.is_none() {
            let Some(files) = models::locate(&self.models_root, &self.settings.model_id) else {
                self.stop_capture();
                self.set_status(State::NoModel, None, None);
                return;
            };
            self.asr = Some(Asr::start(files, self.tx.clone()));
        }
        let Some(asr) = &self.asr else { return };
        let Some(audio_out) = asr.sender() else { return };

        // The old stream is fully stopped before the new one starts, so two
        // sources never feed the recognizer at the same time.
        self.capture = None;
        asr.reset();
        self.capture = Some(Capture::start(target.pid, audio_out, self.tx.clone()));
        self.capture_exe = target.exe.clone();
        self.set_status(State::Listening, Some(label(&target)), None);
    }

    fn stop_capture(&mut self) {
        if self.capture.take().is_some() {
            self.idle_since = Instant::now();
            if let Some(asr) = &self.asr {
                asr.reset();
            }
        }
        self.capture_exe.clear();
    }

    fn stop_all(&mut self) {
        self.capture = None;
        self.capture_exe.clear();
        self.asr = None;
        self.translator = None;
        self.focus = None;
        self.foreground = None;
        self.transcript = None;
        self.lines.clear();
    }

    /// Opens the transcript file when saving is enabled and it is not open yet.
    fn open_transcript(&mut self) {
        let config = &self.settings.transcript;
        if !config.enabled || self.transcript.is_some() {
            return;
        }
        let folder = config
            .folder
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(|| self.default_transcript_dir.clone());
        match Transcript::open(&folder, config.include_original) {
            Ok(transcript) => self.transcript = Some(transcript),
            Err(error) => {
                self.set_message(Notice::new("transcript_failed", Some(error.to_string())));
            }
        }
    }

    fn set_history(&mut self, open: bool) {
        // History only exists while the subtitles are on screen.
        let open = open && self.settings.enabled;
        if open == self.history_open {
            return;
        }
        self.history_open = open;
        let _ = overlay::set_history(&self.app, &self.settings.overlay, open);
        self.push_lines();
    }

    fn trim_lines(&mut self) {
        let keep = self.settings.history_size as usize + EXTRA_LINES;
        while self.lines.len() > keep {
            self.lines.pop_front();
        }
    }

    fn unload_if_idle(&mut self) {
        if self.capture.is_none()
            && self.asr.is_some()
            && self.idle_since.elapsed() >= MODEL_IDLE_UNLOAD
        {
            self.asr = None;
        }
    }

    fn on_speech(&mut self, segment: u64, raw: String, is_final: bool) {
        let english = self.source_language() == "en";
        let text = sentence_case(&raw, english);
        match self.lines.iter_mut().find(|l| l.id == segment) {
            Some(line) => {
                line.original = text.clone();
                line.is_final = is_final;
            }
            None => {
                self.lines.push_back(Line {
                    id: segment,
                    original: text.clone(),
                    translation: String::new(),
                    is_final,
                    translation_final: false,
                });
                self.trim_lines();
            }
        }

        let send = is_final
            || (self.settings.live_partial
                && word_count(&text) >= PARTIAL_MIN_WORDS
                && self
                    .last_partial
                    .is_none_or(|(seg, at)| seg != segment || at.elapsed() >= PARTIAL_INTERVAL));
        if send {
            if !is_final {
                self.last_partial = Some((segment, Instant::now()));
            }
            self.translate(segment, text, is_final);
        }
        self.push_lines();
    }

    /// Language of the speech, given by the selected speech model.
    fn source_language(&self) -> &'static str {
        models::find(&self.settings.model_id)
            .map(|m| m.language)
            .unwrap_or("en")
    }

    fn translate(&self, segment: u64, text: String, is_final: bool) {
        let Some(translator) = &self.translator else { return };
        translator.submit(Job {
            segment,
            text,
            is_final,
            source: self.source_language().into(),
            target: self.settings.target_lang.clone(),
            provider: self.settings.provider,
        });
    }

    fn on_translated(&mut self, segment: u64, text: String, is_final: bool) {
        let Some(line) = self.lines.iter_mut().find(|l| l.id == segment) else {
            return;
        };
        // A slow partial result must never overwrite the final translation.
        if line.translation_final && !is_final {
            return;
        }
        let first_final = is_final && !line.translation_final;
        line.translation = text;
        line.translation_final |= is_final;
        if first_final
            && let Some(transcript) = &mut self.transcript
            && let Err(error) = transcript.write(&line.translation, &line.original)
        {
            self.transcript = None;
            self.set_message(Notice::new("transcript_failed", Some(error.to_string())));
        }
        self.push_lines();
        // A translation arrived, so an earlier failure is over. The backup
        // notice stays until the chosen service works again.
        self.clear_message("translate_failed");
    }

    /// Sends the lines to the overlay. Normally only the few visible ones are
    /// sent; the full list only while the history view is open, so the frequent
    /// partial updates stay small.
    fn push_lines(&self) {
        let count = if self.history_open {
            self.lines.len()
        } else {
            self.settings.overlay.max_lines as usize + 1
        };
        let skip = self.lines.len().saturating_sub(count);
        let lines: Vec<&Line> = self.lines.iter().skip(skip).collect();
        let _ = self.app.emit_to(overlay::LABEL, "subtitles", lines);
    }

    fn set_status(&self, state: State, source: Option<String>, message: Option<Notice>) {
        let snapshot = {
            let Ok(mut status) = self.status.lock() else { return };
            let next = Status {
                state,
                source,
                message,
            };
            if status.state == next.state
                && status.source == next.source
                && status.message == next.message
            {
                return;
            }
            *status = next;
            status.clone()
        };
        let _ = self.app.emit_to("settings", "status", snapshot);
    }

    /// Removes the current notice if it is the given one.
    fn clear_message(&self, key: &str) {
        let shown = self
            .status
            .lock()
            .ok()
            .and_then(|status| status.message.as_ref().map(|m| m.key == key));
        if shown == Some(true) {
            self.set_message(None);
        }
    }

    fn set_message(&self, message: Option<Notice>) {
        let (state, source) = match self.status.lock() {
            Ok(status) => (status.state, status.source.clone()),
            Err(_) => return,
        };
        self.set_status(state, source, message);
    }
}

fn label(window: &WindowInfo) -> String {
    if window.title.is_empty() {
        window.exe.clone()
    } else {
        format!("{} ({})", window.title, window.exe)
    }
}

/// Some streaming models output all caps or all lowercase text. Translators
/// handle normal sentence casing much better. Scripts without letter case
/// (Chinese, Bengali, ...) pass through unchanged. The standalone "i" is only
/// capitalized for English, where it is the pronoun "I".
fn sentence_case(text: &str, english: bool) -> String {
    let has_lower = text.chars().any(char::is_lowercase);
    let has_upper = text.chars().any(char::is_uppercase);
    if has_lower && has_upper {
        return text.to_owned();
    }
    let lower = text.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    for (i, word) in lower.split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let is_pronoun_i = english && (word == "i" || word.starts_with("i'"));
        if i == 0 || is_pronoun_i {
            let mut chars = word.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
        } else {
            out.push_str(word);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{sentence_case, word_count};

    #[test]
    fn sentence_case_fixes_all_caps() {
        assert_eq!(sentence_case("HELLO I'M HERE AND I SAY HI", true), "Hello I'm here and I say hi");
    }

    #[test]
    fn sentence_case_keeps_mixed_text() {
        assert_eq!(sentence_case("Hello World", true), "Hello World");
    }

    #[test]
    fn sentence_case_leaves_other_languages_alone() {
        assert_eq!(sentence_case("привет и пока", false), "Привет и пока");
        assert_eq!(sentence_case("今天我们学习变量", false), "今天我们学习变量");
    }

    #[test]
    fn word_count_handles_text_without_spaces() {
        assert_eq!(word_count("today we learn"), 3);
        assert_eq!(word_count("今天我们学习变量"), 4);
    }
}
