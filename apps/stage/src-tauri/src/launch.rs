//! How the program is started: once at a time, with two errands for the installer (ADR-0044). Also the About section.

use crate::{StageControl, floating, startup};
use platform_win::apps::{self, App};
use serde::Serialize;
use std::path::PathBuf;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};

/// Asks the running copy to save and close. The installer uses it before replacing or removing the program.
const QUIT: &str = "--quit";
/// Forgets the AI key. The uninstaller uses it when the user's data is to be deleted too.
const FORGET_KEY: &str = "--forget-key";
const RELEASES: &str = "https://github.com/sphereto/DeskMuse/releases";
/// Put next to the program by the installer.
const LICENCES: &str = "THIRD-PARTY-NOTICES.txt";

fn started_with(word: &str) -> bool {
    std::env::args().skip(1).any(|arg| arg == word)
}

/// Something to do instead of starting. Returns whether there was.
pub fn errand() -> bool {
    if !started_with(FORGET_KEY) {
        return false;
    }
    if let Err(e) = platform_win::credential::delete(provider::settings::KEY_NAME) {
        eprintln!("warning: could not forget the AI key: {e}");
    }
    true
}

/// `--quit` got this far, so no other copy is running to pass it on to.
pub fn nothing_to_quit() -> bool {
    started_with(QUIT)
}

/// Two copies would write over each other's files, so a second one passes its words to the first and ends.
/// `None` for a test run with its own data folder, which may run beside the real program.
pub fn only_one() -> Option<TauriPlugin<Wry>> {
    if std::env::var_os("COMPANION_DATA_DIR").is_some() {
        return None;
    }
    Some(tauri_plugin_single_instance::init(|app, args, _| {
        opened_again(app, &args);
    }))
}

fn opened_again(app: &AppHandle, args: &[String]) {
    let has = |word: &str| args.iter().skip(1).any(|arg| arg == word);
    if has(QUIT) {
        app.exit(0);
    } else if !has(startup::AT_STARTUP) {
        // From the Start menu, most likely. Bring her back if she was hidden; otherwise open the panel, so that
        // something visibly happens. Not on this thread, which has to be free to make windows.
        let app = app.clone();
        std::thread::spawn(move || {
            if app.state::<StageControl>().is_open() {
                floating::show_panel(&app, "plans", true);
            } else {
                crate::toggle_from_menu(&app);
            }
        });
    }
}

#[derive(Serialize)]
pub struct About {
    version: String,
    /// False when the program was not installed (a test build).
    licences: bool,
}

fn licences() -> Option<PathBuf> {
    let file = std::env::current_exe().ok()?.with_file_name(LICENCES);
    file.is_file().then_some(file)
}

#[tauri::command]
pub fn about_get(app: AppHandle) -> About {
    About {
        version: app.package_info().version.to_string(),
        licences: licences().is_some(),
    }
}

/// Opens the page with new versions, or the licences of the parts she is made of.
#[tauri::command]
pub fn about_open(page: &str) -> Result<(), String> {
    match page {
        "releases" => apps::open_url(RELEASES),
        "licences" => {
            let file = licences().ok_or("the licences come with the installed version")?;
            apps::open(&App {
                name: "the licences".into(),
                target: file,
            })
        }
        _ => Err("there is no such page".into()),
    }
}
