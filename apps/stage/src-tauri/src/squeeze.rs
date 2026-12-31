//! The native half of "hand it to her". The page only ever sends a level; the file is the one you dropped.

use crate::quick::LastPicture;
use crate::voice::Voice;
use serde::Serialize;
use shrink::{LEVELS, Outcome};
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone)]
struct Offer {
    id: u64,
    name: String,
    before: u64,
    /// `None` while she is still working them out.
    sizes: Option<[u64; 3]>,
}

#[derive(Serialize)]
pub struct Done {
    line: String,
    saved: bool,
}

/// Whether she should offer a choice: only a JPEG has quality to give up.
pub fn suits(path: &Path) -> bool {
    shrink::format_of(path).is_some_and(|f| f == shrink::ImageFormat::Jpeg)
}

/// Puts away whatever choice is showing.
pub fn close(app: &AppHandle) {
    let _ = app.emit_to(crate::STAGE, "squeeze-offer", None::<Offer>);
}

/// Shows the card at once, then fills in the sizes. Slow, so call it off the main thread.
pub fn offer(app: &AppHandle, id: u64, path: &Path) -> Result<(), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut offer = Offer {
        id,
        name: name.into_owned(),
        before: 0,
        sizes: None,
    };
    let show = |offer: &Offer| {
        app.emit_to(crate::STAGE, "squeeze-offer", offer.clone())
            .map_err(|e| e.to_string())
    };
    show(&offer)?;
    let found = shrink::sizes(path);
    // Something else may have been dropped while she was working.
    if app.state::<LastPicture>().of(id).is_none() {
        return Ok(());
    }
    let (before, sizes) = found.inspect_err(|_| close(app))?;
    offer.before = before;
    offer.sizes = Some(sizes);
    show(&offer)
}

/// Makes the copy, says how it went and returns the line for the card.
#[tauri::command(async)]
pub fn squeeze_run(app: AppHandle, id: u64, level: usize) -> Result<Done, String> {
    let quality = *LEVELS.get(level).ok_or("unknown level")?;
    let picture = app
        .state::<LastPicture>()
        .of(id)
        .ok_or("Drop the picture on me again.")?;
    let (line, saved) = match shrink::shrink_at(&picture, quality)? {
        Outcome::Saved {
            copy,
            before,
            after,
        } => {
            let line = format!(
                "Saved {} next to it, {} down to {}.",
                copy.file_name().unwrap_or_default().to_string_lossy(),
                planner::dropped::size_text(before),
                planner::dropped::size_text(after)
            );
            app.state::<LastPicture>().saved(id, copy);
            (line, true)
        }
        Outcome::AlreadySmall => (
            "It is already about that small, so I kept it as it is.".into(),
            false,
        ),
    };
    app.state::<Voice>().say(&line);
    Ok(Done { line, saved })
}

/// Opens the folder with the copy picked out.
#[tauri::command]
pub fn squeeze_show(app: AppHandle, id: u64) -> Result<(), String> {
    let copy = app
        .state::<LastPicture>()
        .copy_of(id)
        .ok_or("That copy is no longer the latest one.")?;
    platform_win::apps::show_file(&copy)
}
