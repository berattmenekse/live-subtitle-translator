use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use tauri::ipc::Response;
use tauri_plugin_dialog::DialogExt;

use crate::engine::{EngineMsg, Status};
use crate::focus::{self, WindowInfo};
use crate::fonts::{self, CustomFont};
use crate::models::{self, DownloadProgress, ModelInfo};
use crate::overlay;
use crate::settings::{Anchor, OverlayStyle, Settings};
use crate::AppState;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

/// Async so it runs off the main thread: writing the file and informing the
/// engine never holds up the windows while a slider is being dragged.
#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    crate::update_settings(&app, |current| *current = settings)
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> Status {
    state.status.lock().map(|s| s.clone()).unwrap_or_default()
}

#[tauri::command]
pub fn list_windows() -> Vec<WindowInfo> {
    focus::list_windows()
}

#[derive(Serialize)]
pub struct ModelEntry {
    #[serde(flatten)]
    info: ModelInfo,
    installed: bool,
}

#[tauri::command]
pub fn list_models(state: State<'_, AppState>) -> Vec<ModelEntry> {
    models::CATALOG
        .iter()
        .map(|info| ModelEntry {
            info: *info,
            installed: models::is_installed(&state.models_root, info.id),
        })
        .collect()
}

#[tauri::command]
pub fn download_model(app: AppHandle, id: String, state: State<'_, AppState>) -> Result<(), String> {
    let model = *models::find(&id).ok_or("error:unknown_model")?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut slot = state.download_cancel.lock().map_err(|e| e.to_string())?;
        if slot.is_some() {
            return Err("error:download_busy".into());
        }
        *slot = Some(Arc::clone(&cancel));
    }
    let models_root = state.models_root.clone();

    thread::Builder::new()
        .name("model-download".into())
        .spawn(move || {
            let emit = |received: u64, total: u64, done: bool, error: Option<String>| {
                let _ = app.emit_to(
                    "settings",
                    "model-progress",
                    DownloadProgress {
                        id: model.id.into(),
                        received_mb: received as f32 / 1_048_576.0,
                        total_mb: total as f32 / 1_048_576.0,
                        done,
                        error,
                    },
                );
            };
            let result = models::download(&models_root, &model, cancel, |received, total| {
                emit(received, total, false, None)
            });
            let state = app.state::<AppState>();
            if let Ok(mut slot) = state.download_cancel.lock() {
                *slot = None;
            }
            match result {
                Ok(()) => {
                    let _ = state.engine_tx.send(EngineMsg::ModelInstalled);
                    emit(0, 0, true, None);
                }
                Err(error) => emit(0, 0, true, Some(error)),
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn cancel_download(state: State<'_, AppState>) {
    if let Ok(slot) = state.download_cancel.lock()
        && let Some(flag) = slot.as_ref()
    {
        flag.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
pub fn delete_model(id: String, state: State<'_, AppState>) -> Result<(), String> {
    if state.settings().model_id == id && state.settings().enabled {
        return Err("error:delete_active_model".into());
    }
    models::delete(&state.models_root, &id).map_err(|e| e.to_string())
}

/// Unlocks the overlay for dragging. When editing ends, the new position is
/// stored as a custom anchor.
#[tauri::command]
pub fn set_overlay_edit(app: AppHandle, editing: bool) -> Result<Settings, String> {
    // The engine switches the mode, because it also has to close the history
    // view first: both change whether the overlay receives the mouse.
    let state = app.state::<AppState>();
    let _ = state.engine_tx.send(EngineMsg::Edit(editing));
    if editing {
        return Ok(state.settings());
    }
    match overlay::custom_anchor(&app, &state.settings().overlay) {
        Some(pos) => crate::update_settings(&app, |s| {
            s.overlay.anchor = Anchor::Custom;
            s.overlay.x = pos.x;
            s.overlay.y = pos.y;
        }),
        None => Ok(state.settings()),
    }
}

/// Called by the overlay page once it is loaded and listening for events.
#[tauri::command]
pub fn overlay_style(state: State<'_, AppState>) -> OverlayStyle {
    state.settings().overlay
}

/// Closes the history view (its close button).
#[tauri::command]
pub fn close_history(state: State<'_, AppState>) {
    let _ = state.engine_tx.send(EngineMsg::CloseHistory);
}

#[tauri::command]
pub fn list_system_fonts() -> Vec<String> {
    fonts::system_families()
}

#[tauri::command]
pub fn list_custom_fonts(state: State<'_, AppState>) -> Vec<CustomFont> {
    fonts::list_custom(&state.fonts_dir)
}

/// Opens a file picker and copies the chosen font into the app's font folder.
/// Returns `None` when the user cancels.
///
/// Async so the blocking dialog runs off the main thread.
#[tauri::command]
pub async fn add_custom_font(app: AppHandle) -> Result<Option<CustomFont>, String> {
    let mut dialog = app
        .dialog()
        .file()
        .add_filter("Fonts", &["ttf", "otf", "woff", "woff2"]);
    if let Some(window) = app.get_webview_window("settings") {
        dialog = dialog.set_parent(&window);
    }
    let Some(picked) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let state = app.state::<AppState>();
    fonts::add_custom(&state.fonts_dir, &path).map(Some)
}

#[tauri::command]
pub fn remove_custom_font(app: AppHandle, file: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    fonts::remove_custom(&state.fonts_dir, &file)?;
    // A deleted font that is still selected falls back to the default font.
    if state.settings().overlay.font_family == format!("{}{file}", fonts::CUSTOM_PREFIX) {
        crate::update_settings(&app, |s| {
            s.overlay.font_family = OverlayStyle::default().font_family;
        })?;
    }
    Ok(())
}

/// Raw bytes of a user font, loaded by the pages with the FontFace API.
#[tauri::command]
pub fn custom_font_data(file: String, state: State<'_, AppState>) -> Result<Response, String> {
    fonts::read_custom(&state.fonts_dir, &file).map(Response::new)
}

/// Folder where translations are saved: the chosen one or the default.
#[tauri::command]
pub fn transcript_folder(state: State<'_, AppState>) -> String {
    state
        .settings()
        .transcript
        .folder
        .unwrap_or_else(|| state.default_transcript_dir.to_string_lossy().into_owned())
}

/// Opens a folder picker for the saved translations. Returns the new settings,
/// or `None` when the user cancels.
#[tauri::command]
pub async fn pick_transcript_folder(app: AppHandle) -> Result<Option<Settings>, String> {
    let mut dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("settings") {
        dialog = dialog.set_parent(&window);
    }
    let Some(picked) = dialog.blocking_pick_folder() else {
        return Ok(None);
    };
    let folder = picked.into_path().map_err(|e| e.to_string())?;
    crate::update_settings(&app, |s| {
        s.transcript.folder = Some(folder.to_string_lossy().into_owned());
    })
    .map(Some)
}

/// Shows the folder with the saved translations in Explorer.
#[tauri::command]
pub fn open_transcript_folder(state: State<'_, AppState>) -> Result<(), String> {
    let folder = transcript_folder(state);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe")
        .arg(&folder)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
