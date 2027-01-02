//! Which 3D model she wears. A `.vrm` file dropped on her is copied next to the settings and used from then on.
//!
//! The one before it is kept, so a file that turns out not to load can be undone without the user doing anything.

use crate::engine;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager};

/// Bigger models would take a gigabyte or more of memory once unpacked.
const MAX_BYTES: u64 = 300 * 1024 * 1024;

/// See docs/measurements/asset-ledger.md for where it is from and what its license allows.
const DEFAULT_MODEL: &[u8] = include_bytes!("../../../../characters/koharu/model.vrm");

struct Files {
    now: PathBuf,
    before: PathBuf,
    refused: PathBuf,
}

fn files(app: &AppHandle) -> Option<Files> {
    let dir = engine::data_dir(app)?;
    Some(Files {
        now: dir.join("character.vrm"),
        before: dir.join("character.before.vrm"),
        refused: dir.join("character.refused.vrm"),
    })
}

/// Whether the user has given her a look of their own.
pub fn is_own(app: &AppHandle) -> bool {
    files(app).is_some_and(|f| f.now.is_file())
}

pub fn suits(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("vrm"))
}

/// Checks and copies the file, then tells the renderer. Returns what she says about it.
pub fn use_file(app: &AppHandle, path: &Path) -> String {
    match install(app, path) {
        Ok(()) => {
            changed(app);
            "Let me get changed.".into()
        }
        Err(why) => format!("I can\u{2019}t wear that: {why}."),
    }
}

fn install(app: &AppHandle, path: &Path) -> Result<(), String> {
    let files = files(app).ok_or("this run has nowhere to keep it")?;
    let size = fs::metadata(path)
        .map_err(|_| "I couldn\u{2019}t read the file")?
        .len();
    if size > MAX_BYTES {
        return Err("it is larger than 300 MB".into());
    }
    let bytes = fs::read(path).map_err(|_| "I couldn\u{2019}t read the file")?;
    if !is_vrm(&bytes) {
        return Err("it isn\u{2019}t a working VRM file".into());
    }
    let fail = |e: std::io::Error| format!("I couldn\u{2019}t keep a copy ({e})");
    // Written in full beside the old one first, so a full disk cannot leave her with half a model.
    let part = files.now.with_extension("part");
    if let Err(e) = fs::write(&part, &bytes) {
        let _ = fs::remove_file(&part);
        return Err(fail(e));
    }
    if files.now.is_file() {
        fs::rename(&files.now, &files.before).map_err(fail)?;
    } else {
        // What came before is the built-in look, not some older file.
        let _ = fs::remove_file(&files.before);
    }
    fs::rename(&part, &files.now).map_err(fail)
}

/// VRM 0.x says "VRM", 1.0 says "VRMC_vrm".
fn is_vrm(bytes: &[u8]) -> bool {
    glb_extensions(bytes)
        .is_some_and(|found| found["VRM"].is_object() || found["VRMC_vrm"].is_object())
}

/// The top-level extensions of a binary glTF file, which say what kind of file it is. `None` if it is not a whole one.
pub fn glb_extensions(bytes: &[u8]) -> Option<serde_json::Value> {
    let number = |at: usize| {
        let four = bytes.get(at..at + 4)?.try_into().ok()?;
        usize::try_from(u32::from_le_bytes(four)).ok()
    };
    // A broken-off download is shorter than it says.
    let whole = bytes.get(..4)? == b"glTF"
        && number(4)? == 2
        && number(8)? <= bytes.len()
        && bytes.get(16..20)? == b"JSON";
    if !whole {
        return None;
    }
    let json = bytes.get(20..20usize.checked_add(number(12)?)?)?;
    let mut json: serde_json::Value = serde_json::from_slice(json).ok()?;
    Some(json["extensions"].take())
}

/// Has the renderer load her again, and an open settings panel look again.
fn changed(app: &AppHandle) {
    let _ = app.emit_to(crate::STAGE, "character-changed", ());
    let _ = app.emit("her-changed", ());
}

/// The model to wear, as raw bytes: the user's, or else (and always with `built_in`) the one she came with.
#[tauri::command]
pub async fn read_model(app: AppHandle, built_in: bool) -> Response {
    let own = || Response::new(DEFAULT_MODEL.to_vec());
    if built_in {
        return own();
    }
    let theirs = files(&app).map(|f| f.now).filter(|now| now.is_file());
    let Some(path) = std::env::var_os("COMPANION_VRM")
        .map(PathBuf::from)
        .or(theirs)
        .or_else(development_model)
    else {
        return own();
    };
    match fs::read(&path) {
        Ok(bytes) => Response::new(bytes),
        // Locked by another program, perhaps. The file stays where it is for the next start.
        Err(e) => {
            eprintln!("warning: cannot read {}: {e}", path.display());
            // The intro asks for the same file; once is enough.
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Ordering::SeqCst) {
                let _ = app.state::<engine::EngineHandle>().say(
                    "I couldn\u{2019}t open your character\u{2019}s file, so I came as myself."
                        .into(),
                );
            }
            own()
        }
    }
}

/// `assets-local/model.vrm`, looked for upward from the working directory and from the program.
fn development_model() -> Option<PathBuf> {
    let starts = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    starts.into_iter().flatten().find_map(|start| {
        start
            .ancestors()
            .map(|dir| dir.join("assets-local").join("model.vrm"))
            .find(|path| path.is_file())
    })
}

/// The renderer could not show the user's file. Goes back to the look before it. Returns whether there is
/// something else to try.
#[tauri::command]
pub async fn character_failed(app: AppHandle, reason: String) -> bool {
    eprintln!("warning: the character file was not used: {reason}");
    let Some(files) = files(&app).filter(|f| f.now.is_file()) else {
        return false;
    };
    // Set aside, not deleted: it may be the user's only copy by now.
    if fs::rename(&files.now, &files.refused).is_err() {
        return false;
    }
    let _ = fs::rename(&files.before, &files.now);
    let _ = app.emit("her-changed", ());
    let _ = app
        .state::<engine::EngineHandle>()
        .say("That character didn\u{2019}t load, so I changed back.".into());
    true
}

/// Nothing could be drawn: not the user's model and not her own. Says so in a plain window, once.
#[tauri::command]
pub async fn cannot_show(app: AppHandle, why: String) {
    static SAID: AtomicBool = AtomicBool::new(false);
    eprintln!("warning: she cannot be shown: {why}");
    crate::startup::finish(&app);
    if SAID.swap(true, Ordering::SeqCst) {
        return;
    }
    let text = if why == "graphics" {
        "Koharu can\u{2019}t appear because this PC\u{2019}s graphics could not be started.\n\n\
         Updating the graphics driver and restarting the PC usually fixes this."
    } else {
        "Koharu couldn\u{2019}t be loaded.\n\n\
         Close some other programs and start DeskMuse again. If it keeps happening, install it again: \
         your reminders and settings are kept."
    };
    std::thread::spawn(move || platform_win::notice::show("DeskMuse", text));
}

/// Back to the look she came with. The user's file stays, under its "before" name.
#[tauri::command]
pub async fn character_reset(app: AppHandle) -> Result<(), String> {
    let files = files(&app).ok_or("this run has nowhere to keep files")?;
    if files.now.is_file() {
        fs::rename(&files.now, &files.before).map_err(|e| format!("could not change back: {e}"))?;
    }
    changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glb(json: &str) -> Vec<u8> {
        let mut file = b"glTF".to_vec();
        for number in [2, 20 + json.len() as u32, json.len() as u32] {
            file.extend(number.to_le_bytes());
        }
        file.extend(b"JSON");
        file.extend(json.as_bytes());
        file
    }

    #[test]
    fn only_whole_vrm_files_are_accepted() {
        assert!(is_vrm(DEFAULT_MODEL));
        assert!(is_vrm(&glb(r#"{"extensions":{"VRMC_vrm":{}}}"#)));
        assert!(!is_vrm(&glb(r#"{"extensions":{}}"#)), "plain 3D model");
        assert!(!is_vrm(&glb("not json")));
        assert!(
            !is_vrm(&DEFAULT_MODEL[..DEFAULT_MODEL.len() / 2]),
            "cut off"
        );
        assert!(!is_vrm(b"PK\x03\x04 a zip file"));
        assert!(!is_vrm(b""));
        assert!(!is_vrm(
            b"glTF\x02\0\0\0\xff\xff\xff\xff\xff\xff\xff\xffJSON"
        ));
    }

    #[test]
    fn the_ending_decides_what_is_tried() {
        assert!(suits(Path::new("C:/Me/Miku.VRM")));
        assert!(!suits(Path::new("notes.vrma")));
        assert!(!suits(Path::new("vrm")));
    }
}
