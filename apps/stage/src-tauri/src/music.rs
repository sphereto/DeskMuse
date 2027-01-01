//! Tells the renderer when music is playing and where its beat is, so she can dance (`docs/slices/m7a-dance.md`).
//! Nothing is asked while the setting is off or she is out of sight.

use crate::{AppHandle, Fullscreen, StageControl};
use platform_win::music::Music;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};
use voice::beat::BeatFinder;

/// The "Dance to music" setting.
pub struct Dance(pub AtomicBool);

/// Below this it is silence: a paused video can still call itself playing.
const AUDIBLE: f32 = 0.01;
const SILENCE: Duration = Duration::from_secs(3);
const READ_EVERY: Duration = Duration::from_millis(10);

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct MusicEvent {
    playing: bool,
    /// `None` while no steady beat is heard.
    bpm: Option<f32>,
    since_beat_ms: f32,
}

pub fn spawn(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        let mut music = Music::new();
        loop {
            if wanted(&app) && music.playing() {
                follow(&app, &mut music);
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

fn wanted(app: &AppHandle) -> bool {
    app.state::<Dance>().0.load(Ordering::SeqCst)
        && app.state::<StageControl>().is_open()
        && !app.state::<Fullscreen>().0.load(Ordering::SeqCst)
}

/// Listens to the loudness until the music stops, reporting once a second.
fn follow(app: &AppHandle, music: &mut Music) {
    let started = Instant::now();
    let mut finder = BeatFinder::default();
    let mut last_sound = None;
    let mut last_report = Instant::now();
    let mut dancing = false;
    loop {
        let level = music.level();
        finder.push(
            u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            level,
        );
        if level > AUDIBLE {
            last_sound = Some(Instant::now());
        }
        if last_report.elapsed() >= Duration::from_secs(1) {
            last_report = Instant::now();
            if !wanted(app) || !music.playing() {
                break;
            }
            let heard = last_sound.is_some_and(|at| at.elapsed() < SILENCE);
            if heard || dancing {
                let beat = finder.beat().filter(|_| heard);
                if heard != dancing && crate::logging() {
                    eprintln!("[music] {}", if heard { "playing" } else { "quiet" });
                }
                dancing = heard;
                report(app, heard, beat);
            }
        }
        thread::sleep(READ_EVERY);
    }
    if dancing {
        report(app, false, None);
        if crate::logging() {
            eprintln!("[music] stopped");
        }
    }
}

fn report(app: &AppHandle, playing: bool, beat: Option<voice::beat::Beat>) {
    let _ = app.emit_to(
        crate::STAGE,
        "music",
        MusicEvent {
            playing,
            bpm: beat.map(|b| b.bpm),
            since_beat_ms: beat.map_or(0.0, |b| b.since_ms),
        },
    );
}
