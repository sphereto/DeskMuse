//! Animation clips: `.vrma` files named after the slot they fill (`dance.vrma`), or after the slot and a name of
//! their own when there are several for it (`dance.salsa.vrma`).
//!
//! Hers come with the app (every such file in `characters/koharu/animations`, put in by build.rs). The user's are in
//! an `animations` folder next to the settings. If the user fills a slot, their clips are used there instead of hers.
//! The page asks by the names it was given, so it can never name any other file.

use crate::engine::SettingsFile;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager};

/// The slots a clip can fill. The renderer has the same list (`packages/stage/src/clips.ts`).
const SLOTS: [&str; 16] = [
    "idle.stand",
    "idle.look_around",
    "idle.shift_weight",
    "idle.stretch",
    "idle.tilt_head",
    "idle.yawn",
    "reaction.pat",
    "reaction.poke",
    "reaction.alert",
    "gesture.talk",
    "sit.edge",
    "sit.floor",
    "sleep.floor",
    "held.dangle",
    "dance",
    "due.knock",
];
/// Far more than any clip needs; a bigger file is a mistake.
const MAX_BYTES: u64 = 20 * 1024 * 1024;

// `HERS: &[(&str, &[u8])]`, file names (without the ending) and contents, sorted by name.
include!(concat!(env!("OUT_DIR"), "/clips.rs"));

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Clip {
    slot: &'static str,
    /// The file name without `.vrma`.
    name: String,
}

/// Where the user's clips go. `None` in a run that keeps nothing on disk.
pub fn folder(app: &AppHandle) -> Option<PathBuf> {
    let settings = app.state::<SettingsFile>();
    Some(settings.0.as_deref()?.parent()?.join("animations"))
}

/// The slot a name belongs to: the slot itself, or the slot, a dot and anything.
fn slot_of(name: &str) -> Option<&'static str> {
    SLOTS.into_iter().find(|slot| {
        name.strip_prefix(slot)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.') && rest.len() > 1)
    })
}

/// "Dance.Salsa.VRMA" gives "dance.salsa".
fn name_of(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?.to_lowercase();
    Some(name.strip_suffix(".vrma")?.to_string())
}

pub fn suits(path: &Path) -> bool {
    name_of(path).is_some()
}

/// The user's clips where there are any, hers in the other slots. Sorted by name.
fn choose(mut users: Vec<String>, hers: impl Iterator<Item = &'static str>) -> Vec<Clip> {
    users.sort();
    let mut clips: Vec<Clip> = users
        .into_iter()
        .filter_map(|name| {
            Some(Clip {
                slot: slot_of(&name)?,
                name,
            })
        })
        .collect();
    let filled: Vec<&str> = clips.iter().map(|clip| clip.slot).collect();
    clips.extend(hers.filter_map(|name| {
        let slot = slot_of(name).filter(|slot| !filled.contains(slot))?;
        Some(Clip {
            slot,
            name: name.into(),
        })
    }));
    clips
}

fn users_files(app: &AppHandle) -> Vec<PathBuf> {
    folder(app)
        .and_then(|dir| fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| suits(path) && path.is_file())
        .collect()
}

#[tauri::command]
pub fn list_animations(app: AppHandle) -> Vec<Clip> {
    choose(
        users_files(&app)
            .iter()
            .filter_map(|p| name_of(p))
            .collect(),
        HERS.iter().map(|(name, _)| *name),
    )
}

/// The names in use, for the settings panel.
pub fn found(app: &AppHandle) -> Vec<String> {
    list_animations(app.clone())
        .into_iter()
        .map(|clip| clip.name)
        .collect()
}

#[tauri::command]
pub async fn read_animation(app: AppHandle, name: String) -> Result<Response, String> {
    if slot_of(&name).is_none() {
        return Err(format!("no slot for '{name}'"));
    }
    if let Some(path) = users_files(&app)
        .into_iter()
        .find(|path| name_of(path).as_ref() == Some(&name))
    {
        return read(&path).map(Response::new);
    }
    HERS.iter()
        .find(|(hers, _)| *hers == name)
        .map(|(_, bytes)| Response::new(bytes.to_vec()))
        .ok_or_else(|| format!("there is no clip '{name}'"))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err("the file is larger than 20 MB".into());
    }
    fs::read(path).map_err(|e| e.to_string())
}

/// Clips dropped on her: copies them into the folder and shows the last one at once. Returns what she says.
pub fn use_files(app: &AppHandle, paths: &[PathBuf]) -> String {
    let mut added = Vec::new();
    let mut problem = None;
    for path in paths {
        match install(app, path) {
            Ok(name) => added.push(name),
            Err(why) => problem = Some(why),
        }
    }
    let Some(last) = added.last() else {
        return problem.unwrap_or_else(|| "There was no animation in that.".into());
    };
    let _ = app.emit_to(crate::STAGE, "clips-changed", last);
    let _ = app.emit("her-changed", ());
    match (added.len(), problem) {
        (_, Some(why)) => why,
        (1, None) => "Ooh, a new move! Watch.".into(),
        (n, None) => format!("Ooh, {n} new moves! Watch."),
    }
}

fn install(app: &AppHandle, path: &Path) -> Result<String, String> {
    let file = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = name_of(path).ok_or("That isn\u{2019}t an animation.")?;
    if slot_of(&name).is_none() {
        return Err(format!(
            "I don\u{2019}t know when to use {file}. Name it after a moment, like dance.vrma or idle.stand.vrma. The list is in Settings."
        ));
    }
    let bytes = read(path).map_err(|e| format!("I couldn\u{2019}t read {file}: {e}."))?;
    if !crate::character::glb_extensions(&bytes)
        .is_some_and(|found| found["VRMC_vrm_animation"].is_object())
    {
        return Err(format!("{file} isn\u{2019}t a working VRM animation."));
    }
    let dir = folder(app).ok_or("This run has nowhere to keep animations.")?;
    let to = dir.join(format!("{name}.vrma"));
    // Dropping a file from the folder itself: it is already there.
    let same = fs::canonicalize(path).ok().zip(fs::canonicalize(&to).ok());
    if same.is_none_or(|(a, b)| a != b) {
        fs::create_dir_all(&dir)
            .and_then(|()| fs::write(&to, bytes))
            .map_err(|e| format!("I couldn\u{2019}t keep {file}: {e}."))?;
    }
    Ok(name)
}

/// The renderer could not use a clip that was just dropped.
#[tauri::command]
pub fn clip_failed(app: AppHandle, name: String, reason: String) {
    let _ = app
        .state::<crate::engine::EngineHandle>()
        .say(format!("I couldn\u{2019}t do {name}: {reason}."));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_belong_to_slots() {
        assert_eq!(slot_of("dance"), Some("dance"));
        assert_eq!(slot_of("dance.salsa"), Some("dance"));
        assert_eq!(slot_of("idle.stand.a"), Some("idle.stand"));
        assert_eq!(slot_of("dancer"), None);
        assert_eq!(slot_of("dance."), None);
        assert_eq!(slot_of("idle"), None);
        assert_eq!(
            name_of(Path::new("x/Dance.Salsa.VRMA")).as_deref(),
            Some("dance.salsa")
        );
        assert_eq!(name_of(Path::new("dance.vrm")), None);
    }

    #[test]
    fn the_users_clips_replace_hers_slot_by_slot() {
        let names: Vec<String> = choose(
            vec!["dance.b".into(), "nonsense".into(), "dance.a".into()],
            ["dance", "idle.stand"].into_iter(),
        )
        .into_iter()
        .map(|clip| clip.name)
        .collect();
        assert_eq!(names, ["dance.a", "dance.b", "idle.stand"]);
    }

    #[test]
    fn every_clip_that_ships_can_be_used() {
        for (name, bytes) in HERS {
            assert!(slot_of(name).is_some(), "{name}.vrma fits no slot");
            assert!(
                crate::character::glb_extensions(bytes)
                    .is_some_and(|found| found["VRMC_vrm_animation"].is_object()),
                "{name}.vrma is not a VRM animation"
            );
        }
    }
}
