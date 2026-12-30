//! The native half of "hand it to her". The page only ever sends a level; the file is the one you dropped.

use crate::quick::LastPicture;
use serde::Serialize;
use shrink::{LEVELS, Outcome};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone)]
struct Offer {
    name: String,
    before: u64,
    sizes: [u64; 3],
}

/// Whether she should offer a choice: only a JPEG has quality to give up.
pub fn suits(path: &std::path::Path) -> bool {
    shrink::format_of(path).is_some_and(|f| f == shrink::ImageFormat::Jpeg)
}

/// Works out what each level would give and asks her to show the choice. Slow, so call it off the main thread.
pub fn offer(app: &AppHandle, path: &std::path::Path) -> Result<(), String> {
    let (before, sizes) = shrink::sizes(path)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let offer = Offer {
        name: name.into_owned(),
        before,
        sizes,
    };
    app.emit_to(crate::STAGE, "squeeze-offer", offer)
        .map_err(|e| e.to_string())
}

/// Makes the copy and returns the line for the card.
#[tauri::command(async)]
pub fn squeeze_run(app: AppHandle, level: usize) -> Result<String, String> {
    let quality = *LEVELS.get(level).ok_or("unknown level")?;
    let picture: PathBuf = app
        .state::<LastPicture>()
        .get()
        .ok_or("Drop the picture on me again.")?;
    Ok(match shrink::shrink_at(&picture, quality)? {
        Outcome::Saved {
            copy,
            before,
            after,
        } => format!(
            "Saved {} next to it, {} down to {}.",
            copy.file_name().unwrap_or_default().to_string_lossy(),
            planner::dropped::size_text(before),
            planner::dropped::size_text(after)
        ),
        Outcome::AlreadySmall => "It is already about that small, so I kept it as it is.".into(),
    })
}
