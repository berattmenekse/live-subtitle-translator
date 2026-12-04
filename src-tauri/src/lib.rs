//! Live Subtitle Translator
//!
//! Data flow, each stage on its own thread and connected by bounded queues:
//!
//! ```text
//! focus watcher ──► engine ──► capture (WASAPI process loopback, 16 kHz mono)
//!                     ▲              │
//!                     │              ▼
//!                     ├──── speech recognizer (sherpa-onnx, local)
//!                     │
//!                     ├──── translator (online provider)
//!                     ▼
//!                  overlay window (subtitles)
//! ```
//!
//! The engine thread owns all runtime state. Components are started only when
//! needed and stopped by dropping them, and every component joins its thread
//! on drop, so nothing outlives the feature that uses it.

mod asr;
mod capture;
mod commands;
mod engine;
mod focus;
mod fonts;
mod locale;
mod models;
mod overlay;
mod settings;
mod transcript;
mod translate;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, Wry};

use engine::{Engine, EngineMsg, Status};
use settings::Settings;

pub struct AppState {
    settings: Mutex<Settings>,
    status: Arc<Mutex<Status>>,
    engine_tx: Sender<EngineMsg>,
    engine_thread: Mutex<Option<JoinHandle<()>>>,
    config_dir: PathBuf,
    models_root: PathBuf,
    fonts_dir: PathBuf,
    default_transcript_dir: PathBuf,
    download_cancel: Mutex<Option<Arc<AtomicBool>>>,
    tray: Mutex<Option<TrayItems>>,
}

/// Tray menu entries kept so their check state and text can follow settings.
struct TrayItems {
    open: MenuItem<Wry>,
    toggle: CheckMenuItem<Wry>,
    quit: MenuItem<Wry>,
}

/// Tray menu texts per interface language: open, toggle, quit.
pub(crate) fn tray_labels(lang: &str) -> [&'static str; 3] {
    match lang {
        "tr" => ["Ayarları aç", "Çeviri açık", "Çıkış"],
        "zh" => ["打开设置", "已启用翻译", "退出"],
        "hi" => ["सेटिंग्स खोलें", "अनुवाद चालू", "बाहर निकलें"],
        "es" => ["Abrir ajustes", "Traducción activada", "Salir"],
        "fr" => ["Ouvrir les paramètres", "Traduction activée", "Quitter"],
        "ar" => ["فتح الإعدادات", "الترجمة مفعّلة", "خروج"],
        "bn" => ["সেটিংস খুলুন", "অনুবাদ চালু", "প্রস্থান"],
        "pt" => ["Abrir configurações", "Tradução ativada", "Sair"],
        "ru" => ["Открыть настройки", "Перевод включён", "Выход"],
        "ur" => ["ترتیبات کھولیں", "ترجمہ فعال", "باہر نکلیں"],
        "id" => ["Buka pengaturan", "Terjemahan aktif", "Keluar"],
        _ => ["Open settings", "Translation enabled", "Quit"],
    }
}

impl AppState {
    fn settings(&self) -> Settings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

/// Single entry point for every settings change (UI, tray, overlay drag).
/// Validates, persists, informs the engine and refreshes the UI.
pub(crate) fn update_settings(
    app: &AppHandle,
    change: impl FnOnce(&mut Settings),
) -> Result<Settings, String> {
    let state = app.state::<AppState>();
    // Saving and informing the engine happen while the lock is held, so two
    // quick saves from different threads are always applied in order and an
    // older state can never overwrite a newer one on disk.
    let (previous, updated) = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        let previous = guard.clone();
        let mut next = guard.clone();
        change(&mut next);
        let updated = next.sanitized();
        updated.save(&state.config_dir).map_err(|e| e.to_string())?;
        *guard = updated.clone();
        let _ = state.engine_tx.send(EngineMsg::SettingsChanged(Box::new(updated.clone())));
        (previous, updated)
    };

    // The tray menu and the window theme are only touched when they change.
    // Setting the theme makes WebView2 re-evaluate the page's color scheme,
    // which is wasted work on every slider move or font change.
    if let Ok(tray) = state.tray.lock()
        && let Some(items) = tray.as_ref()
    {
        if previous.ui_language != updated.ui_language {
            let [open, toggle, quit] = tray_labels(&updated.ui_language);
            let _ = items.open.set_text(open);
            let _ = items.toggle.set_text(toggle);
            let _ = items.quit.set_text(quit);
        }
        if previous.enabled != updated.enabled {
            let _ = items.toggle.set_checked(updated.enabled);
        }
    }
    if previous.appearance.theme != updated.appearance.theme
        && let Some(window) = app.get_webview_window("settings")
    {
        let _ = window.set_theme(window_theme(&updated));
    }
    let _ = app.emit_to("settings", "settings-changed", &updated);
    Ok(updated)
}

/// Title bar theme of the settings window. `None` follows Windows.
fn window_theme(settings: &Settings) -> Option<tauri::Theme> {
    match settings.appearance.theme {
        settings::ThemeMode::System => None,
        settings::ThemeMode::Light => Some(tauri::Theme::Light),
        settings::ThemeMode::Dark => Some(tauri::Theme::Dark),
    }
}

/// The settings window is created on demand and destroyed when closed, so its
/// WebView process does not use memory while the app sits in the tray.
fn open_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let (width, height) = settings_window_size(app);
    let theme = window_theme(&app.state::<AppState>().settings());
    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("index.html".into()))
        .title("Live Subtitle Translator")
        .theme(theme)
        .inner_size(width, height)
        .resizable(false)
        .maximizable(false)
        .center()
        .build();
}

/// The settings window has a fixed size and scrolls its content. It shrinks on
/// small or highly scaled screens so the whole window always stays visible.
fn settings_window_size(app: &AppHandle) -> (f64, f64) {
    const WIDTH: f64 = 640.0;
    const HEIGHT: f64 = 760.0;
    // Room for the window frame, the title bar and the taskbar gap.
    const RESERVED_X: f64 = 40.0;
    const RESERVED_Y: f64 = 80.0;

    let Some(monitor) = app.primary_monitor().ok().flatten() else {
        return (WIDTH, HEIGHT);
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area().size;
    let max_width = area.width as f64 / scale - RESERVED_X;
    let max_height = area.height as f64 / scale - RESERVED_Y;
    (WIDTH.min(max_width).max(420.0), HEIGHT.min(max_height).max(400.0))
}

fn build_tray(app: &AppHandle, settings: &Settings) -> tauri::Result<()> {
    let [open_text, toggle_text, quit_text] = tray_labels(&settings.ui_language);
    let open = MenuItem::with_id(app, "open", open_text, true, None::<&str>)?;
    let toggle =
        CheckMenuItem::with_id(app, "toggle", toggle_text, true, settings.enabled, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit_text, true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &separator, &quit])?;

    if let Ok(mut slot) = app.state::<AppState>().tray.lock() {
        *slot = Some(TrayItems { open, toggle, quit });
    }

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Live Subtitle Translator")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => open_settings(app),
            "toggle" => {
                let _ = update_settings(app, |s| s.enabled = !s.enabled);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_settings(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            open_settings(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_status,
            commands::list_windows,
            commands::list_models,
            commands::download_model,
            commands::cancel_download,
            commands::delete_model,
            commands::set_overlay_edit,
            commands::overlay_style,
            commands::close_history,
            commands::list_system_fonts,
            commands::list_custom_fonts,
            commands::add_custom_font,
            commands::remove_custom_font,
            commands::custom_font_data,
            commands::transcript_folder,
            commands::pick_transcript_folder,
            commands::open_transcript_folder,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let config_dir = app.path().app_config_dir()?;
            let local_data = app.path().app_local_data_dir()?;
            let models_root = local_data.join("models");
            let fonts_dir = local_data.join("fonts");
            let default_transcript_dir = app
                .path()
                .document_dir()
                .unwrap_or_else(|_| local_data.clone())
                .join("Live Subtitle Translator");
            let first_run = !Settings::file_path(&config_dir).exists();
            let mut settings = Settings::load(&config_dir);
            if first_run {
                // Start in the user's own language, read locally from Windows.
                // Saved right away so this happens only once; later changes in
                // the settings are always kept.
                if let Some(tag) = locale::system_language() {
                    settings.apply_system_language(&tag);
                }
                let _ = settings.save(&config_dir);
            }
            // Translation always starts switched off. Every other setting is
            // restored, but the app must never begin listening to audio on
            // its own just because it was on when the app was last closed.
            settings.enabled = false;

            let (engine_tx, engine_rx) = mpsc::channel();
            let status = Arc::new(Mutex::new(Status::default()));
            let engine = Engine::new(
                handle.clone(),
                engine_tx.clone(),
                Arc::clone(&status),
                models_root.clone(),
                default_transcript_dir.clone(),
                settings.clone(),
            );
            let engine_thread = thread::Builder::new()
                .name("engine".into())
                .spawn(move || engine.run(engine_rx))?;

            app.manage(AppState {
                settings: Mutex::new(settings.clone()),
                status,
                engine_tx,
                engine_thread: Mutex::new(Some(engine_thread)),
                config_dir,
                models_root,
                fonts_dir,
                default_transcript_dir,
                download_cancel: Mutex::new(None),
                tray: Mutex::new(None),
            });

            build_tray(&handle, &settings)?;
            if first_run {
                open_settings(&handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the application");

    app.run(|app, event| match event {
        // Closing the settings window must not quit: the app lives in the
        // tray. Only an explicit exit (tray menu "Quit") carries an exit code.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            let state = app.state::<AppState>();
            if let Ok(slot) = state.download_cancel.lock()
                && let Some(flag) = slot.as_ref()
            {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            let _ = state.engine_tx.send(EngineMsg::Shutdown);
            // Give the engine a moment to stop audio streams cleanly. The wait
            // is bounded: the engine may be waiting on this (main) thread for
            // a window operation, and a plain join could deadlock.
            if let Some(thread) = state.engine_thread.lock().ok().and_then(|mut t| t.take()) {
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
                while !thread.is_finished() && std::time::Instant::now() < deadline {
                    thread::sleep(std::time::Duration::from_millis(20));
                }
            }
        }
        _ => {}
    });
}
