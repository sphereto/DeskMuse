//! A script for testing the app with nobody at the keyboard (scripts/app_test.py). Development builds only.
//!
//! `COMPANION_SCRIPT` names a text file, one step per line:
//! `say <text>` acts as if typed, `echo <text>` speaks the text with the Windows voice and feeds the sound to
//! speech recognition, `wait <seconds>` pauses, `getspeech` presses the settings panel's speech download button,
//! `answer [minutes]` presses "Done" (or "more minutes") for what is due,
//! `copied` prints the text on the clipboard, `yes` presses the button that allows what she asks,
//! `drop <file>` acts as if the file was dropped on her, `mark <name>` prints the name for the test script to see,
//! `cover` and `uncover` act as if a full-screen app opened and closed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager};

/// Acting as if a full-screen app is in front.
static COVERED: AtomicBool = AtomicBool::new(false);

pub fn covered() -> bool {
    COVERED.load(Ordering::Relaxed)
}

/// `COMPANION_SLOW_START` seconds before her window opens, as on a slow PC: the engine is long awake by then.
pub fn slow_start() {
    if cfg!(debug_assertions)
        && let Some(secs) = std::env::var("COMPANION_SLOW_START")
            .ok()
            .and_then(|s| s.parse().ok())
    {
        std::thread::sleep(Duration::from_secs(secs));
    }
}

pub fn spawn(app: &AppHandle) {
    if !cfg!(debug_assertions) {
        return;
    }
    let Ok(path) = std::env::var("COMPANION_SCRIPT") else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || match std::fs::read_to_string(&path) {
        Ok(script) => {
            script.lines().for_each(|line| step(&app, line.trim()));
            // The test script waits for this line.
            eprintln!("[selftest] finished");
        }
        Err(e) => eprintln!("[selftest] cannot read {path}: {e}"),
    });
}

fn step(app: &AppHandle, line: &str) {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    match verb {
        "wait" => std::thread::sleep(Duration::from_secs(rest.parse().unwrap_or(1))),
        "say" => say(app, rest.to_string()),
        "echo" => {
            let heard = platform_win::speech::synthesize(rest)
                .and_then(|wav| crate::listen::read_wav(app, &wav));
            match heard {
                Ok(text) => {
                    eprintln!("[selftest] heard {text:?} for {rest:?}");
                    say(app, text);
                }
                Err(e) => eprintln!("[selftest] could not hear {rest:?}: {e}"),
            }
        }
        "answer" => {
            let snooze = rest.parse().ok();
            let _ = app
                .state::<crate::engine::EngineHandle>()
                .answer_due(snooze);
        }
        "copied" => eprintln!("[selftest] copied: {:?}", platform_win::clipboard::text()),
        "yes" => {
            let engine = app.state::<crate::engine::EngineHandle>();
            if let Err(e) = engine.allow() {
                eprintln!("[selftest] {e}");
            }
        }
        "drop" => crate::dropped(app, vec![rest.into()]),
        "getspeech" => match crate::speech_setup::install(app) {
            Ok(()) => eprintln!("[selftest] speech files are ready"),
            Err(e) => eprintln!("[selftest] could not get the speech files: {e}"),
        },
        "mark" => eprintln!("[selftest] mark {rest}"),
        "cover" => COVERED.store(true, Ordering::Relaxed),
        "uncover" => COVERED.store(false, Ordering::Relaxed),
        "" => {}
        other => eprintln!("[selftest] unknown step: {other}"),
    }
}

fn say(app: &AppHandle, text: String) {
    if let Err(e) = app.state::<crate::engine::EngineHandle>().chat(text) {
        eprintln!("[selftest] {e}");
    }
}
