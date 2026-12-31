use std::path::Path;
use std::{env, fs};

fn main() {
    bundle_clips();
    tauri_build::build();
}

/// Puts every `.vrma` file in her animations folder into the program (used by src/clips.rs).
fn bundle_clips() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").expect("set by cargo"))
        .join("../../../characters/koharu/animations");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("her animations folder")
        .map(|entry| entry.expect("a readable folder").path())
        .filter(|path| path.extension().is_some_and(|e| e == "vrma"))
        .collect();
    files.sort();
    let entries: String = files
        .iter()
        .map(|path| {
            let name = path.file_stem().expect("a name").to_string_lossy();
            let full = path.canonicalize().expect("a real file");
            format!("    ({name:?}, include_bytes!({full:?})),\n")
        })
        .collect();
    let out = Path::new(&env::var("OUT_DIR").expect("set by cargo")).join("clips.rs");
    fs::write(
        out,
        format!("static HERS: &[(&str, &[u8])] = &[\n{entries}];\n"),
    )
    .expect("a writable build folder");
}
