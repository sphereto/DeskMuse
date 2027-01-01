//! What she says about files dropped on her. Only names, kinds and sizes are read, never what is inside a file.

use std::fs;
use std::path::{Path, PathBuf};

/// Stops counting here, so dropping a whole drive cannot keep her busy for minutes.
const MOST: u64 = 20_000;

#[derive(Default)]
struct Count {
    files: u64,
    folders: u64,
    bytes: u64,
}

impl Count {
    fn full(&self) -> bool {
        self.files + self.folders >= MOST
    }
}

/// One line about what was dropped, or `None` if nothing was.
pub fn describe(paths: &[PathBuf]) -> Option<String> {
    let mut count = Count::default();
    match paths {
        [] => None,
        [only] => {
            let Ok(meta) = fs::symlink_metadata(only) else {
                return Some("I couldn\u{2019}t look at that.".into());
            };
            if meta.is_dir() {
                count_inside(only, &mut count);
                Some(if count.files + count.folders == 0 {
                    "An empty folder.".into()
                } else {
                    format!("A folder with {}.", totals(&count))
                })
            } else {
                Some(format!("{}, {}.", kind_of(only), size_text(meta.len())))
            }
        }
        many => {
            for path in many {
                let Ok(meta) = fs::symlink_metadata(path) else {
                    continue;
                };
                if meta.is_dir() {
                    // The folder itself is one of the things dropped; what is in it only adds to the size.
                    let mut inside = Count::default();
                    count_inside(path, &mut inside);
                    count.folders += 1;
                    count.bytes += inside.bytes;
                } else {
                    count.files += 1;
                    count.bytes += meta.len();
                }
            }
            Some(format!("{}.", totals(&count)))
        }
    }
}

/// Adds up everything under `folder`. Links are counted but not followed, so a loop cannot trap it.
fn count_inside(folder: &Path, count: &mut Count) {
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        // A folder we may not open is left out.
        let Ok(entries) = fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            if count.full() {
                return;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                count.folders += 1;
                waiting.push(entry.path());
            } else {
                count.files += 1;
                count.bytes += meta.len();
            }
        }
    }
}

/// "12 files and 2 folders, 8 MB in all".
fn totals(count: &Count) -> String {
    let plural = |n: u64, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let what = match (count.files, count.folders) {
        (files, 0) => plural(files, "file"),
        (0, folders) => plural(folders, "folder"),
        (files, folders) => format!(
            "{} and {}",
            plural(files, "file"),
            plural(folders, "folder")
        ),
    };
    let more = if count.full() { "more than " } else { "" };
    format!("{more}{what}, {} in all", size_text(count.bytes))
}

/// "A PNG image", "An MP4 video", "A file".
fn kind_of(path: &Path) -> String {
    let Some(ending) = path.extension().and_then(|e| e.to_str()) else {
        return "A file".into();
    };
    let ending = ending.to_ascii_uppercase();
    // Very long or odd endings are not worth reading out.
    if ending.len() > 5 || !ending.chars().all(|c| c.is_ascii_alphanumeric()) {
        return "A file".into();
    }
    let kind = match ending.as_str() {
        "LNK" => return "A shortcut".into(),
        "PNG" | "JPG" | "JPEG" | "GIF" | "WEBP" | "BMP" | "SVG" => "image",
        "MP4" | "MKV" | "MOV" | "AVI" | "WEBM" => "video",
        "MP3" | "WAV" | "FLAC" | "OGG" | "M4A" => "audio file",
        "ZIP" | "RAR" | "7Z" => "archive",
        "EXE" | "MSI" => "program",
        "PDF" | "DOC" | "DOCX" | "ODT" | "PPT" | "PPTX" => "document",
        _ => "file",
    };
    // The ending is read letter by letter, so "an" goes before letters that start with a vowel sound.
    let article =
        if ending.starts_with(['A', 'E', 'F', 'H', 'I', 'L', 'M', 'N', 'O', 'R', 'S', 'X']) {
            "An"
        } else {
            "A"
        };
    format!("{article} {ending} {kind}")
}

/// Sizes the way Windows shows them: "830 bytes", "2.4 MB".
pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} byte{}", if bytes == 1 { "" } else { "s" });
    }
    let mut size = bytes as f64 / 1024.0;
    let mut unit = "KB";
    for next in ["MB", "GB", "TB"] {
        if size < 1024.0 {
            break;
        }
        size /= 1024.0;
        unit = next;
    }
    let number = format!("{size:.1}");
    format!("{} {unit}", number.strip_suffix(".0").unwrap_or(&number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_sizes() {
        assert_eq!(kind_of(Path::new("cat.png")), "A PNG image");
        assert_eq!(kind_of(Path::new("clip.MP4")), "An MP4 video");
        assert_eq!(kind_of(Path::new("notes")), "A file");
        assert_eq!(size_text(1), "1 byte");
        assert_eq!(size_text(2_516_582), "2.4 MB");
        assert_eq!(size_text(8 * 1024 * 1024), "8 MB");
    }

    #[test]
    fn files_and_folders() {
        let root = std::env::temp_dir().join(format!("deskmuse-drop-{}", std::process::id()));
        let (folder, empty) = (root.join("album"), root.join("empty"));
        fs::create_dir_all(folder.join("more")).unwrap();
        fs::create_dir_all(&empty).unwrap();
        fs::write(folder.join("a.png"), [0; 1024]).unwrap();
        fs::write(folder.join("more/b.png"), [0; 1024]).unwrap();
        fs::write(root.join("c.pdf"), [0; 10]).unwrap();

        let says = |paths: &[PathBuf]| describe(paths).unwrap();
        assert_eq!(says(&[root.join("c.pdf")]), "A PDF document, 10 bytes.");
        assert_eq!(
            says(std::slice::from_ref(&folder)),
            "A folder with 2 files and 1 folder, 2 KB in all."
        );
        assert_eq!(says(&[empty]), "An empty folder.");
        assert_eq!(
            says(&[folder, root.join("c.pdf")]),
            "1 file and 1 folder, 2 KB in all."
        );
        assert_eq!(describe(&[]), None);

        fs::remove_dir_all(root).unwrap();
    }
}
