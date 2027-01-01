//! Downloads whisper.cpp and its English model into the speech folder, when the user presses the button for it.
//! Both files are pinned by checksum (ADR-0040), so what runs is exactly what was tested.

use crate::listen::{self, MODEL, PROGRAM};
use egress::download::{Checksum, Pinned, fetch};
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager};

const PROGRAM_ZIP: Pinned = Pinned {
    url: "https://github.com/ggml-org/whisper.cpp/releases/download/v1.9.2/whisper-bin-x64.zip",
    hosts: &["github.com", "githubusercontent.com"],
    checksum: Checksum::Sha256("49dcc16de826f20bd53d44f947a1ae49dfa81f86cad67a64d80820cb192d674a"),
    max_bytes: 100 * 1024 * 1024,
};
/// whisper.cpp publishes only a SHA-1 for its models (models/README.md).
const MODEL_FILE: Pinned = Pinned {
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
    hosts: &["huggingface.co", "hf.co"],
    checksum: Checksum::Sha1("137c40403d78fd54d454da0f9bd998f78703390c"),
    max_bytes: 200 * 1024 * 1024,
};
/// Roughly what arrives in all, for the percentage.
const TOTAL_BYTES: u64 = 156_000_000;
/// No single program file comes near this; a bigger one is not what we expect.
const MAX_UNPACKED: u64 = 200 * 1024 * 1024;

/// Set while a download runs. `stop` asks it to end.
#[derive(Default)]
pub struct Download {
    running: AtomicBool,
    stop: AtomicBool,
}

#[derive(Serialize, Clone)]
struct Progress {
    percent: u64,
}

/// "ready", "missing", "downloading", or "unavailable" where there is no program to download.
pub fn state(app: &AppHandle) -> &'static str {
    if app.state::<Download>().running.load(Ordering::SeqCst) {
        "downloading"
    } else if listen::is_ready(app) {
        "ready"
    } else if cfg!(all(windows, target_arch = "x86_64")) && listen::folder(app).is_some() {
        "missing"
    } else {
        "unavailable"
    }
}

/// Fetches whatever is missing. Safe to call again after a failure: finished files are kept.
pub fn install(app: &AppHandle) -> Result<(), String> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        return Err("there is no speech program to download for this system".into());
    }
    let dir = listen::folder(app).ok_or("this run has no folder for the speech files")?;
    let download = app.state::<Download>();
    if download.running.swap(true, Ordering::SeqCst) {
        return Err("it is already downloading".into());
    }
    download.stop.store(false, Ordering::SeqCst);
    let result = fetch_all(app, &dir);
    download.running.store(false, Ordering::SeqCst);
    result
}

fn fetch_all(app: &AppHandle, dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("could not make the speech folder: {e}"))?;
    let mut finished = 0;
    let mut shown = None;
    let mut fetch_one = |file: &Pinned, to: &Path| {
        let before = finished;
        fetch(file, to, &mut |arrived| {
            finished = before + arrived;
            let percent = (finished * 100 / TOTAL_BYTES).min(99);
            if shown != Some(percent) {
                shown = Some(percent);
                let _ = app.emit("speech-progress", Progress { percent });
            }
            !app.state::<Download>().stop.load(Ordering::SeqCst)
        })
    };
    if !dir.join(PROGRAM).is_file() {
        let zip = dir.join("whisper.zip");
        fetch_one(&PROGRAM_ZIP, &zip)?;
        let unpacked = unpack(&zip, dir);
        let _ = fs::remove_file(&zip);
        unpacked?;
    }
    if !dir.join(MODEL).is_file() {
        fetch_one(&MODEL_FILE, &dir.join(MODEL))?;
    }
    Ok(())
}

/// Takes the speech program and its libraries out of the archive. Folders inside it are ignored, so nothing can land
/// outside `dir`. The program itself comes last: once it is there, everything it needs is too.
fn unpack(zip: &Path, dir: &Path) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("could not unpack the speech program: {e}");
    let mut archive =
        zip::ZipArchive::new(fs::File::open(zip).map_err(|e| fail(&e))?).map_err(|e| fail(&e))?;
    let mut program = None;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| fail(&e))?;
        let path = entry.name().map_err(|e| fail(&e))?.into_owned();
        let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
        let library = name.to_ascii_lowercase().ends_with(".dll");
        if !library && name != PROGRAM {
            continue;
        }
        let mut bytes = Vec::new();
        entry
            .by_ref()
            .take(MAX_UNPACKED)
            .read_to_end(&mut bytes)
            .map_err(|e| fail(&e))?;
        if library {
            fs::write(dir.join(name), bytes).map_err(|e| fail(&e))?;
        } else {
            program = Some(bytes);
        }
    }
    let program = program.ok_or_else(|| fail(&"it is not in the archive"))?;
    let part = dir.join("program.part");
    fs::write(&part, program)
        .and_then(|()| fs::rename(&part, dir.join(PROGRAM)))
        .map_err(|e| fail(&e))
}

#[tauri::command]
pub async fn speech_install(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || install(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn speech_install_stop(app: AppHandle) {
    app.state::<Download>().stop.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn unpacking_takes_only_what_is_needed_and_stays_in_its_folder() {
        let dir = std::env::temp_dir().join(format!("deskmuse-unpack-{}", std::process::id()));
        let inside = dir.join("speech");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&inside).unwrap();
        let path = inside.join("whisper.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for name in [
            &format!("Release/{PROGRAM}"),
            "Release/whisper.dll",
            "../../escape.dll",
            "Release/whisper-server.exe",
            "Release/readme.txt",
        ] {
            zip.start_file(name, options).unwrap();
            zip.write_all(b"content").unwrap();
        }
        zip.finish().unwrap();

        unpack(&path, &inside).unwrap();
        fs::remove_file(&path).unwrap();
        let mut left: Vec<_> = fs::read_dir(&inside)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["escape.dll", PROGRAM, "whisper.dll"]);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "nothing outside");

        fs::write(&path, b"not a zip").unwrap();
        assert!(unpack(&path, &inside).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
