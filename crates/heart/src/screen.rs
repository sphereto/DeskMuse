//! What the user is doing at the PC, going only by which program is in front (ADR-0042).

use crate::MINUTE_MS;
use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Doing {
    Game,
    Video,
    Work,
    #[default]
    Other,
}

impl Doing {
    /// From the full path of a program file.
    pub fn of(path: &str) -> Self {
        let path = path.to_lowercase().replace('/', "\\");
        let file = path.rsplit('\\').next().unwrap_or_default();
        let name = file.strip_suffix(".exe").unwrap_or(file);
        // The shops keep their games in folders of their own, so new games need no list.
        const GAME_FOLDERS: [&str; 8] = [
            "\\steamapps\\common\\",
            "\\epic games\\",
            "\\xboxgames\\",
            "\\gog galaxy\\games\\",
            "\\gog games\\",
            "\\riot games\\",
            "\\ea games\\",
            "\\ubisoft game launcher\\games\\",
        ];
        const GAMES: [&str; 9] = [
            "minecraft.windows",
            "minecraftlauncher",
            "robloxplayerbeta",
            "genshinimpact",
            "starrail",
            "zenlesszonezero",
            "wutheringwaves",
            "osu!",
            "overwatch",
        ];
        // Things in those folders that are not games: the shops themselves, and tools sold on Steam.
        const NOT_GAMES: [&str; 8] = [
            "launcher",
            "helper",
            "crash",
            "wallpaper",
            "obs64",
            "blender",
            "aseprite",
            "riotclient",
        ];
        const VIDEOS: [&str; 9] = [
            "vlc",
            "mpv",
            "mpvnet",
            "mpc-hc",
            "mpc-hc64",
            "mpc-be64",
            "potplayer",
            "potplayermini64",
            "microsoft.media.player",
        ];
        const WORK: [&str; 32] = [
            "winword",
            "excel",
            "powerpnt",
            "onenote",
            "outlook",
            "soffice.bin",
            "acrobat",
            "notion",
            "obsidian",
            "code",
            "code - insiders",
            "cursor",
            "devenv",
            "idea64",
            "pycharm64",
            "webstorm64",
            "rider64",
            "clion64",
            "studio64",
            "sublime_text",
            "notepad++",
            "unity",
            "unrealeditor",
            "godot",
            "blender",
            "aseprite",
            "photoshop",
            "illustrator",
            "clipstudiopaint",
            "krita",
            "figma",
            "windowsterminal",
        ];
        if GAMES.contains(&name) {
            Self::Game
        } else if VIDEOS.contains(&name) {
            Self::Video
        } else if WORK.contains(&name) {
            Self::Work
        } else if GAME_FOLDERS.iter().any(|f| path.contains(f))
            && !NOT_GAMES.iter().any(|n| name.contains(n))
        {
            Self::Game
        } else {
            Self::Other
        }
    }
}

/// A stretch of doing one thing.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    since: u64,
    last: u64,
    /// She has said something about it.
    said: bool,
    /// She has asked how it was.
    over: bool,
}

/// Follows games and work over time. Kept in memory only.
#[derive(Debug, Default)]
pub(crate) struct Screen {
    game: Option<Stretch>,
    work: Option<Stretch>,
}

/// Looking something up in the middle of a game is still the same game.
const GAME_GAP_MS: u64 = 5 * MINUTE_MS;
/// A pause this long was a break.
const WORK_GAP_MS: u64 = 10 * MINUTE_MS;
/// Shorter games are not worth asking about.
const LONG_GAME_MS: u64 = 30 * MINUTE_MS;
const LONG_WORK_MS: u64 = 100 * MINUTE_MS;
/// A game noticed later than this has long started.
const FRESH_MS: u64 = 3 * MINUTE_MS;

impl Screen {
    /// Notes what is in front. Call whenever somebody is at the PC, also over a full-screen app.
    pub(crate) fn see(&mut self, doing: Doing, now: u64) {
        if self
            .game
            .is_some_and(|g| now.saturating_sub(g.last) >= GAME_GAP_MS)
        {
            self.game = None;
        }
        for (slot, kind) in [(&mut self.game, Doing::Game), (&mut self.work, Doing::Work)] {
            if slot.is_some_and(|s| now.saturating_sub(s.last) >= WORK_GAP_MS) {
                *slot = None;
            }
            if doing != kind {
                continue;
            }
            match slot {
                Some(s) => s.last = now,
                None => {
                    *slot = Some(Stretch {
                        since: now,
                        last: now,
                        said: false,
                        over: false,
                    });
                }
            }
        }
    }

    pub(crate) fn in_game(&self) -> bool {
        self.game.is_some()
    }

    /// The occasion for a line, if there is one. It counts as used.
    pub(crate) fn occasion(&mut self, doing: Doing, now: u64) -> Option<&'static str> {
        if let Some(game) = &mut self.game {
            if doing == Doing::Game {
                if !game.said && now.saturating_sub(game.since) < FRESH_MS {
                    game.said = true;
                    return Some("game.start");
                }
            } else if now.saturating_sub(game.last) >= MINUTE_MS {
                let long = game.last.saturating_sub(game.since) >= LONG_GAME_MS;
                if long && !game.over {
                    game.over = true;
                    return Some("game.end");
                }
            }
        }
        if let Some(work) = self.work
            && doing == Doing::Work
            && work.last.saturating_sub(work.since) >= LONG_WORK_MS
        {
            // The next stretch starts now, whether or not the advice is taken.
            self.work = None;
            return Some("work.break");
        }
        None
    }
}
