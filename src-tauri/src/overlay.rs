use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::settings::{Anchor, OverlayStyle};

pub const LABEL: &str = "overlay";

/// Distance between the subtitles and the screen edge, in logical pixels.
const EDGE_MARGIN: f64 = 48.0;

/// Creates the subtitle window if it does not exist yet.
///
/// The window is transparent, always on top, hidden from the taskbar, never
/// takes keyboard focus and lets mouse clicks pass through to the application
/// below it. It only exists while translation is enabled.
pub fn open(app: &AppHandle, style: &OverlayStyle) -> tauri::Result<()> {
    if app.get_webview_window(LABEL).is_some() {
        return Ok(());
    }
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("overlay.html".into()))
        .title("Subtitles")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()?;
    place(app, &window, style)?;
    window.set_ignore_cursor_events(true)?;
    window.show()?;
    Ok(())
}

pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.destroy();
    }
}

pub fn apply_style(app: &AppHandle, style: &OverlayStyle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        place(app, &window, style)?;
        window.emit("overlay-style", style)?;
    }
    Ok(())
}

/// In edit mode the overlay accepts the mouse so it can be dragged around.
pub fn set_edit_mode(app: &AppHandle, editing: bool) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.set_ignore_cursor_events(!editing)?;
        window.emit("overlay-edit", editing)?;
    }
    Ok(())
}

pub fn current_position(app: &AppHandle) -> Option<PhysicalPosition<i32>> {
    app.get_webview_window(LABEL)?.outer_position().ok()
}

fn place(app: &AppHandle, window: &WebviewWindow, style: &OverlayStyle) -> tauri::Result<()> {
    let monitor = match style.anchor {
        Anchor::Custom => app.monitor_from_point(style.x as f64, style.y as f64)?,
        _ => None,
    };
    let Some(monitor) = monitor.or(app.primary_monitor()?) else {
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();

    let width = area.size.width * style.width_percent / 100;
    let line_height = style.font_size as f64 * 1.45;
    let block = if style.show_original { line_height * 1.75 } else { line_height };
    let height = ((block * style.max_lines as f64 + 32.0) * scale) as u32;

    let centered_x = area.position.x + (area.size.width as i32 - width as i32) / 2;
    let margin = (EDGE_MARGIN * scale) as i32;
    let (x, y) = match style.anchor {
        Anchor::Bottom => (
            centered_x,
            area.position.y + area.size.height as i32 - height as i32 - margin,
        ),
        Anchor::Top => (centered_x, area.position.y + margin),
        Anchor::Custom => {
            // Keep the window on screen even if the monitor layout changed.
            let max_x = area.position.x + area.size.width as i32 - width as i32;
            let max_y = area.position.y + area.size.height as i32 - height as i32;
            (
                style.x.clamp(area.position.x, max_x.max(area.position.x)),
                style.y.clamp(area.position.y, max_y.max(area.position.y)),
            )
        }
    };
    window.set_size(PhysicalSize::new(width, height))?;
    window.set_position(PhysicalPosition::new(x, y))?;
    Ok(())
}
