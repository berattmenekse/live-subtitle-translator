use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::engine::{EngineMsg, Status};
use crate::focus::{self, WindowInfo};
use crate::models::{self, DownloadProgress, ModelInfo};
use crate::overlay;
use crate::settings::{Anchor, OverlayStyle, Settings};
use crate::AppState;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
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
    overlay::set_edit_mode(&app, editing).map_err(|e| e.to_string())?;
    let state = app.state::<AppState>();
    if editing {
        return Ok(state.settings());
    }
    match overlay::current_position(&app) {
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
