//! Quick commands that need no AI: the time, the date, sums and opening an app.
//!
//! Like the reminder phrases, this only claims a sentence it is sure about. Anything else goes on to the chat.

use jiff::tz::TimeZone;

use crate::facts::{self, About};
use crate::sums::work_out;
use crate::when::{clock_text, local};

/// What a sentence asks for.
#[derive(Debug, PartialEq)]
pub enum Quick {
    /// Something to say back, ready made.
    Say(String),
    /// Open an app by name. `sure` is false for "start …", which is often not about an app.
    Open {
        name: String,
        sure: bool,
    },
    /// Stop talking.
    Stop,
    /// Change the pictures last dropped on her.
    Picture(Picture),
    /// Change the computer's volume.
    Volume(Volume),
    /// Set the volume, in percent.
    VolumeTo(u8),
    Media(Media),
    Pc(Pc),
    /// Her own voice: off, or on again.
    Voice(bool),
    /// Open a web address in the browser, given as "example.com".
    Site(String),
    /// Search the web in the browser.
    Search(String),
    /// The weather, in the saved city unless one was named.
    Weather {
        tomorrow: bool,
        place: Option<String>,
    },
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Picture {
    Shrink,
    Half,
    ToJpeg,
    ToPng,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Media {
    Play,
    Pause,
    Next,
    Previous,
}

/// Things she can do to the computer. A closed list (ADR-0047), none of which loses work.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Pc {
    Lock,
    Screenshot,
    ShowDesktop,
    Battery,
    Folder(Folder),
    /// A page of the Windows settings: what it is called, and its address after "ms-settings:".
    Settings(&'static str, &'static str),
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Folder {
    Downloads,
    Documents,
    Desktop,
    Pictures,
    Music,
    Videos,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Volume {
    Up,
    Down,
    /// Mutes, or unmutes if already muted.
    Mute,
}

const HELP: &str = "I can set reminders, timers and alarms, keep your list and your notes, open apps, folders and settings, \
control your music and volume, tell you the time anywhere, count days, do sums and conversions, check the weather, search \
the web, read a file you drop on me, tidy your downloads and play hide and seek.";

/// A web address that is only a name, such as "docs.example.com". Never a path or a file, and only the common endings, so
/// that "notes.txt" is not taken for one.
fn site(name: &str) -> Option<String> {
    const ENDINGS: [&str; 16] = [
        "com", "org", "net", "io", "dev", "edu", "gov", "tv", "app", "ai", "me", "co", "uk", "de",
        "ph", "jp",
    ];
    let name = name.strip_prefix("https://").unwrap_or(name);
    let name = name.trim_end_matches('/');
    let parts: Vec<&str> = name.split('.').collect();
    let fine = |part: &&str| {
        !part.is_empty()
            && !part.starts_with('-')
            && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    (parts.len() >= 2
        && parts.iter().all(fine)
        && parts.last().is_some_and(|last| ENDINGS.contains(last)))
    .then(|| name.to_string())
}

/// "Pause the music", "lock my pc", "open bluetooth settings", "set the volume to 30".
fn pc(s: &str) -> Option<Quick> {
    const SETTINGS: [(&[&str], &str, &str); 16] = [
        (
            &["wifi", "wi-fi", "internet", "network"],
            "network",
            "network",
        ),
        (&["bluetooth"], "Bluetooth", "bluetooth"),
        (
            &["display", "screen", "brightness", "resolution"],
            "display",
            "display",
        ),
        (&["sound", "audio", "speaker"], "sound", "sound"),
        (
            &["notification", "notifications"],
            "notification",
            "notifications",
        ),
        (&["power", "battery", "sleep"], "power", "powersleep"),
        (&["storage", "disk"], "storage", "storagesense"),
        (
            &["update", "updates", "windows update"],
            "Windows Update",
            "windowsupdate",
        ),
        (&["mouse"], "mouse", "mousetouchpad"),
        (&["keyboard", "typing"], "typing", "typing"),
        (&["printer", "printers"], "printer", "printers"),
        (
            &["wallpaper", "background"],
            "background",
            "personalization-background",
        ),
        (
            &["color", "colors", "dark mode", "theme"],
            "color",
            "colors",
        ),
        (
            &["date and time", "time zone", "clock"],
            "date and time",
            "dateandtime",
        ),
        (
            &["language", "keyboard layout"],
            "language",
            "regionlanguage",
        ),
        (&["windows", "pc", "computer"], "Windows", ""),
    ];
    let media = |m| Some(Quick::Media(m));
    let plain = |w: &str| {
        s.split(' ')
            .filter(|word| !matches!(*word, "the" | "my" | "this" | "a"))
            .eq(w.split(' '))
    };
    let any = |all: &[&str]| all.iter().any(|w| plain(w));
    if any(&[
        "pause",
        "pause music",
        "pause song",
        "pause video",
        "pause it",
        "stop music",
        "stop song",
    ]) {
        return media(Media::Pause);
    }
    if any(&[
        "resume",
        "resume music",
        "resume song",
        "play music",
        "play some music",
        "unpause",
        "unpause music",
        "continue music",
        "resume video",
    ]) {
        return media(Media::Play);
    }
    if any(&[
        "next song",
        "next track",
        "skip song",
        "skip track",
        "skip",
        "play next song",
        "skip it",
        "next video",
    ]) {
        return media(Media::Next);
    }
    if any(&[
        "previous song",
        "last song",
        "previous track",
        "go back song",
        "play previous song",
        "play last song",
    ]) {
        return media(Media::Previous);
    }
    let act = |p| Some(Quick::Pc(p));
    if any(&[
        "lock pc",
        "lock computer",
        "lock screen",
        "lock laptop",
        "lock windows",
    ]) {
        return act(Pc::Lock);
    }
    if any(&[
        "take screenshot",
        "screenshot",
        "capture screen",
        "take screen shot",
        "screenshot screen",
    ]) {
        return act(Pc::Screenshot);
    }
    if any(&[
        "show desktop",
        "minimize everything",
        "minimise everything",
        "minimize all windows",
        "minimise all windows",
        "hide all windows",
    ]) {
        return act(Pc::ShowDesktop);
    }
    if any(&[
        "battery",
        "battery level",
        "how's battery",
        "what's battery level",
        "what's battery",
        "how much battery do i have",
        "how much battery is left",
        "how much battery do i have left",
        "how much battery left",
        "battery percentage",
        "how much battery",
        "what's battery at",
        "battery life",
        "am i charging",
        "is laptop charging",
        "is it charging",
    ]) {
        return act(Pc::Battery);
    }
    let level = [
        "set volume to ",
        "set the volume to ",
        "turn the volume to ",
        "turn the volume up to ",
        "turn the volume down to ",
        "volume to ",
        "volume at ",
        "volume ",
    ]
    .iter()
    .find_map(|lead| s.strip_prefix(lead));
    if let Some(level) = level {
        let level = crate::sums::digits(level);
        let level = level.trim_end_matches('%').trim_end_matches(" percent");
        let level = match level {
            "max" | "maximum" | "full" => 100,
            "half" => 50,
            n => n.parse().ok().filter(|n| *n <= 100)?,
        };
        return Some(Quick::VolumeTo(level));
    }
    if any(&["max volume", "full volume", "volume all way up"]) {
        return Some(Quick::VolumeTo(100));
    }
    let name = ["open ", "show ", "show me ", "go to "]
        .iter()
        .find_map(|lead| s.strip_prefix(lead))?;
    let name = name
        .strip_prefix("my ")
        .or(name.strip_prefix("the "))
        .unwrap_or(name);
    if name == "settings" {
        return act(Pc::Settings("Windows", ""));
    }
    let folder = match name.strip_suffix(" folder").unwrap_or(name) {
        "downloads" | "download" => Some(Folder::Downloads),
        "documents" => Some(Folder::Documents),
        "pictures" | "photos" if name.ends_with("folder") || s.contains(" my ") => {
            Some(Folder::Pictures)
        }
        "desktop" if name.ends_with("folder") => Some(Folder::Desktop),
        "music" if name.ends_with("folder") => Some(Folder::Music),
        "videos" => Some(Folder::Videos),
        _ => None,
    };
    if let Some(folder) = folder {
        return act(Pc::Folder(folder));
    }
    let page = name
        .strip_suffix(" settings")
        .or((name == "windows update").then_some(name))?;
    SETTINGS
        .iter()
        .find(|(names, ..)| names.contains(&page))
        .and_then(|(_, title, address)| act(Pc::Settings(title, address)))
}

fn weather(s: &str) -> Option<Quick> {
    let rest = [
        "what's the weather",
        "what is the weather",
        "how's the weather",
        "will it rain",
        "is it going to rain",
        "weather",
    ]
    .iter()
    .find_map(|lead| s.strip_prefix(lead))?;
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    let mut rest = format!(" {} ", rest.trim());
    let tomorrow = rest.contains(" tomorrow ");
    for filler in [" tomorrow ", " today ", " like "] {
        rest = rest.replace(filler, " ");
    }
    let rest = rest.trim();
    let place = match rest.strip_prefix("in ") {
        Some(place) => Some(place.to_string()),
        None if rest.is_empty() => None,
        None => return None,
    };
    Some(Quick::Weather { tomorrow, place })
}

/// Lower case, without the politeness around a command and the punctuation speech recognition adds.
pub fn tidy(text: &str) -> String {
    // Speech recognition puts commas after "okay" and before "please"; a comma inside 1,200 has no space.
    plain(&text.replace(", ", " "))
}

/// The same, with the commas of a list left in.
fn plain(text: &str) -> String {
    const LEADS: [&str; 19] = [
        "hey ",
        "hi ",
        "ok ",
        "okay ",
        "koharu ",
        "please ",
        "so ",
        "um ",
        "uh ",
        "can you ",
        "could you ",
        "would you ",
        "will you ",
        "tell me ",
        "do you know ",
        "i want to know ",
        "i'd like to know ",
        "i wonder ",
        "quickly ",
    ];
    const ENDS: [&str; 6] = [
        " please",
        " for me",
        " thanks",
        " thank you",
        " koharu",
        " real quick",
    ];
    let lower = text.to_lowercase().replace('’', "'");
    let joined = lower.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut s = joined.trim_end_matches(['.', '?', '!', ',']);
    while let Some(rest) = LEADS.iter().find_map(|lead| s.strip_prefix(lead)) {
        s = rest.trim_start_matches([',', ' ']);
    }
    while let Some(rest) = ENDS.iter().find_map(|end| s.strip_suffix(end)) {
        s = rest.trim_end_matches([',', ' ']);
    }
    // As many people type it.
    for (typed, meant) in [
        ("whats ", "what's "),
        ("hows ", "how's "),
        ("whens ", "when's "),
    ] {
        if let Some(rest) = s.strip_prefix(typed) {
            return format!("{meant}{rest}");
        }
    }
    s.to_string()
}

/// What comes before asking her to do something herself.
fn without_lead(s: &str) -> &str {
    let mut s = s;
    for lead in [
        "let's ",
        "lets ",
        "let us ",
        "do you want to ",
        "wanna ",
        "i want to ",
        "you can ",
        "go and ",
        "go ",
    ] {
        s = s.strip_prefix(lead).unwrap_or(s);
    }
    s
}

/// Sitting down on a window, and getting off it again.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Sit {
    Down,
    Up,
}

pub fn sit(text: &str) -> Option<Sit> {
    let s = tidy(text);
    let s = without_lead(&s);
    if let Some(place) = s
        .strip_prefix("sit ")
        .map(|s| s.strip_prefix("down ").unwrap_or(s))
        .and_then(|s| {
            s.strip_prefix("on top of ")
                .or_else(|| s.strip_prefix("on "))
        })
    {
        let fits = ["the ", "a ", "my ", "this ", "that "]
            .iter()
            .any(|word| matches!(place.strip_prefix(word), Some("window" | "title bar")));
        return fits.then_some(Sit::Down);
    }
    match s {
        "sit" | "sit down" | "sit up there" | "take a seat" | "have a seat" => Some(Sit::Down),
        "get down" | "come down" | "climb down" | "hop down" | "get off" | "get off the window"
        | "get off my window" | "get up" | "stand up" => Some(Sit::Up),
        _ => None,
    }
}

/// Going behind a window, and coming out again.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hide {
    Behind,
    /// Hide and seek.
    Seek,
    Out,
}

pub fn hide(text: &str) -> Option<Hide> {
    let s = tidy(text).replace("hide-and-seek", "hide and seek");
    let s = without_lead(&s);
    match s {
        "hide"
        | "hide behind a window"
        | "hide behind the window"
        | "hide behind my window"
        | "hide behind this window"
        | "behind the window"
        | "peek"
        | "peek out"
        | "peek at me" => Some(Hide::Behind),
        "hide and seek"
        | "play hide and seek"
        | "play hide and seek with me"
        | "play a game of hide and seek"
        | "play kakurenbo"
        | "kakurenbo" => Some(Hide::Seek),
        "come out"
        | "come out of there"
        | "come out come out wherever you are"
        | "come back out"
        | "stop hiding"
        | "i give up" => Some(Hide::Out),
        _ => None,
    }
}

/// What was talked about last, for "and tomorrow?", "in km?" and "times 2".
#[derive(Debug, Clone, PartialEq)]
enum Topic {
    Nothing,
    Sum(f64),
    Fact(About),
    Weather {
        tomorrow: bool,
        place: Option<String>,
    },
}

/// How long a short follow-up still belongs to the question before it.
const FOLLOW_MS: u64 = 3 * 60_000;

/// Her side of quick questions: the same as [`parse`], and what the one before was about.
#[derive(Default)]
pub struct Mind {
    last: Option<(Topic, u64)>,
}

impl Mind {
    pub fn hear(&mut self, text: &str, now_ms: u64, zone: &TimeZone) -> Option<Quick> {
        let last = self
            .last
            .take()
            .filter(|(_, since)| now_ms.saturating_sub(*since) < FOLLOW_MS)
            .map(|(topic, _)| topic);
        let found = last
            .and_then(|last| follow_up(text, &last, now_ms, zone))
            .or_else(|| read(text, now_ms, zone));
        let (quick, topic) = found?;
        if topic != Topic::Nothing {
            self.last = Some((topic, now_ms));
        }
        Some(quick)
    }
}

/// "And tomorrow?", "what about in cebu?", "in km?", "times 2": only makes sense after another question.
fn follow_up(text: &str, last: &Topic, now_ms: u64, zone: &TimeZone) -> Option<(Quick, Topic)> {
    let s = tidy(text);
    let mut s = s.as_str();
    for lead in ["and ", "what about ", "how about "] {
        s = s.strip_prefix(lead).unwrap_or(s);
    }
    let place = s.strip_prefix("in ").unwrap_or(s);
    let say = |line| Quick::Say(line);
    match last {
        Topic::Nothing => None,
        Topic::Sum(value) => {
            let s = ["what's ", "what is "]
                .iter()
                .find_map(|lead| s.strip_prefix(lead))
                .unwrap_or(s);
            let sum = work_out(s, Some(*value))?;
            Some((say(sum.line), Topic::Sum(sum.value)))
        }
        Topic::Fact(About::Clock) => {
            let line = facts::time_in(place, now_ms, zone)?;
            Some((say(line), last.clone()))
        }
        Topic::Fact(About::Until) => {
            let line = facts::how_long_until(s, now_ms, zone)?;
            Some((say(line), last.clone()))
        }
        Topic::Fact(About::Amount(amount)) => {
            let line = facts::convert(*amount, place)?;
            Some((say(line), last.clone()))
        }
        Topic::Fact(About::Nothing) => None,
        Topic::Weather { tomorrow, place } => {
            let (tomorrow, place) = match s {
                "tomorrow" => (true, place.clone()),
                "today" | "now" => (false, place.clone()),
                _ => {
                    let place = s.strip_prefix("in ")?;
                    let (place, tomorrow) = match place.strip_suffix(" tomorrow") {
                        Some(place) => (place, true),
                        None => (place, *tomorrow),
                    };
                    (place.split(' ').count() <= 4).then(|| (tomorrow, Some(place.to_string())))?
                }
            };
            Some(weather_in(tomorrow, place))
        }
    }
}

fn weather_in(tomorrow: bool, place: Option<String>) -> (Quick, Topic) {
    let topic = Topic::Weather {
        tomorrow,
        place: place.clone(),
    };
    (Quick::Weather { tomorrow, place }, topic)
}

/// What a sentence asks for, on its own.
pub fn parse(text: &str, now_ms: u64, zone: &TimeZone) -> Option<Quick> {
    read(text, now_ms, zone).map(|(quick, _)| quick)
}

fn read(text: &str, now_ms: u64, zone: &TimeZone) -> Option<(Quick, Topic)> {
    read_exactly(text, now_ms, zone)
        .or_else(|| read_exactly(&crate::mend::mend(text)?, now_ms, zone))
}

fn read_exactly(text: &str, now_ms: u64, zone: &TimeZone) -> Option<(Quick, Topic)> {
    let s = tidy(text);
    if let Some(quick) = command(&s, now_ms, zone) {
        return Some(match quick {
            Quick::Weather { tomorrow, place } => weather_in(tomorrow, place),
            other => (other, Topic::Nothing),
        });
    }
    if let Some(line) = facts::chance(&plain(text), now_ms) {
        return Some((Quick::Say(line), Topic::Nothing));
    }
    if let Some((line, about)) = facts::answer(&s, now_ms, zone) {
        return Some((Quick::Say(line), Topic::Fact(about)));
    }
    let sum = [
        "what's ",
        "what is ",
        "calculate ",
        "how much is ",
        "work out ",
    ]
    .iter()
    .find_map(|lead| s.strip_prefix(lead))
    .unwrap_or(&s);
    let sum = work_out(sum, None)?;
    Some((Quick::Say(sum.line), Topic::Sum(sum.value)))
}

fn command(s: &str, now_ms: u64, zone: &TimeZone) -> Option<Quick> {
    match s {
        "the time"
        | "what time it is"
        | "what the time is"
        | "what time is it now"
        | "what time is it"
        | "what's the time"
        | "what is the time"
        | "tell me the time" => {
            return Some(Quick::Say(format!("It's {}.", clock_text(now_ms, zone))));
        }
        "the date"
        | "what day it is"
        | "what the date is"
        | "what's the date"
        | "what is the date"
        | "what's today's date"
        | "what is today's date"
        | "what day is it"
        | "what day is it today"
        | "what's today" => {
            let today = local(now_ms, zone)?.strftime("%A, %-d %B %Y");
            return Some(Quick::Say(format!("It's {today}.")));
        }
        "what can you do" | "what can i say" | "what can i ask you" | "help" => {
            return Some(Quick::Say(HELP.into()));
        }
        "stop" | "stop talking" | "be quiet" | "quiet" | "shush" | "hush" => {
            return Some(Quick::Stop);
        }
        "compress it"
        | "compress this"
        | "compress that"
        | "compress the picture"
        | "compress the image"
        | "make it smaller"
        | "make this smaller"
        | "shrink it"
        | "shrink this"
        | "compress them"
        | "compress these"
        | "make them smaller"
        | "shrink them" => {
            return Some(Quick::Picture(Picture::Shrink));
        }
        "make it half size"
        | "make them half size"
        | "half size"
        | "halve it"
        | "halve them"
        | "resize it to half" => return Some(Quick::Picture(Picture::Half)),
        "convert it to jpg"
        | "convert it to jpeg"
        | "convert to jpg"
        | "convert to jpeg"
        | "convert them to jpg"
        | "convert them to jpeg"
        | "make it a jpg"
        | "make it a jpeg" => {
            return Some(Quick::Picture(Picture::ToJpeg));
        }
        "convert it to png" | "convert to png" | "convert them to png" | "make it a png" => {
            return Some(Quick::Picture(Picture::ToPng));
        }
        "mute yourself" | "mute your voice" | "don't talk" => return Some(Quick::Voice(false)),
        "unmute yourself" | "unmute your voice" | "you can talk" | "you can talk again" => {
            return Some(Quick::Voice(true));
        }
        "volume up" | "turn it up" | "turn up the volume" | "turn the volume up" | "louder" => {
            return Some(Quick::Volume(Volume::Up));
        }
        "volume down"
        | "turn it down"
        | "turn down the volume"
        | "turn the volume down"
        | "quieter" => return Some(Quick::Volume(Volume::Down)),
        "mute the volume" | "mute the sound" | "mute my pc" | "unmute" | "unmute the volume"
        | "unmute the sound" | "unmute my pc" => return Some(Quick::Volume(Volume::Mute)),
        _ => {}
    }
    if let Some(found) = pc(s) {
        return Some(found);
    }
    if let Some(found) = weather(s) {
        return Some(found);
    }
    let search = [
        "search the web for ",
        "search google for ",
        "search for ",
        "google ",
        "look up ",
    ];
    if let Some(query) = search.iter().find_map(|lead| s.strip_prefix(lead)) {
        return Some(Quick::Search(query.to_string()));
    }
    if let Some(site) = ["open ", "go to ", "visit "]
        .iter()
        .find_map(|lead| s.strip_prefix(lead))
        .and_then(site)
    {
        return Some(Quick::Site(site));
    }
    for (verb, sure) in [("open ", true), ("launch ", true), ("start ", false)] {
        if let Some(name) = s.strip_prefix(verb) {
            let name = name.strip_suffix(" app").unwrap_or(name);
            return (name.split(' ').count() <= 4).then(|| Quick::Open {
                name: name.to_string(),
                sure,
            });
        }
    }
    None
}

/// Which installed app a spoken name means: the same name, or else the shortest name containing those words
/// ("chrome" finds "Google Chrome"). Uninstallers and help files are never picked.
pub fn find_app<'a>(wanted: &str, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let words = |s: &str| {
        let spaced: String = s
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect();
        format!(
            " {} ",
            spaced.split_whitespace().collect::<Vec<_>>().join(" ")
        )
    };
    let wanted = words(wanted);
    if wanted.trim().is_empty() {
        return None;
    }
    names
        .into_iter()
        .filter(|name| {
            let name = words(name);
            name.contains(&wanted)
                && !["uninstall", "remove", "readme", "help"]
                    .iter()
                    .any(|bad| name.contains(bad))
        })
        .min_by_key(|name| (words(name) != wanted, name.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sitting() {
        for down in [
            "Sit down!",
            "sit on my window",
            "Can you sit on top of the window?",
            "go sit on that window",
            "have a seat",
        ] {
            assert_eq!(sit(down), Some(Sit::Down), "{down}");
        }
        assert_eq!(sit("get down"), Some(Sit::Up));
        for other in [
            "sit on it",
            "sit with me",
            "my cat sits on the window",
            "get down to work",
        ] {
            assert_eq!(sit(other), None, "{other}");
        }
    }

    #[test]
    fn hiding() {
        assert_eq!(hide("Hide!"), Some(Hide::Behind));
        assert_eq!(hide("go hide behind the window"), Some(Hide::Behind));
        assert_eq!(hide("Let's play hide-and-seek."), Some(Hide::Seek));
        assert_eq!(hide("come out, come out wherever you are"), Some(Hide::Out));
        for other in [
            "hide my files",
            "did you ever play hide and seek",
            "come out with it",
            "hideous",
        ] {
            assert_eq!(hide(other), None, "{other}");
        }
    }

    fn say(text: &str) -> Option<String> {
        match parse(text, 0, &TimeZone::UTC)? {
            Quick::Say(line) => Some(line),
            _ => None,
        }
    }

    #[test]
    fn time_and_date() {
        assert_eq!(say("What time is it?").as_deref(), Some("It's 12:00 AM."));
        assert_eq!(
            say("what's today's date").as_deref(),
            Some("It's Thursday, 1 January 1970.")
        );
    }

    #[test]
    fn sums() {
        for (asked, answer) in [
            ("What's 2 plus 3 times 4?", "That's 14."),
            ("calculate 10 divided by 4", "That's 2.5."),
            ("how much is 15% of 1,200", "That's 180."),
            ("7 x 6", "That's 42."),
            ("what is 3 - 5", "That's -2."),
            ("1 / 0", "I can't divide by zero."),
            ("what's five plus seven", "That's 12."),
            ("twenty five times two", "That's 50."),
            ("what is ninety-nine minus forty", "That's 59."),
        ] {
            assert_eq!(say(asked).as_deref(), Some(answer), "{asked}");
        }
    }

    /// Wednesday 23 December 2026, 15:00, eight hours ahead of UTC.
    const NOW: u64 = 1_798_009_200_000;

    fn ask(text: &str) -> String {
        let zone = TimeZone::fixed(jiff::tz::offset(8));
        match parse(text, NOW, &zone) {
            Some(Quick::Say(line)) => line,
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn days_and_dates() {
        for (asked, answer) in [
            ("How many days until Christmas?", "2 days. It's on Friday."),
            ("how long until new year's eve", "8 days. It's on Thursday."),
            (
                "how many days till march 3rd",
                "70 days. That's 10 weeks, on a Wednesday.",
            ),
            ("how many days until december 23", "That's today!"),
            ("how long until 5pm", "2 hours, until 5:00 PM."),
            ("how long until midnight", "9 hours, until 12:00 AM."),
            (
                "how many days since december 1",
                "22 days, since Tuesday, 1 December.",
            ),
            (
                "what day is valentine's day",
                "That's Sunday, 14 February 2027, 53 days from now.",
            ),
            (
                "what day of the week was july 20 1969",
                "That's Sunday, 20 July 1969, 20,975 days ago.",
            ),
            (
                "what's the date in 3 weeks",
                "That's Wednesday, 13 January 2027.",
            ),
            (
                "when is halloween",
                "That's Sunday, 31 October 2027, 312 days from now.",
            ),
            (
                "whats the date tomorrow",
                "That's Thursday, 24 December, tomorrow.",
            ),
        ] {
            assert_eq!(ask(asked), answer, "{asked}");
        }
    }

    #[test]
    fn conversions() {
        for (asked, answer) in [
            ("convert 10 miles to km", "10 miles are 16.09 kilometers."),
            ("how many feet are in a mile", "1 mile is 5,280 feet."),
            (
                "what's 72 f in celsius",
                "72 degrees Fahrenheit is 22.22 degrees Celsius.",
            ),
            (
                "-40 c in f",
                "-40 degrees Celsius is -40 degrees Fahrenheit.",
            ),
            ("5 feet 7 inches in cm", "5.58 feet are 170.18 centimeters."),
            ("5'7 in cm", "5.58 feet are 170.18 centimeters."),
            ("5 foot 7 in cm", "5.58 feet are 170.18 centimeters."),
            (
                "170cm in feet",
                "170 centimeters are 5.58 feet, or 5 foot 7.",
            ),
            ("how many ounces in a cup", "1 cup is 8 fluid ounces."),
            ("how many minutes in 3 hours", "3 hours are 180 minutes."),
            ("half a pound in grams", "0.5 pounds are 226.8 grams."),
            (
                "what is twenty five kilos in pounds",
                "25 kilograms are 55.12 pounds.",
            ),
            ("how many mb in 2 gb", "2 gigabytes are 2,048 megabytes."),
            (
                "100 km/h to mph",
                "100 kilometers per hour are 62.14 miles per hour.",
            ),
            ("5 kg in miles", "None"),
            ("how many people in a mile", "None"),
        ] {
            assert_eq!(ask(asked), answer, "{asked}");
        }
    }

    #[test]
    fn the_time_elsewhere() {
        for (asked, answer) in [
            ("What time is it in Tokyo?", "It's 4:00 PM in Tokyo."),
            (
                "what's the time in new york right now",
                "It's 2:00 AM in New York.",
            ),
            (
                "time in los angeles",
                "It's 11:00 PM in Los Angeles, the day before.",
            ),
            ("what time is it in the uk", "It's 7:00 AM in the UK."),
            (
                "what is 5pm london time",
                "5:00 PM in London is 1:00 AM here, the next day.",
            ),
            ("what time is it in narnia", "None"),
        ] {
            assert_eq!(ask(asked), answer, "{asked}");
        }
    }

    #[test]
    fn chance_and_choices() {
        assert!(["Heads!", "Tails!"].contains(&ask("flip a coin").as_str()));
        assert!(ask("roll two dice").contains("That's "));
        assert!(ask("roll a d20").starts_with("You got a "));
        let pick = ask("Pick a number between 5 and 6.");
        assert!(["5!", "6!"].contains(&pick.as_str()), "{pick}");
        let pick = ask("choose pizza, sushi or ramen");
        let fair = ["I pick pizza!", "I pick sushi!", "I pick ramen!"];
        assert!(fair.contains(&pick.as_str()), "{pick}");
        // Not always the same.
        let zone = TimeZone::UTC;
        let some: Vec<_> = (0..40).map(|n| parse("heads or tails", n, &zone)).collect();
        assert!(some.iter().any(|one| *one != some[0]));
        for talk in ["pick me up", "roll over", "choose wisely"] {
            assert_eq!(ask(talk), "None", "{talk}");
        }
    }

    #[test]
    fn the_computer() {
        let zone = TimeZone::UTC;
        for (said, meant) in [
            ("Pause the music.", Quick::Media(Media::Pause)),
            ("skip this song", Quick::Media(Media::Next)),
            ("Can you lock my PC?", Quick::Pc(Pc::Lock)),
            ("take a screenshot", Quick::Pc(Pc::Screenshot)),
            ("how's my battery", Quick::Pc(Pc::Battery)),
            (
                "open my downloads",
                Quick::Pc(Pc::Folder(Folder::Downloads)),
            ),
            (
                "open the documents folder",
                Quick::Pc(Pc::Folder(Folder::Documents)),
            ),
            (
                "open bluetooth settings",
                Quick::Pc(Pc::Settings("Bluetooth", "bluetooth")),
            ),
            ("set the volume to thirty percent", Quick::VolumeTo(30)),
            ("volume 45%", Quick::VolumeTo(45)),
            ("max volume", Quick::VolumeTo(100)),
            ("open settings", Quick::Pc(Pc::Settings("Windows", ""))),
            ("how much battery do i have left", Quick::Pc(Pc::Battery)),
            ("volume up", Quick::Volume(Volume::Up)),
        ] {
            assert_eq!(parse(said, 0, &zone), Some(meant), "{said}");
        }
        for talk in [
            "volume 300",
            "lock the door",
            "skip school",
            "i paused the music",
            "show me your desktop",
        ] {
            assert_eq!(parse(talk, 0, &zone), None, "{talk}");
        }
        // An app of that name is still an app.
        assert!(matches!(
            parse("open photos", 0, &zone),
            Some(Quick::Open { .. })
        ));
    }

    #[test]
    fn typing_mistakes() {
        let zone = TimeZone::UTC;
        let weather = Some(Quick::Weather {
            tomorrow: true,
            place: None,
        });
        assert_eq!(parse("wether tommorow", 0, &zone), weather);
        assert_eq!(parse("whats teh weather tmrw", 0, &zone), weather);
        assert_eq!(
            ask("how many days untill chrismas"),
            "2 days. It's on Friday."
        );
        assert_eq!(
            ask("conver 10 miles to km"),
            "10 miles are 16.09 kilometers."
        );
        assert_eq!(ask("whether we go or not"), "None");
    }

    #[test]
    fn follow_ups() {
        let zone = TimeZone::fixed(jiff::tz::offset(8));
        let mut mind = Mind::default();
        let mut hear = |text: &str| match mind.hear(text, NOW, &zone) {
            Some(Quick::Say(line)) => line,
            other => format!("{other:?}"),
        };
        assert_eq!(hear("what's 12 times 12"), "That's 144.");
        assert_eq!(hear("plus 6"), "That's 150.");
        assert_eq!(hear("half of that"), "That's 75.");
        assert_eq!(hear("what time is it in tokyo"), "It's 4:00 PM in Tokyo.");
        assert_eq!(hear("And in London?"), "It's 7:00 AM in London.");
        assert_eq!(hear("what about paris"), "It's 8:00 AM in Paris.");
        assert_eq!(hear("10 miles in km"), "10 miles are 16.09 kilometers.");
        assert_eq!(hear("and in feet?"), "10 miles are 52,800 feet.");
        assert_eq!(
            hear("how many days until christmas"),
            "2 days. It's on Friday."
        );
        assert_eq!(
            hear("and halloween?"),
            "312 days. That's 44.6 weeks, on a Sunday."
        );
        // Something else in between ends it.
        assert_eq!(hear("i like that"), "None");
        assert_eq!(hear("and friday?"), "None");
        let mut mind = Mind::default();
        let weather = |tomorrow, place: &str| {
            Some(Quick::Weather {
                tomorrow,
                place: Some(place.into()),
            })
        };
        assert_eq!(
            mind.hear("weather in cebu", 0, &zone),
            weather(false, "cebu")
        );
        assert_eq!(mind.hear("and tomorrow?", 0, &zone), weather(true, "cebu"));
        assert_eq!(
            mind.hear("what about in manila", 0, &zone),
            weather(true, "manila")
        );
        assert_eq!(mind.hear("and today?", FOLLOW_MS, &zone), None);
    }

    #[test]
    fn ordinary_talk_is_left_alone() {
        for text in [
            "what's up",
            "what is love",
            "42",
            "I have 2 cats",
            "what's 5 minus",
        ] {
            assert_eq!(parse(text, 0, &TimeZone::UTC), None, "{text}");
        }
    }

    #[test]
    fn commas_from_speech_recognition_change_nothing() {
        for text in ["Okay, open Chrome.", "Hey, what time is it?"] {
            assert!(parse(text, 0, &TimeZone::UTC).is_some(), "{text}");
        }
    }

    #[test]
    fn weather_and_search() {
        let ask = |text| parse(text, 0, &TimeZone::UTC);
        let weather = |tomorrow, place: Option<&str>| {
            Some(Quick::Weather {
                tomorrow,
                place: place.map(String::from),
            })
        };
        assert_eq!(ask("What's the weather like today?"), weather(false, None));
        assert_eq!(ask("will it rain tomorrow"), weather(true, None));
        assert_eq!(ask("weather in Cebu tomorrow"), weather(true, Some("cebu")));
        assert_eq!(ask("weather is nice"), None);
        assert_eq!(
            ask("Search the web for cat videos."),
            Some(Quick::Search("cat videos".into()))
        );
    }

    #[test]
    fn everyday_commands() {
        let ask = |text| parse(text, 0, &TimeZone::UTC);
        assert_eq!(say("What can you do?").as_deref(), Some(HELP));
        assert_eq!(ask("Okay, stop."), Some(Quick::Stop));
        assert_eq!(
            ask("Can you compress it?"),
            Some(Quick::Picture(Picture::Shrink))
        );
        assert_eq!(
            ask("convert them to PNG"),
            Some(Quick::Picture(Picture::ToPng))
        );
        assert_eq!(
            ask("make it half size"),
            Some(Quick::Picture(Picture::Half))
        );
        assert_eq!(ask("turn it up please"), Some(Quick::Volume(Volume::Up)));
        assert_eq!(ask("Volume down."), Some(Quick::Volume(Volume::Down)));
        assert_eq!(ask("unmute"), Some(Quick::Volume(Volume::Mute)));
        assert_eq!(ask("stop by the shop later"), None);
        assert_eq!(ask("Mute yourself."), Some(Quick::Voice(false)));
        assert_eq!(
            ask("go to YouTube.com"),
            Some(Quick::Site("youtube.com".into()))
        );
        for text in [
            "go to bed",
            "go to my.server/admin",
            "visit evil.com/x?y",
            "go to a..com",
        ] {
            assert_eq!(ask(text), None, "{text}");
        }
        assert!(matches!(ask("open notes.txt"), Some(Quick::Open { .. })));
    }

    #[test]
    fn opening() {
        assert_eq!(
            parse("Can you open Chrome, please?", 0, &TimeZone::UTC),
            Some(Quick::Open {
                name: "chrome".into(),
                sure: true
            })
        );
        let apps = [
            "Uninstall Chrome",
            "Google Chrome",
            "Chrome Remote Desktop Host",
        ];
        assert_eq!(find_app("chrome", apps), Some("Google Chrome"));
        assert_eq!(find_app("rom", apps), None);
    }
}
