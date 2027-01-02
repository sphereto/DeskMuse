//! Carries out quick commands. Only ever given what you typed or said, never anything an AI wrote.

use egress::{Gateway, Policy, net::UreqTransport};
use planner::TimeZone;
use planner::dropped::size_text;
use planner::quick::{Folder, Media, Mind, Pc, Picture, Quick, Volume, find_app};
use planner::weather::{encode, forecast_url, pick_place, place_url, report};
use platform_win::desktop::{self, Shortcut};
use platform_win::volume::{self, Key};
use platform_win::{apps, music::Music, power};
use shrink::{ImageFormat, Job};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;
use tauri::{AppHandle, Manager};

/// What the last quick question was about, for "and tomorrow?".
#[derive(Default)]
pub struct Context(Mutex<Mind>);

/// `done`, or why it could not be done.
fn outcome(result: Result<(), String>, done: impl Into<String>) -> String {
    match result {
        Ok(()) => done.into(),
        Err(why) => format!("{why}."),
    }
}

fn control_music(what: Media) -> String {
    // The key only switches between the two, so "pause" must not start anything.
    let playing = Music::new().playing();
    let (key, done) = match what {
        Media::Pause if !playing => return "Nothing is playing.".into(),
        Media::Play if playing => return "It\u{2019}s already playing.".into(),
        Media::Pause => (Key::PlayPause, "Paused."),
        Media::Play => (Key::PlayPause, "Here you go."),
        Media::Next => (Key::Next, "Next one!"),
        Media::Previous => (Key::Previous, "Going back one."),
    };
    outcome(volume::press(key), done)
}

fn control_pc(handle: &AppHandle, what: Pc) -> String {
    match what {
        Pc::Lock => outcome(desktop::lock(), "Locked. See you soon!"),
        Pc::Screenshot => outcome(
            desktop::press(Shortcut::Screenshot),
            "Got it. It\u{2019}s in Pictures, under Screenshots.",
        ),
        Pc::ShowDesktop => outcome(
            desktop::press(Shortcut::ShowDesktop),
            "There\u{2019}s your desktop.",
        ),
        Pc::Battery => match power::battery() {
            Some((level, true)) => format!("{level}%, and it\u{2019}s plugged in."),
            Some((level, false)) if level <= 20 => format!("Only {level}%. Time to plug it in!"),
            Some((level, false)) => format!("{level}%."),
            None => "This PC doesn\u{2019}t seem to have a battery.".into(),
        },
        Pc::Folder(folder) => {
            let path = handle.path();
            let (name, found) = match folder {
                Folder::Downloads => ("Downloads", path.download_dir()),
                Folder::Documents => ("Documents", path.document_dir()),
                Folder::Desktop => ("Desktop", path.desktop_dir()),
                Folder::Pictures => ("Pictures", path.picture_dir()),
                Folder::Music => ("Music", path.audio_dir()),
                Folder::Videos => ("Videos", path.video_dir()),
            };
            match found {
                Ok(dir) => outcome(apps::open_folder(&dir), format!("Opening {name}.")),
                Err(_) => format!("I can\u{2019}t find your {name} folder."),
            }
        }
        Pc::Settings(title, page) => outcome(
            apps::open_settings(page),
            format!("Opening the {title} settings."),
        ),
    }
}

/// Her answer, or `None` if this is not a quick command.
pub fn answer(handle: &AppHandle, text: &str, now_ms: u64) -> Option<String> {
    let asked = handle
        .state::<Context>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .hear(text, now_ms, &TimeZone::system());
    match asked? {
        Quick::Say(line) => Some(line),
        Quick::Open { name, sure } => {
            let installed = apps::installed();
            let found = find_app(&name, installed.iter().map(|app| app.name.as_str()))
                .and_then(|found| installed.iter().find(|app| app.name == found));
            match found {
                Some(app) => Some(match apps::open(app) {
                    Ok(()) => {
                        note(handle, format!("Opened {}", app.name));
                        format!("Opening {}.", app.name)
                    }
                    Err(e) => format!("{e}."),
                }),
                None => sure.then(|| format!("I couldn't find an app called {name}.")),
            }
        }
        Quick::Picture(what) => Some(change_pictures(handle, what)),
        Quick::Stop => {
            handle.state::<crate::voice::Voice>().stop();
            Some("Okay.".into())
        }
        Quick::Voice(on) => {
            crate::set_mute(handle, !on);
            Some(
                if on {
                    "I\u{2019}m back!"
                } else {
                    "Okay, I\u{2019}ll be quiet."
                }
                .into(),
            )
        }
        Quick::Site(site) => Some(match apps::open_url(&format!("https://{site}")) {
            Ok(()) => {
                note(handle, format!("Opened {site}"));
                format!("Opening {site}.")
            }
            Err(e) => format!("{e}."),
        }),
        Quick::Volume(change) => {
            let (key, done) = match change {
                Volume::Up => (Key::Up, "Turned it up."),
                Volume::Down => (Key::Down, "Turned it down."),
                Volume::Mute => (Key::Mute, "Switched your PC\u{2019}s mute."),
            };
            Some(match volume::press(key) {
                Ok(()) => done.into(),
                Err(e) => format!("{e}."),
            })
        }
        Quick::VolumeTo(percent) => Some(outcome(
            volume::set(percent),
            format!("Volume at {percent}%."),
        )),
        Quick::Media(what) => Some(control_music(what)),
        Quick::Pc(what) => Some(control_pc(handle, what)),
        Quick::Search(query) => {
            let url = format!("https://www.google.com/search?q={}", encode(&query));
            Some(match apps::open_url(&url) {
                Ok(()) => {
                    note(handle, format!("Searched the web for {query}"));
                    format!("Searching the web for {query}.")
                }
                Err(e) => format!("{e}."),
            })
        }
        Quick::Weather { tomorrow, place } => {
            let city = place.unwrap_or_else(|| crate::saved_settings(handle).weather_city);
            if city.trim().is_empty() {
                return Some(
                    "Tell me your city first: it's in Settings, in the chat window.".into(),
                );
            }
            // The network can be slow, so the answer comes later.
            say_later(handle, move || weather(&city, tomorrow));
            Some("Let me check.".into())
        }
    }
}

/// Puts something she did in the log.
fn note(app: &AppHandle, what: String) {
    app.state::<crate::engine::EngineHandle>()
        .news(crate::helper::News::Note(what));
}

/// What was last dropped on her, until something else is dropped.
#[derive(Default)]
pub struct LastPicture(Mutex<Dropped>);

#[derive(Default)]
struct Dropped {
    /// Counts drops, so an answer about an earlier one can be told apart.
    id: u64,
    paths: Vec<PathBuf>,
    since: Option<Instant>,
    copy: Option<PathBuf>,
}

impl LastPicture {
    fn lock(&self) -> std::sync::MutexGuard<'_, Dropped> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes note of a new drop and returns its number.
    pub fn set(&self, dropped: &[PathBuf]) -> u64 {
        let mut last = self.lock();
        last.paths = dropped.to_vec();
        last.copy = None;
        last.since = Some(Instant::now());
        last.id += 1;
        last.id
    }

    /// The file or folder last dropped, and when, if it was only one.
    pub fn handed(&self) -> Option<(PathBuf, Instant)> {
        let last = self.lock();
        match last.paths.as_slice() {
            [only] => Some((only.clone(), last.since?)),
            _ => None,
        }
    }

    /// What was dropped, as it was dropped.
    fn paths(&self) -> Vec<PathBuf> {
        self.lock().paths.clone()
    }

    /// The one picture of drop `id`, unless something else has been dropped since.
    pub fn of(&self, id: u64) -> Option<PathBuf> {
        let last = self.lock();
        match last.paths.as_slice() {
            [only] if last.id == id && shrink::format_of(only).is_some() => Some(only.clone()),
            _ => None,
        }
    }

    pub fn saved(&self, id: u64, copy: PathBuf) {
        let mut last = self.lock();
        if last.id == id {
            last.copy = Some(copy);
        }
    }

    pub fn copy_of(&self, id: u64) -> Option<PathBuf> {
        let last = self.lock();
        last.copy.clone().filter(|_| last.id == id)
    }
}

/// More than this at once would keep her busy too long.
const MOST: usize = 50;

fn change_pictures(app: &AppHandle, what: Picture) -> String {
    let dropped = app.state::<LastPicture>().paths();
    if dropped.is_empty() {
        return "Drop a JPEG or PNG picture on me first.".into();
    }
    let job = match what {
        Picture::Shrink => Job::Shrink,
        Picture::Half => Job::Half,
        Picture::ToJpeg => Job::To(ImageFormat::Jpeg),
        Picture::ToPng => Job::To(ImageFormat::Png),
    };
    // Big photos take a few seconds, so the result comes later from another thread.
    let handle = app.clone();
    say_later(app, move || {
        let line = work_through(&shrink::pictures(&dropped), job);
        if line.starts_with("Saved") {
            note(&handle, line.trim_end_matches('.').to_string());
        }
        line
    });
    "Working on it.".into()
}

fn work_through(pictures: &[PathBuf], job: Job) -> String {
    if pictures.is_empty() {
        return "I found no JPEG or PNG pictures there.".into();
    }
    if pictures.len() > MOST {
        return format!("That is more than {MOST} pictures. Give me fewer at a time.");
    }
    let shrink::Tally {
        saved,
        before,
        after,
        left,
        why,
    } = shrink::run_all(pictures, job);
    let sizes = format!("{} down to {}", size_text(before), size_text(after));
    match saved.as_slice() {
        [] => why.unwrap_or_else(|| "Nothing there would get any smaller.".into()),
        [only] if left == 0 => {
            let name = only.file_name().unwrap_or_default().to_string_lossy();
            match job {
                Job::Shrink => format!("Saved {name} next to it, {sizes}."),
                _ => format!("Saved {name} next to it."),
            }
        }
        many => {
            let mut line = format!("Saved {} new copies next to the originals", many.len());
            if job == Job::Shrink {
                line.push_str(&format!(", {sizes}"));
            }
            line.push('.');
            if left > 0 {
                line.push_str(&format!(" I left {left} alone."));
            }
            line
        }
    }
}

/// Says the line `work` comes back with, aloud if the question was asked aloud.
fn say_later(app: &AppHandle, work: impl FnOnce() -> String + Send + 'static) {
    let app = app.clone();
    let asked_aloud = app.state::<crate::voice::Voice>().answer_expected();
    std::thread::spawn(move || {
        let line = work();
        // The first reply used up the mark, so the real answer needs it again.
        if asked_aloud {
            app.state::<crate::voice::Voice>().expect_answer();
        }
        if let Err(e) = app.state::<crate::engine::EngineHandle>().say(line) {
            eprintln!("warning: {e}");
        }
    });
}

/// Asks Open-Meteo through the egress gateway. Only the city name and its coordinates are sent.
fn weather(city: &str, tomorrow: bool) -> String {
    // Development builds can point both addresses at a stand-in server on this computer.
    let stand_in = std::env::var("COMPANION_WEATHER_BASE")
        .ok()
        .filter(|_| cfg!(debug_assertions));
    let base = |real: &str| {
        stand_in
            .clone()
            .unwrap_or_else(|| format!("https://{real}"))
    };
    let get = |url: String| {
        let policy = Policy::for_url(&url).map_err(|e| e.to_string())?;
        let response = Gateway::new(policy, UreqTransport::new())
            .get(&url, 0)
            .map_err(|e| e.to_string())?;
        if response.status == 200 {
            Ok(response.body)
        } else {
            Err(format!("the service answered {}", response.status))
        }
    };
    let asked = || -> Result<String, String> {
        let found = get(place_url(&base("geocoding-api.open-meteo.com"), city))?;
        let Some(place) = pick_place(&found, city) else {
            return Ok(format!("I couldn't find a place called {city}."));
        };
        let body = get(forecast_url(&base("api.open-meteo.com"), &place))?;
        report(&body, &place, tomorrow).ok_or_else(|| "the answer made no sense".to_string())
    };
    asked().unwrap_or_else(|e| {
        eprintln!("warning: no weather: {e}");
        "I couldn't get the weather just now.".into()
    })
}
