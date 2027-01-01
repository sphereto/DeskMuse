//! What makes her someone who knows you, rather than a window that answers (ADR-0041): the days you have spent
//! together, what is coming up in your life, and the few things she says of her own accord.
//!
//! Rules it keeps: she never asks for attention, never mentions being left alone, and closeness never goes down.
//!
//! No clock and no randomness of its own: the time is always passed in.

mod coming;
mod lines;
mod screen;

pub use coming::{Outcome, Tone, month_and_day};
pub use jiff::tz::TimeZone;
pub use lines::{Lines, TEMPERAMENTS};
pub use screen::Doing;

use coming::{calls_off, find, is_told, local, names, outcome, words};
use jiff::ToSpan;
use serde::{Deserialize, Serialize};

const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 60 * MINUTE_MS;
const DAY_MS: u64 = 24 * HOUR_MS;

/// No input for this long means nobody is at the PC.
const NOBODY_MS: u64 = 5 * MINUTE_MS;
/// Coming back after this long earns a "welcome back".
const AWAY_MS: u64 = HOUR_MS;
/// Between two things she says of her own accord.
const QUIET_MS: u64 = 20 * MINUTE_MS;
/// She does not change the subject of a conversation this recent.
const TALKING_MS: u64 = 2 * MINUTE_MS;
/// The same for a word about a game or a break, which cannot wait as long.
const SCREEN_QUIET_MS: u64 = 3 * MINUTE_MS;
/// How long after her question an answer still counts as one.
const ANSWER_MS: u64 = 10 * MINUTE_MS;
/// Asking later than this would be odd.
const STALE_MS: u64 = 3 * DAY_MS;
const MOST_COMING: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Coming {
    pub id: u64,
    /// "math exam", to follow "your".
    pub what: String,
    pub tone: Tone,
    pub at_ms: u64,
    pub ask_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    met_ms: u64,
    /// Different days on which the user was here.
    days: u32,
    /// The last of those, as "2026-12-31".
    last_day: String,
    /// The last night she mentioned the hour.
    late_day: String,
    last_present_ms: u64,
    next_id: u64,
    coming: Vec<Coming>,
}

/// What is known when she might say something.
#[derive(Debug, Clone, Default)]
pub struct Now<'a> {
    pub ms: u64,
    /// Since the last key press or mouse movement.
    pub idle_ms: u64,
    /// A full-screen app is in front.
    pub busy: bool,
    /// `Other` while she is not to look.
    pub doing: Doing,
    pub name: Option<&'a str>,
    /// As the user said it ("March 3").
    pub birthday: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Closeness {
    New,
    Friend,
    Close,
    Dear,
}

pub struct Heart {
    saved: Saved,
    zone: TimeZone,
    lines: Lines,
    temperament: String,
    /// Whether she starts conversations.
    talks_first: bool,
    first_meeting: bool,
    /// When she asked what to call the user.
    asked_name_ms: Option<u64>,
    last_said_ms: u64,
    last_chat_ms: u64,
    /// Her question about something, and when she asked it.
    asked: Option<(Coming, u64)>,
    screen: screen::Screen,
}

impl Heart {
    /// `saved` is what `to_json` gave last time. Without it, `known_since` says since when she has known the user from
    /// before this existed, if she has.
    pub fn new(
        saved: Option<&[u8]>,
        known_since: Option<u64>,
        now_ms: u64,
        zone: TimeZone,
        lines: Lines,
    ) -> Self {
        let saved: Option<Saved> = saved.and_then(|bytes| serde_json::from_slice(bytes).ok());
        let first_meeting = saved.is_none() && known_since.is_none();
        Self {
            saved: saved.unwrap_or_else(|| Saved {
                met_ms: known_since.unwrap_or(now_ms),
                last_present_ms: now_ms,
                ..Saved::default()
            }),
            zone,
            lines,
            temperament: TEMPERAMENTS[0].into(),
            talks_first: true,
            first_meeting,
            asked_name_ms: None,
            last_said_ms: 0,
            last_chat_ms: 0,
            asked: None,
            screen: screen::Screen::default(),
        }
    }

    pub fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(&self.saved).unwrap_or_default()
    }

    pub fn set_character(&mut self, temperament: &str, talks_first: bool) {
        self.temperament = temperament.into();
        self.talks_first = talks_first;
    }

    pub fn lines(&self) -> &Lines {
        &self.lines
    }

    pub fn temperament(&self) -> &str {
        &self.temperament
    }

    pub fn coming(&self) -> &[Coming] {
        &self.saved.coming
    }

    pub fn days(&self) -> u32 {
        self.saved.days
    }

    /// By days spent together, so it cannot be hurried and is never lost.
    pub fn closeness(&self) -> Closeness {
        match self.saved.days {
            0..=2 => Closeness::New,
            3..=13 => Closeness::Friend,
            14..=59 => Closeness::Close,
            _ => Closeness::Dear,
        }
    }

    pub fn forget(&mut self, id: u64) -> bool {
        let before = self.saved.coming.len();
        self.saved.coming.retain(|c| c.id != id);
        if self.asked.as_ref().is_some_and(|(c, _)| c.id == id) {
            self.asked = None;
        }
        before != self.saved.coming.len()
    }

    /// Everything the user told her. The days together stay.
    pub fn forget_all(&mut self) {
        self.saved.coming.clear();
        self.asked = None;
    }

    /// "Your math exam, tomorrow", for the memory panel.
    pub fn describe(&self, coming: &Coming, now_ms: u64) -> String {
        let when = self
            .how_soon(coming.at_ms, now_ms)
            .unwrap_or_else(|| "just past".into());
        format!("Your {}, {when}.", coming.what)
    }

    // ---- listening ----

    /// The user said something she need not think about (a request for a timer, say).
    pub fn talked(&mut self, now_ms: u64) {
        self.last_chat_ms = now_ms;
    }

    /// The name in an answer to "What should I call you?", such as "Sam" or "I'm Sam", and what she says to it. Only
    /// the first thing said after the question counts.
    pub fn name_answer(&mut self, text: &str, now_ms: u64) -> Option<(String, String)> {
        let asked = self.asked_name_ms.take()?;
        if now_ms.saturating_sub(asked) >= ANSWER_MS || text.contains('?') {
            return None;
        }
        let said = words(text);
        let mut rest = &said[..];
        for opening in [
            &["my", "name", "is"][..],
            &["you", "can", "call", "me"],
            &["call", "me"],
            &["i", "am"],
            &["it", "is"],
            &["i'm"],
            &["im"],
            &["it's"],
            &["just"],
        ] {
            if let Some(after) = rest.strip_prefix(
                opening
                    .iter()
                    .map(|w| w.to_string())
                    .collect::<Vec<_>>()
                    .as_slice(),
            ) {
                rest = after;
            }
        }
        const NOT_NAMES: [&str; 26] = [
            "hi", "hello", "hey", "yes", "no", "ok", "okay", "nothing", "anything", "whatever",
            "thanks", "tired", "good", "fine", "busy", "what", "who", "why", "stop", "quiet",
            "later", "nope", "sup", "yo", "you", "bye",
        ];
        let [name] = rest else { return None };
        let real = name.chars().count() >= 2
            && name
                .chars()
                .all(|c| c.is_alphabetic() || c == '\'' || c == '-')
            && !NOT_NAMES.contains(&name.as_str());
        if !real {
            return None;
        }
        // As the user wrote it, apart from a small first letter.
        let written = text
            .split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .find(|w| w.to_lowercase() == *name)?;
        let mut letters = written.chars();
        let first = letters.next()?;
        let name: String = first.to_uppercase().chain(letters).collect();
        self.last_chat_ms = now_ms;
        let line = self.line("named", now_ms, "", Some(&name))?;
        Some((name, line))
    }

    /// Hears what the user said. Returns her own answer when it was about something coming up or just past; an AI, if
    /// there is one, answers better. `keep` is false while remembering is off.
    pub fn hear(&mut self, text: &str, now_ms: u64, keep: bool) -> Option<String> {
        self.last_chat_ms = now_ms;
        let said = words(text);
        let asked = self
            .asked
            .take()
            .filter(|(_, at)| now_ms.saturating_sub(*at) < ANSWER_MS)
            .map(|(coming, _)| coming);
        let found = keep.then(|| find(text, now_ms, &self.zone)).flatten();
        if let Some(found) = found {
            // The same event with another day has moved.
            self.saved.coming.retain(|c| c.what != found.what);
            if self.saved.coming.len() >= MOST_COMING {
                self.saved.coming.remove(0);
            }
            self.saved.next_id += 1;
            let line = self.line(
                &format!("ack.{}", found.tone.word()),
                now_ms,
                &found.what,
                None,
            );
            self.saved.coming.push(Coming {
                id: self.saved.next_id,
                what: found.what,
                tone: found.tone,
                at_ms: found.at_ms,
                ask_ms: found.ask_ms,
            });
            return line;
        }
        let today = self.day(now_ms);
        let named = self.saved.coming.iter().position(|c| {
            names(&said, &c.what)
                && (calls_off(&said) || (is_told(&said) && self.day(c.at_ms) <= today))
        });
        let told = match named {
            Some(at) if calls_off(&said) => {
                self.saved.coming.remove(at);
                return None;
            }
            Some(at) => Some(self.saved.coming.remove(at)),
            None => None,
        };
        let about = told.or(asked)?;
        // A new question is not an answer.
        if text.trim_end().ends_with('?') {
            return None;
        }
        let key = match outcome(&said) {
            Outcome::Good => "heard.good",
            Outcome::Bad => "heard.bad",
            Outcome::Unclear => "heard.unclear",
        };
        self.line(key, now_ms, &about.what, None)
    }

    /// What an AI should know besides the facts, one sentence each. Call before `hear`, which ends her question.
    /// `share` is false while remembering is off.
    pub fn context(&self, now_ms: u64, share: bool) -> Vec<String> {
        let mut known = vec![self.lines.manner(&self.temperament).to_string()];
        known.push(
            match self.closeness() {
                Closeness::New => "You have only just met the user: be friendly, a little curious.",
                Closeness::Friend => "You and the user are becoming friends.",
                Closeness::Close => {
                    "You and the user know each other well and are at ease together."
                }
                Closeness::Dear => {
                    "The user is very dear to you, and you have a long history together."
                }
            }
            .into(),
        );
        known.push(
            "Never make the user feel guilty for being away or for leaving, and never ask them to stay.".into(),
        );
        if !share {
            return known;
        }
        if let Some((about, at)) = &self.asked
            && now_ms.saturating_sub(*at) < ANSWER_MS
        {
            known.push(format!(
                "You just asked the user about their {}; this is probably their answer.",
                about.what
            ));
        }
        for c in self.saved.coming.iter().take(4) {
            if let Some(when) = self.how_soon(c.at_ms, now_ms) {
                known.push(format!("Coming up for the user: their {} {when}.", c.what));
            }
        }
        known
    }

    /// "today", "tomorrow", "in 3 days"; `None` once it is past.
    fn how_soon(&self, at_ms: u64, now_ms: u64) -> Option<String> {
        let day = |ms| local(ms, &self.zone).map(|t| t.date());
        match day(now_ms)?.until(day(at_ms)?).ok()?.get_days() {
            0 => Some("today".into()),
            1 => Some("tomorrow".into()),
            n if n > 1 => Some(format!("in {n} days")),
            _ => None,
        }
    }

    // ---- speaking first ----

    /// Her day, which starts at 5 in the morning: at 1 a.m. it is still last night.
    fn day(&self, ms: u64) -> String {
        local(ms.saturating_sub(5 * HOUR_MS), &self.zone)
            .map_or_else(String::new, |t| t.date().to_string())
    }

    /// The hour on the user's clock.
    pub fn hour(&self, ms: u64) -> i8 {
        local(ms, &self.zone).map_or(12, |t| t.hour())
    }

    /// Whether she may speak without being spoken to.
    pub fn speaks_first(&self) -> bool {
        self.talks_first
    }

    /// Her words for something the user asked for, such as an alarm. `None` if there are none for `key`.
    pub fn words_for(&mut self, key: &str, now_ms: u64, event: &str) -> Option<String> {
        self.line(key, now_ms, event, None)
    }

    /// Something she says of her own accord, if there is a reason right now. Call it about twice a minute; `changed`
    /// tells whether to save.
    pub fn tick(&mut self, now: &Now) -> (Option<String>, bool) {
        if now.idle_ms >= NOBODY_MS {
            return (None, false);
        }
        self.screen.see(now.doing, now.ms);
        // Whoever is in a full-screen game is here, but not to be greeted; that waits until they are out of it.
        if now.busy {
            return (None, false);
        }
        let away = now.ms.saturating_sub(self.saved.last_present_ms);
        // Kept often enough to know after a crash, without writing the file twice a minute.
        let mut changed =
            now.ms / (10 * MINUTE_MS) != self.saved.last_present_ms / (10 * MINUTE_MS);
        self.saved.last_present_ms = now.ms;
        let before = self.saved.coming.len();
        self.saved
            .coming
            .retain(|c| now.ms < c.ask_ms.saturating_add(STALE_MS));
        changed |= before != self.saved.coming.len();

        let today = self.day(now.ms);
        let new_day = self.saved.last_day != today;
        if new_day {
            self.saved.last_day = today.clone();
            self.saved.days = self.saved.days.saturating_add(1);
            changed = true;
        }
        if !self.talks_first {
            self.first_meeting = false;
            return (None, changed);
        }
        let line = if new_day {
            self.greeting(now, away)
        } else if away >= AWAY_MS && self.screen.in_game() {
            // Not away but in a full-screen game, which she asks about in a moment.
            None
        } else if away >= AWAY_MS {
            let hello = self.line("back", now.ms, "", now.name);
            join(hello, self.ask(now))
        } else if now.ms.saturating_sub(self.last_said_ms) >= SCREEN_QUIET_MS
            && now.ms.saturating_sub(self.last_chat_ms) >= TALKING_MS
            && let Some(key) = self.screen.occasion(now.doing, now.ms)
        {
            self.line(key, now.ms, "", now.name)
        } else if now.ms.saturating_sub(self.last_said_ms) < QUIET_MS
            || now.ms.saturating_sub(self.last_chat_ms) < TALKING_MS
        {
            None
        } else if now.doing != Doing::Work
            && now.doing != Doing::Video
            && let Some(question) = self.ask(now)
        {
            Some(question)
        } else {
            let hour = self.hour(now.ms);
            if (1..5).contains(&hour) && self.saved.late_day != today {
                self.saved.late_day = today;
                self.line("late", now.ms, "", now.name)
            } else {
                None
            }
        };
        if line.is_some() {
            self.last_said_ms = now.ms;
            changed = true;
        }
        (line, changed)
    }

    /// The question about something that is over by now, if any. It is asked once.
    fn ask(&mut self, now: &Now) -> Option<String> {
        let at = self.saved.coming.iter().position(|c| c.ask_ms <= now.ms)?;
        let about = self.saved.coming.remove(at);
        let line = self.line(
            &format!("ask.{}", about.tone.word()),
            now.ms,
            &about.what,
            now.name,
        );
        self.asked = Some((about, now.ms));
        line
    }

    fn greeting(&mut self, now: &Now, away: u64) -> Option<String> {
        if std::mem::take(&mut self.first_meeting) {
            if now.name.is_none() {
                self.asked_name_ms = Some(now.ms);
            }
            return self.line("first", now.ms, "", now.name);
        }
        let at = local(now.ms, &self.zone)?;
        let date = at.date();
        let day = (date.month(), date.day());
        let birthday = now.birthday.and_then(|b| month_and_day(&words(b)));
        let special = if birthday == Some(day) {
            Some("birthday")
        } else {
            match day {
                (1, 1) => Some("newYear"),
                (2, 14) => Some("valentine"),
                (7, 7) => Some("tanabata"),
                (10, 31) => Some("halloween"),
                (12, 24 | 25) => Some("christmas"),
                (12, 31) => Some("lastDay"),
                _ => None,
            }
        };
        let hello = match special {
            Some(key) => self.line(key, now.ms, "", now.name),
            None => match self.together(date) {
                Some(how_long) => self.line("together", now.ms, &how_long, now.name),
                None => {
                    let key = match at.hour() {
                        _ if away >= 3 * DAY_MS => "longAway",
                        5..=11 => "morning",
                        12..=17 => "day",
                        18..=22 => "evening",
                        _ => "night",
                    };
                    self.line(key, now.ms, "", now.name)
                }
            },
        };
        let question = self.ask(now);
        if question.is_some() {
            return join(hello, question);
        }
        let event = self
            .saved
            .coming
            .iter()
            .find(|c| self.how_soon(c.at_ms, now.ms).as_deref() == Some("today"))
            .cloned();
        let wish = event
            .and_then(|c| self.line(&format!("today.{}", c.tone.word()), now.ms, &c.what, None));
        join(hello, wish)
    }

    /// "a week", "a month", "100 days", "a year"... if it is exactly that long since they met.
    fn together(&self, today: jiff::civil::Date) -> Option<String> {
        let met = local(self.saved.met_ms, &self.zone)?.date();
        for (span, words) in [
            (7.days(), "one week"),
            (1.month(), "one month"),
            (100.days(), "100 days"),
            (6.months(), "half a year"),
        ] {
            if met.checked_add(span).ok()? == today {
                return Some(words.into());
            }
        }
        let years = today.year() - met.year();
        (years > 0 && met.checked_add(years.years()).ok()? == today).then(|| {
            if years == 1 {
                "one year".into()
            } else {
                format!("{years} years")
            }
        })
    }

    fn line(&mut self, key: &str, now_ms: u64, event: &str, name: Option<&str>) -> Option<String> {
        self.lines.pick(&self.temperament, key, now_ms, event, name)
    }
}

fn join(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a} {b}")),
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
mod tests;
