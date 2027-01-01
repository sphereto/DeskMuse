//! The floating input bar, the history window and the Plans / Memory / Assistant / Settings panel. Only the bar shows by itself.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

const BAR: &str = "bar";
const HISTORY: &str = "history";
const PANEL: &str = "panel";

/// A reminder came due before the windows were made.
static DUE_EARLY: AtomicBool = AtomicBool::new(false);
/// She asked something before the windows were made, or during a full-screen app.
static QUESTION_WAITS: AtomicBool = AtomicBool::new(false);

const BAR_WIDTH: f64 = 440.0;
const BAR_HEIGHT: f64 = 72.0;
const HISTORY_WIDTH: f64 = 400.0;
const HISTORY_HEIGHT: f64 = 600.0;
const PANEL_WIDTH: f64 = 400.0;
const PANEL_HEIGHT: f64 = 760.0;
/// Room left under the bar for the taskbar.
const BOTTOM_GAP: f64 = 72.0;

/// Makes the windows. Call once, after startup has finished. Returns at once.
pub fn open(app: &AppHandle) {
    let app = app.clone();
    // Not on the caller's thread: making a window waits for the main one.
    std::thread::spawn(move || {
        if let Err(e) = build(&app) {
            eprintln!("could not open the input bar: {e}");
            return;
        }
        if DUE_EARLY.swap(false, Ordering::SeqCst)
            && !app.state::<crate::Fullscreen>().0.load(Ordering::SeqCst)
        {
            show_due(&app);
        }
        if QUESTION_WAITS.load(Ordering::SeqCst) {
            show_question(&app);
        }
        watch_fullscreen(&app);
    });
}

fn build(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if app.get_webview_window(BAR).is_some() {
        return Ok(());
    }
    // Made first and kept hidden, so it hears everything that is said from the start.
    let history = WebviewWindowBuilder::new(app, HISTORY, WebviewUrl::App("history.html".into()))
        .title("DeskMuse history")
        .inner_size(HISTORY_WIDTH, HISTORY_HEIGHT)
        .min_inner_size(320.0, 360.0)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .build()?;
    hide_on_close(&history);

    let mut panel = WebviewWindowBuilder::new(app, PANEL, WebviewUrl::App("panel.html".into()))
        .title("DeskMuse")
        .inner_size(PANEL_WIDTH, PANEL_HEIGHT)
        .min_inner_size(320.0, 360.0)
        .decorations(false)
        .visible(false)
        .focused(false);
    if let Some((at, height)) = panel_place(app) {
        panel = panel.inner_size(PANEL_WIDTH, height).position(at.x, at.y);
    }
    let panel = panel.build()?;
    hide_on_close(&panel);

    let mut bar = WebviewWindowBuilder::new(app, BAR, WebviewUrl::App("bar.html".into()))
        .title("DeskMuse input")
        .inner_size(BAR_WIDTH, BAR_HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false);
    // Bottom middle of the main screen. The page moves it to where it was left.
    if let Some(monitor) = app.primary_monitor()? {
        let scale = monitor.scale_factor();
        let size = monitor.size().to_logical::<f64>(scale);
        let origin = monitor.position().to_logical::<f64>(scale);
        bar = bar.position(
            origin.x + (size.width - BAR_WIDTH) / 2.0,
            origin.y + size.height - BAR_HEIGHT - BOTTOM_GAP,
        );
    }
    bar.build()?;
    Ok(())
}

/// Where the panel goes and how tall it is: centred in the room above the input bar, so it never covers the bar or
/// hides its own buttons behind it. Less than full height on a small or scaled screen, where its pages scroll.
fn panel_place(app: &AppHandle) -> Option<(LogicalPosition<f64>, f64)> {
    let monitor = app.primary_monitor().ok().flatten()?;
    let scale = monitor.scale_factor();
    let screen = monitor.size().to_logical::<f64>(scale);
    let origin = monitor.position().to_logical::<f64>(scale);
    let room = screen.height - BOTTOM_GAP - BAR_HEIGHT;
    let height = PANEL_HEIGHT.min(room - 16.0);
    let x = origin.x + (screen.width - PANEL_WIDTH) / 2.0;
    let y = origin.y + (room - height) / 2.0;
    Some((LogicalPosition::new(x, y), height))
}

/// Closing only hides the window, so it keeps what it has heard.
fn hide_on_close(window: &WebviewWindow) {
    let hidden = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = hidden.hide();
        }
    });
}

/// Keeps them out of the way of games and presentations.
fn watch_fullscreen(app: &AppHandle) {
    let mut hidden = false;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let fullscreen = app.state::<crate::Fullscreen>().0.load(Ordering::SeqCst);
        if fullscreen == hidden {
            continue;
        }
        hidden = fullscreen;
        if let Some(bar) = app.get_webview_window(BAR) {
            let _ = if fullscreen { bar.hide() } else { bar.show() };
        }
        if fullscreen {
            for label in [HISTORY, PANEL] {
                if let Some(window) = app.get_webview_window(label) {
                    let _ = window.hide();
                }
            }
        } else if QUESTION_WAITS.load(Ordering::SeqCst) {
            show_question(app);
        }
    }
}

/// Shows history above the bar, or below it when the bar is near the top.
pub fn show_history(app: &AppHandle) {
    let Some(history) = app.get_webview_window(HISTORY) else {
        return;
    };
    if let Some(bar) = app.get_webview_window(BAR)
        && let (Ok(at), Ok(scale)) = (bar.outer_position(), bar.scale_factor())
    {
        let at = at.to_logical::<f64>(scale);
        // A window that has never been shown may not know its size yet, so fall back to what it was made with.
        let size = history
            .outer_size()
            .ok()
            .map(|size| size.to_logical::<f64>(scale))
            .filter(|size| size.width > 0.0 && size.height > 0.0)
            .unwrap_or_else(|| LogicalSize::new(HISTORY_WIDTH, HISTORY_HEIGHT));
        let x = at.x + (BAR_WIDTH - size.width) / 2.0;
        let above = at.y - size.height;
        let y = if above >= 0.0 {
            above
        } else {
            at.y + BAR_HEIGHT
        };
        let _ = history.set_position(LogicalPosition::new(x, y));
    }
    let _ = history.show();
    let _ = history.set_focus();
}

pub fn hide_panel(app: &AppHandle) {
    QUESTION_WAITS.store(false, Ordering::SeqCst);
    if let Some(panel) = app.get_webview_window(PANEL) {
        let _ = panel.hide();
    }
}

/// Opens the panel on one of its pages: "plans", "memory", "assistant" or "settings".
pub fn show_panel(app: &AppHandle, tab: &str, focus: bool) {
    let Some(panel) = app.get_webview_window(PANEL) else {
        return;
    };
    let _ = app.emit_to(PANEL, "ui-panel-tab", tab);
    let _ = panel.set_always_on_top(false);
    let _ = panel.unminimize();
    let _ = panel.show();
    if focus {
        let _ = panel.set_focus();
    }
}

/// Shows her question in the panel. In front of everything until it is put away: asked aloud from inside another program,
/// it would otherwise open behind that. Waits if it cannot be shown now.
pub fn show_question(app: &AppHandle) {
    let covered = app.state::<crate::Fullscreen>().0.load(Ordering::SeqCst);
    let waits = covered || app.get_webview_window(PANEL).is_none();
    QUESTION_WAITS.store(waits, Ordering::SeqCst);
    if waits {
        return;
    }
    show_panel(app, "assistant", true);
    if let Some(panel) = app.get_webview_window(PANEL) {
        let _ = panel.set_always_on_top(true);
    }
}

/// A reminder is due. Shown now, or as soon as the windows exist.
pub fn show_due(app: &AppHandle) {
    if app.get_webview_window(PANEL).is_none() {
        DUE_EARLY.store(true, Ordering::SeqCst);
        return;
    }
    // Without taking the keyboard from what the user is doing.
    show_panel(app, "plans", false);
}

/// False if there is no input bar yet.
pub fn focus_bar(app: &AppHandle) -> bool {
    app.get_webview_window(BAR).is_some_and(|bar| {
        let focused = bar.show().is_ok() && bar.set_focus().is_ok();
        // The page inside needs the keyboard too, not only its window.
        let _ = bar.as_ref().set_focus();
        focused
    })
}

#[tauri::command]
pub async fn ui_history_toggle(app: AppHandle) {
    match app.get_webview_window(HISTORY) {
        Some(history) if history.is_visible().unwrap_or(false) => {
            let _ = history.hide();
        }
        _ => show_history(&app),
    }
}

#[tauri::command]
pub async fn ui_history_hide(app: AppHandle) {
    if let Some(history) = app.get_webview_window(HISTORY) {
        let _ = history.hide();
    }
}

#[tauri::command]
pub async fn ui_panel_hide(app: AppHandle) {
    hide_panel(&app);
}

/// Starts listening at the input bar, or stops if it already is.
pub fn toggle_mic(app: &AppHandle) {
    if focus_bar(app) {
        let _ = app.emit_to(BAR, "ui-mic", ());
    }
}

/// The wheel around the character opens or closes. While open its window takes the mouse everywhere and can have
/// the keyboard (for Esc and the arrow keys); otherwise it never takes focus. Returns whether the voice is muted.
#[tauri::command]
pub async fn ui_wheel(window: WebviewWindow, open: bool) -> bool {
    let app = window.app_handle();
    crate::set_menu_open(app, open);
    let _ = window.set_focusable(open);
    if open {
        let _ = window.set_focus();
    }
    crate::saved_settings(app).voice_muted
}

#[tauri::command]
pub async fn ui_wheel_action(app: AppHandle, action: String) {
    crate::menu_action(&app, &action);
}
