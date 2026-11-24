use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::settings::{Anchor, Orientation, OverlayStyle};

pub const LABEL: &str = "overlay";

/// Distance between the subtitles and the screen edge, in logical pixels.
const EDGE_MARGIN: f64 = 48.0;

/// Share of the screen height the horizontal bar grows to while the history
/// view is open.
const HISTORY_HEIGHT: f64 = 0.6;

/// Screen rows reserved per sentence in the horizontal bar. Long sentences
/// wrap onto a second row; without the room their first row would be cut off.
/// The extra space is transparent and click-through, so it is invisible.
const ROWS_PER_SENTENCE: f64 = 2.0;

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
    place(app, &window, style, false)?;
    window.set_ignore_cursor_events(true)?;
    window.show()?;
    Ok(())
}

pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.destroy();
    }
}

pub fn apply_style(app: &AppHandle, style: &OverlayStyle, history: bool) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        place(app, &window, style, history)?;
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

/// The history view makes the overlay larger and lets it receive the mouse,
/// so earlier sentences can be scrolled with the wheel.
pub fn set_history(app: &AppHandle, style: &OverlayStyle, open: bool) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        place(app, &window, style, open)?;
        window.set_ignore_cursor_events(!open)?;
        window.emit("overlay-history", open)?;
    }
    Ok(())
}

/// Position to store as the custom anchor after the user dragged the overlay.
///
/// For the horizontal bar the stored point is the top-left of a bar with one
/// row per sentence, while the real window is taller and grows upwards from
/// the same bottom edge. Converting here keeps the subtitles exactly where
/// they were dropped.
pub fn custom_anchor(app: &AppHandle, style: &OverlayStyle) -> Option<PhysicalPosition<i32>> {
    let window = app.get_webview_window(LABEL)?;
    let position = window.outer_position().ok()?;
    if style.orientation == Orientation::Vertical {
        return Some(position);
    }
    let height = window.outer_size().ok()?.height as i32;
    let scale = window.scale_factor().ok()?;
    let (base, _) = bar_heights(style, scale);
    Some(PhysicalPosition::new(position.x, position.y + height - base))
}

/// Height of the horizontal bar with one row per sentence (the reference for
/// stored positions) and the real height with room for wrapped sentences.
fn bar_heights(style: &OverlayStyle, scale: f64) -> (i32, i32) {
    let line_height = style.font_size as f64 * 1.45;
    let block = if style.show_original { line_height * 1.75 } else { line_height };
    let rows = block * style.max_lines as f64;
    let base = ((rows + 32.0) * scale) as i32;
    let tall = ((rows * ROWS_PER_SENTENCE + 32.0) * scale) as i32;
    (base, tall)
}

fn place(
    app: &AppHandle,
    window: &WebviewWindow,
    style: &OverlayStyle,
    history: bool,
) -> tauri::Result<()> {
    let monitor = match style.anchor {
        Anchor::Custom => app.monitor_from_point(style.x as f64, style.y as f64)?,
        _ => None,
    };
    let Some(monitor) = monitor.or(app.primary_monitor()?) else {
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let (left, top) = (area.position.x, area.position.y);
    let (screen_w, screen_h) = (area.size.width as i32, area.size.height as i32);
    let margin = (EDGE_MARGIN * scale) as i32;
    let percent = |total: i32, p: u32| total * p as i32 / 100;

    let (width, height, x, y) = match style.orientation {
        Orientation::Horizontal => {
            let width = percent(screen_w, style.width_percent);
            let (base, tall) = bar_heights(style, scale);
            let height = if history {
                ((screen_h as f64 * HISTORY_HEIGHT) as i32).max(tall)
            } else {
                tall
            };
            let centered_x = left + (screen_w - width) / 2;
            let (x, y) = match style.anchor {
                Anchor::Top => (centered_x, top + margin),
                // The stored position is the top-left of a one row per
                // sentence bar; the real window grows upwards from the same
                // bottom edge (see `custom_anchor`).
                Anchor::Custom => (style.x, style.y + base - height),
                _ => (centered_x, top + screen_h - height - margin),
            };
            (width, height, x, y)
        }
        Orientation::Vertical => {
            let width = percent(screen_w, style.panel_width_percent);
            let height = percent(screen_h, style.panel_height_percent);
            let centered_y = top + (screen_h - height) / 2;
            let (x, y) = match style.anchor {
                Anchor::Left => (left + margin, centered_y),
                Anchor::Custom => (style.x, style.y),
                _ => (left + screen_w - width - margin, centered_y),
            };
            (width, height, x, y)
        }
    };

    // Keep the window on screen even if the monitor layout changed.
    let x = x.clamp(left, (left + screen_w - width).max(left));
    let y = y.clamp(top, (top + screen_h - height).max(top));
    window.set_size(PhysicalSize::new(width.max(1) as u32, height.max(1) as u32))?;
    window.set_position(PhysicalPosition::new(x, y))?;
    Ok(())
}
