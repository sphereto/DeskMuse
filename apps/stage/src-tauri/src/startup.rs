//! Opening DeskMuse: a small loading window that follows the real loading, then (when you opened the app yourself)
//! a short intro that is only for looks, then her.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

const SPLASH: &str = "splash";
const INTRO: &str = "intro";
/// Long enough not to look like a flicker on a fast PC.
const SHORTEST: Duration = Duration::from_millis(500);
/// Never leave the loading window stuck.
const LONGEST: Duration = Duration::from_secs(30);
const INTRO_LIMIT: Duration = Duration::from_secs(20);
/// Set on the command line by the "Start with Windows" entry.
pub const AT_STARTUP: &str = "--autostart";

/// What the loading window shows.
#[derive(Serialize, Clone)]
pub struct Progress {
    progress: u8,
    text: String,
    /// Its contents fade out before the intro grows from it.
    leaving: bool,
}

pub struct Startup {
    now: Mutex<Progress>,
    finished: Mutex<bool>,
    /// The loading window has asked for its contents, so it is on screen.
    drawn: AtomicBool,
}

fn update(app: &AppHandle, change: impl FnOnce(&mut Progress)) {
    if let Some(startup) = app.try_state::<Startup>() {
        change(&mut startup.now.lock().unwrap_or_else(|p| p.into_inner()));
    }
}

/// A real step has been reached. Progress never goes backwards.
pub fn step(app: &AppHandle, progress: u8, text: &str) {
    update(app, |now| {
        if progress > now.progress {
            now.progress = progress;
            now.text = text.to_string();
        }
    });
}

/// Before anything else starts: the engine asks whether she has arrived long before her window exists.
pub fn prepare(app: &AppHandle) {
    app.manage(Startup {
        now: Mutex::new(Progress {
            progress: 20,
            text: "Loading Koharu’s model…".into(),
            leaving: false,
        }),
        finished: Mutex::new(false),
        drawn: AtomicBool::new(false),
    });
}

/// Keeps her window hidden and shows the loading window. Call right after her window is opened.
pub fn begin(app: &AppHandle) -> tauri::Result<()> {
    crate::hold_stage(app, true);
    WebviewWindowBuilder::new(app, SPLASH, WebviewUrl::App("splash.html".into()))
        .title("DeskMuse")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .inner_size(640.0, 380.0)
        .center()
        .build()?;
    let app = app.clone();
    std::thread::spawn(move || supervise(&app));
    Ok(())
}

fn supervise(app: &AppHandle) {
    let opened = Instant::now();
    // The shortest time counts from when the loading window can be seen, not from when it was asked for.
    while opened.elapsed() < Duration::from_secs(3)
        && !app.state::<Startup>().drawn.load(Ordering::SeqCst)
    {
        std::thread::sleep(Duration::from_millis(20));
    }
    let started = Instant::now();
    while started.elapsed() < LONGEST && !crate::stage_is_ready(app) {
        std::thread::sleep(Duration::from_millis(50));
    }
    if crate::stage_is_ready(app) {
        step(app, 100, "Ready");
    }
    std::thread::sleep(SHORTEST.saturating_sub(started.elapsed()));
    std::thread::sleep(Duration::from_millis(200));
    // No intro at Windows startup, over a game or presentation, or when switched off for testing.
    let skip = std::env::args().any(|a| a == AT_STARTUP)
        || std::env::var_os("COMPANION_NO_INTRO").is_some()
        || app.state::<crate::Fullscreen>().0.load(Ordering::SeqCst);
    if skip {
        return finish(app);
    }
    if let Err(e) = open_intro(app) {
        eprintln!("warning: no intro: {e}");
        return finish(app);
    }
    std::thread::sleep(INTRO_LIMIT);
    if !is_finished(app) {
        eprintln!("warning: the intro ran out of time");
        finish(app);
    }
}

fn open_intro(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let monitor = app.primary_monitor()?.ok_or("no primary monitor")?;
    // Sized from the start, so it never flashes up as a small window.
    let area = monitor.size().to_logical::<f64>(monitor.scale_factor());
    let window = WebviewWindowBuilder::new(app, INTRO, WebviewUrl::App("intro.html".into()))
        .inner_size(area.width, area.height - 1.0)
        .position(0.0, 0.0)
        .title("DeskMuse intro")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .build()?;
    window.set_position(PhysicalPosition::new(
        monitor.position().x,
        monitor.position().y,
    ))?;
    // One pixel short, like her window: an exact fit would count as a full-screen app and hide her.
    window.set_size(PhysicalSize::new(
        monitor.size().width,
        monitor.size().height.saturating_sub(1),
    ))?;
    Ok(())
}

pub fn is_finished(app: &AppHandle) -> bool {
    *app.state::<Startup>()
        .finished
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn close(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        // Hidden first, so it leaves the screen even if closing is slow.
        let _ = window.hide();
        let _ = window.destroy();
    }
}

/// Shows her and removes the startup windows. Safe to call more than once.
fn finish(app: &AppHandle) {
    let startup = app.state::<Startup>();
    let mut finished = startup.finished.lock().unwrap_or_else(|p| p.into_inner());
    if std::mem::replace(&mut *finished, true) {
        return;
    }
    crate::hold_stage(app, false);
    close(app, SPLASH);
    close(app, INTRO);
    crate::floating::open(app);
    if crate::logging() {
        eprintln!("[startup] finished");
    }
}

#[tauri::command]
pub fn startup_state(app: AppHandle) -> Progress {
    let startup = app.state::<Startup>();
    startup.drawn.store(true, Ordering::SeqCst);
    let now = startup.now.lock().unwrap_or_else(|p| p.into_inner());
    now.clone()
}

/// The intro has loaded and is about to cover the loading window, whose contents fade out first.
#[tauri::command]
pub fn intro_ready(app: AppHandle) {
    update(&app, |now| now.leaving = true);
}

#[tauri::command]
pub async fn intro_painted(app: AppHandle) {
    if crate::logging() {
        eprintln!("[startup] intro playing");
    }
    close(&app, SPLASH);
}

#[tauri::command]
pub async fn intro_reveal(app: AppHandle) {
    crate::hold_stage(&app, false);
}

/// Plays the intro even without a graphics card (for trying it on such a machine).
#[tauri::command]
pub fn intro_forced() -> bool {
    std::env::var_os("COMPANION_FORCE_INTRO").is_some()
}

#[tauri::command]
pub async fn intro_done(app: AppHandle) {
    finish(&app);
}
