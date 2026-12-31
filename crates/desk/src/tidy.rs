//! Sorting the loose files of a folder into folders by kind, and putting them back.
//!
//! Nothing is deleted, replaced or opened, folders already there are left alone, and files only move inside the folder
//! they were in.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const KINDS: [(&str, &[&str]); 6] = [
    (
        "Pictures",
        &[
            "jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic", "tif", "tiff", "psd",
        ],
    ),
    (
        "Videos",
        &["mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v"],
    ),
    ("Music", &["mp3", "wav", "flac", "ogg", "m4a", "aac", "wma"]),
    (
        "Documents",
        &[
            "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "ppt",
            "pptx", "odp", "epub",
        ],
    ),
    ("Archives", &["zip", "rar", "7z", "tar", "gz", "iso"]),
    ("Installers", &["exe", "msi", "msix", "appx"]),
];

/// A folder with any of these belongs to a program or a project, where moving files breaks things.
const KEEP_OUT: [&str; 9] = [
    ".git",
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "CMakeLists.txt",
    "node_modules",
    "unins000.exe",
    "Program Files",
    "Windows",
];

pub const MOST_FILES: usize = 3000;
/// A file touched this recently may still be being written.
const FRESH: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub folder: PathBuf,
    /// Each file with the name of the folder it goes into.
    pub moves: Vec<(PathBuf, &'static str)>,
}

/// One file that was moved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Moved {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// What was done, kept so that it can be undone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Done {
    pub moved: Vec<Moved>,
    /// Folders that were made for it.
    pub made: Vec<PathBuf>,
    pub failed: usize,
}

fn kind_of(path: &Path) -> Option<&'static str> {
    let ending = path.extension()?.to_str()?.to_ascii_lowercase();
    KINDS
        .iter()
        .find(|(_, endings)| endings.contains(&ending.as_str()))
        .map(|(kind, _)| *kind)
}

/// Works out what would go where. The error is a sentence she can say.
pub fn plan(folder: &Path, now: SystemTime) -> Result<Plan, String> {
    // A drive, or something too close to one, is never one person's untidy folder.
    if folder.components().count() < 3 {
        return Err("I\u{2019}d rather not touch that folder.".into());
    }
    let entries: Vec<fs::DirEntry> = fs::read_dir(folder)
        .map_err(|_| "I couldn\u{2019}t open that folder.".to_string())?
        .flatten()
        .collect();
    let of_a_program = entries.iter().any(|entry| {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        KEEP_OUT.iter().any(|k| name.eq_ignore_ascii_case(k))
            || name.to_ascii_lowercase().ends_with(".dll")
            || name.to_ascii_lowercase().ends_with(".sln")
    });
    if of_a_program {
        return Err(
            "That looks like the folder of a program or a project. Moving things could break it."
                .into(),
        );
    }
    let mut moves = Vec::new();
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();
        let hidden = name.to_string_lossy().starts_with(['.', '~']);
        // Does not follow links, so a link to a file is left alone too.
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let fresh = meta
            .modified()
            .ok()
            .and_then(|at| now.duration_since(at).ok())
            .is_none_or(|age| age < FRESH);
        if !meta.is_file() || hidden || is_hidden(&meta) || fresh {
            continue;
        }
        if let Some(kind) = kind_of(&path) {
            moves.push((path, kind));
        }
    }
    if moves.len() > MOST_FILES {
        return Err(format!(
            "That is more than {MOST_FILES} files. I\u{2019}d rather not move so many at once."
        ));
    }
    moves.sort();
    Ok(Plan {
        folder: folder.to_path_buf(),
        moves,
    })
}

#[cfg(windows)]
fn is_hidden(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // Hidden or system.
    meta.file_attributes() & 0x6 != 0
}

#[cfg(not(windows))]
fn is_hidden(_: &fs::Metadata) -> bool {
    false
}

impl Plan {
    /// "12 to Pictures, 3 to Music".
    pub fn describe(&self) -> String {
        KINDS
            .iter()
            .filter_map(|(kind, _)| {
                let count = self.moves.iter().filter(|(_, k)| k == kind).count();
                (count > 0).then(|| format!("{count} to {kind}"))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn carry_out(&self) -> Done {
        let mut done = Done::default();
        for (from, kind) in &self.moves {
            let into = self.folder.join(kind);
            if !into.exists() {
                if fs::create_dir(&into).is_err() {
                    done.failed += 1;
                    continue;
                }
                done.made.push(into.clone());
            }
            let still_there = fs::symlink_metadata(from).is_ok_and(|m| m.is_file());
            match free_name(&into, from).filter(|_| still_there && into.is_dir()) {
                Some(to) if fs::rename(from, &to).is_ok() => done.moved.push(Moved {
                    from: from.clone(),
                    to,
                }),
                _ => done.failed += 1,
            }
        }
        done
    }
}

/// A name nothing has yet: "a.png", or else "a (2).png".
fn free_name(into: &Path, file: &Path) -> Option<PathBuf> {
    let free = |path: &PathBuf| fs::symlink_metadata(path).is_err();
    let first = into.join(file.file_name()?);
    if free(&first) {
        return Some(first);
    }
    let stem = file.file_stem()?.to_string_lossy();
    let ending = file.extension()?.to_string_lossy();
    (2..1000)
        .map(|n| into.join(format!("{stem} ({n}).{ending}")))
        .find(free)
}

/// Moves everything back that is still where it was put. Returns how many went back and how many could not.
pub fn put_back(done: &Done) -> (usize, usize) {
    let mut back = 0;
    for Moved { from, to } in &done.moved {
        let home_is_free = fs::symlink_metadata(from).is_err();
        if home_is_free && fs::rename(to, from).is_ok() {
            back += 1;
        }
    }
    for folder in &done.made {
        // Only succeeds if it is empty.
        let _ = fs::remove_dir(folder);
    }
    (back, done.moved.len() - back)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("deskmuse-tidy-{name}-{}", std::process::id()))
            .join("Downloads");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for file in files {
            fs::write(dir.join(file), file).unwrap();
        }
        dir
    }

    fn later() -> SystemTime {
        SystemTime::now() + Duration::from_secs(3600)
    }

    #[test]
    fn sorts_and_puts_back() {
        let dir = folder(
            "sort",
            &["a.png", "b.PDF", "c.crdownload", "d.lnk", "~$b.docx", "e"],
        );
        fs::create_dir(dir.join("Pictures")).unwrap();
        fs::write(dir.join("Pictures/a.png"), "the older one").unwrap();
        let plan = plan(&dir, later()).unwrap();
        assert_eq!(plan.describe(), "1 to Pictures, 1 to Documents");
        let done = plan.carry_out();
        assert_eq!((done.moved.len(), done.failed), (2, 0));
        // The file that was already there is untouched.
        let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(read("Pictures/a.png"), "the older one");
        assert_eq!(read("Pictures/a (2).png"), "a.png");
        assert_eq!(read("Documents/b.PDF"), "b.PDF");
        assert!(dir.join("c.crdownload").exists() && dir.join("d.lnk").exists());

        // Something new took the old place of one of them.
        fs::write(dir.join("a.png"), "new").unwrap();
        assert_eq!(put_back(&done), (1, 1));
        assert_eq!(read("a.png"), "new");
        assert_eq!(read("b.PDF"), "b.PDF");
        assert!(!dir.join("Documents").exists() && dir.join("Pictures").exists());
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn keeps_its_hands_off() {
        let dir = folder("program", &["game.exe", "engine.dll", "a.png"]);
        assert!(plan(&dir, later()).unwrap_err().contains("program"));
        assert!(plan(Path::new("/"), later()).is_err());
        let fresh = folder("fresh", &["a.png"]);
        assert!(plan(&fresh, SystemTime::now()).unwrap().moves.is_empty());
        for dir in [dir, fresh] {
            fs::remove_dir_all(dir.parent().unwrap()).unwrap();
        }
    }
}
