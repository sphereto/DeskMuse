//! Finding things that are about to happen in what the user says ("I have a math exam tomorrow"), offline and by rule.
//!
//! Like the memory's fact rules this is modest on purpose: a closed list of events, a clear day, and the user as the
//! one it happens to. Missing one costs little; asking about something that never was would feel wrong.

use jiff::civil::{Date, Weekday};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};
use serde::{Deserialize, Serialize};

const HOUR_MS: u64 = 3_600_000;

/// How to talk about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    /// Something to do well at: wish luck, ask how it went.
    Challenge,
    /// Something to look forward to.
    Fun,
    /// Something hard or worrying: be gentle.
    Care,
}

impl Tone {
    pub fn word(self) -> &'static str {
        match self {
            Tone::Challenge => "challenge",
            Tone::Fun => "fun",
            Tone::Care => "care",
        }
    }
}

const EVENTS: [(&str, Tone); 39] = [
    ("exam", Tone::Challenge),
    ("exams", Tone::Challenge),
    ("test", Tone::Challenge),
    ("quiz", Tone::Challenge),
    ("finals", Tone::Challenge),
    ("midterm", Tone::Challenge),
    ("midterms", Tone::Challenge),
    ("interview", Tone::Challenge),
    ("presentation", Tone::Challenge),
    ("deadline", Tone::Challenge),
    ("audition", Tone::Challenge),
    ("recital", Tone::Challenge),
    ("competition", Tone::Challenge),
    ("tournament", Tone::Challenge),
    ("match", Tone::Challenge),
    ("performance", Tone::Challenge),
    ("meeting", Tone::Challenge),
    ("defense", Tone::Challenge),
    ("party", Tone::Fun),
    ("concert", Tone::Fun),
    ("wedding", Tone::Fun),
    ("date", Tone::Fun),
    ("trip", Tone::Fun),
    ("vacation", Tone::Fun),
    ("flight", Tone::Fun),
    ("reunion", Tone::Fun),
    ("festival", Tone::Fun),
    ("convention", Tone::Fun),
    ("graduation", Tone::Fun),
    ("birthday", Tone::Fun),
    ("surgery", Tone::Care),
    ("operation", Tone::Care),
    ("funeral", Tone::Care),
    ("appointment", Tone::Care),
    ("checkup", Tone::Care),
    ("check-up", Tone::Care),
    ("dentist", Tone::Care),
    ("doctor", Tone::Care),
    ("therapy", Tone::Care),
];

/// Words that show the sentence is about the user.
const MINE: [&str; 10] = [
    "i", "i'm", "im", "i've", "ive", "i'll", "my", "we", "our", "we're",
];

/// Words that show it is not going to happen, already did, is somebody else's, or is only a thought.
const NOT_THIS: [&str; 33] = [
    "not",
    "no",
    "don't",
    "dont",
    "didn't",
    "never",
    "without",
    "if",
    "might",
    "maybe",
    "had",
    "was",
    "were",
    "did",
    "went",
    "yesterday",
    "ago",
    "last",
    "has",
    "he",
    "she",
    "they",
    "his",
    "her",
    "their",
    "you",
    "your",
    "remind",
    "wish",
    "isn't",
    "won't",
    "haven't",
    "ain't",
];

const CANCELLED: [&str; 5] = ["cancelled", "canceled", "postponed", "rescheduled", "moved"];

/// Words that end the description when reading back from the event ("a big *math* exam").
const NOT_A_DETAIL: [&str; 47] = [
    "a",
    "an",
    "the",
    "my",
    "our",
    "this",
    "that",
    "i",
    "i'm",
    "im",
    "i've",
    "ive",
    "i'll",
    "we",
    "we're",
    "have",
    "having",
    "got",
    "get",
    "big",
    "huge",
    "important",
    "another",
    "to",
    "for",
    "at",
    "on",
    "in",
    "is",
    "and",
    "with",
    "of",
    "go",
    "going",
    "there's",
    "about",
    "from",
    "some",
    "really",
    "very",
    "today",
    "tonight",
    "tomorrow",
    "next",
    "big,",
    "two",
    "all",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// "math exam", to follow "your".
    pub what: String,
    pub tone: Tone,
    /// The start of its day, or its time when one was given.
    pub at_ms: u64,
    /// When it is fair to ask how it went.
    pub ask_ms: u64,
}

/// Lower-case words without punctuation at their ends.
pub(crate) fn words(text: &str) -> Vec<String> {
    text.replace('\u{2019}', "'")
        .to_lowercase()
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
                .to_string()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

pub(crate) fn has_any(words: &[String], list: &[&str]) -> bool {
    words.iter().any(|w| list.contains(&w.as_str()))
}

pub(crate) fn local(ms: u64, zone: &TimeZone) -> Option<Zoned> {
    let at = Timestamp::from_millisecond(i64::try_from(ms).ok()?).ok()?;
    Some(at.to_zoned(zone.clone()))
}

fn instant(day: Date, hour: i8, minute: i8, zone: &TimeZone) -> Option<u64> {
    let found = zone
        .to_ambiguous_zoned(day.at(hour, minute, 0, 0))
        .compatible()
        .ok()?;
    u64::try_from(found.timestamp().as_millisecond()).ok()
}

/// Sentences that state something. A full stop only ends one when a space follows, so "3.30" stays whole.
fn statements(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let last = chars.peek().is_none_or(|(_, next)| next.is_whitespace());
        if matches!(c, '!' | '?' | '\n' | ';') || (c == '.' && last) {
            if c != '?' {
                found.push(&text[start..at]);
            }
            start = at + c.len_utf8();
        }
    }
    found.push(&text[start..]);
    found
}

/// The event a sentence is about: its last word's place, and its tone.
fn event_in(words: &[String]) -> Option<(usize, Tone)> {
    let tone = |w: &String| EVENTS.iter().find(|(name, _)| name == w).map(|(_, t)| *t);
    let mut at = words.iter().position(|w| tone(w).is_some())?;
    // "birthday party": the last of a run is the event.
    while words.get(at + 1).is_some_and(|w| tone(w).is_some()) {
        at += 1;
    }
    Some((at, tone(&words[at])?))
}

/// Which pending event (by its description) this message is about, if it names one.
pub(crate) fn names(words: &[String], what: &str) -> bool {
    what.rsplit(' ')
        .next()
        .is_some_and(|event| words.iter().any(|w| w == event))
}

fn describe(words: &[String], at: usize) -> Option<String> {
    let mut start = at;
    while start > 0 && at - start < 3 {
        let word = words[start - 1].as_str();
        let plain = word
            .chars()
            .all(|c| c.is_alphabetic() || c == '\'' || c == '-');
        if !plain || NOT_A_DETAIL.contains(&word) || weekday(word).is_some() {
            break;
        }
        start -= 1;
    }
    let event = words[at].as_str();
    match event {
        // The user's own birthday is a fact, not an event to ask about.
        "birthday" if start == at => return None,
        // "the due date", "up to date".
        "date" if words[..at].iter().any(|w| w == "due" || w == "up") => return None,
        "date" if at == 0 || !matches!(words[at - 1].as_str(), "a" | "first" | "my" | "dinner") => {
            return None;
        }
        _ => {}
    }
    let mut what = words[start..=at].join(" ");
    if matches!(event, "dentist" | "doctor") {
        what.push_str(" visit");
    } else if event == "therapy" {
        what.push_str(" session");
    }
    (what.chars().count() <= 40).then_some(what)
}

fn weekday(word: &str) -> Option<Weekday> {
    Some(match word {
        "monday" => Weekday::Monday,
        "tuesday" => Weekday::Tuesday,
        "wednesday" => Weekday::Wednesday,
        "thursday" => Weekday::Thursday,
        "friday" => Weekday::Friday,
        "saturday" => Weekday::Saturday,
        "sunday" => Weekday::Sunday,
        _ => return None,
    })
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// "january" or "jan". "may" needs care by the caller, being a common word.
fn month(word: &str) -> Option<i8> {
    MONTHS
        .iter()
        .position(|m| *m == word || (word.len() >= 3 && word.len() <= 4 && m.starts_with(word)))
        .and_then(|i| i8::try_from(i + 1).ok())
}

fn day_number(word: &str) -> Option<i8> {
    let digits = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let ending = &word[digits.len()..];
    let day: i8 = digits.parse().ok()?;
    ((1..=31).contains(&day) && matches!(ending, "" | "st" | "nd" | "rd" | "th")).then_some(day)
}

/// The month and day in words such as "March 3rd" or "3 march".
pub fn month_and_day(words: &[String]) -> Option<(i8, i8)> {
    words.windows(2).find_map(|pair| {
        let (a, b) = (pair[0].as_str(), pair[1].as_str());
        month(a)
            .zip(day_number(b))
            .or_else(|| month(b).zip(day_number(a)))
    })
}

fn count(word: &str) -> Option<i64> {
    const SMALL: [&str; 7] = ["one", "two", "three", "four", "five", "six", "seven"];
    match word {
        "a" => Some(1),
        _ => SMALL
            .iter()
            .position(|w| *w == word)
            .and_then(|i| i64::try_from(i + 1).ok())
            .or_else(|| word.parse().ok())
            .filter(|n| (1..=60).contains(n)),
    }
}

fn day_in(words: &[String], today: Date) -> Option<Date> {
    let has = |w: &str| words.iter().any(|x| x == w);
    let after = |days: i64| today.checked_add(days.days()).ok();
    if has("today") || has("tonight") {
        return Some(today);
    }
    if has("tomorrow") {
        let further = words
            .windows(3)
            .any(|w| w[0] == "day" && w[1] == "after" && w[2] == "tomorrow");
        return after(if further { 2 } else { 1 });
    }
    if words
        .windows(2)
        .any(|w| w[0] == "this" && matches!(w[1].as_str(), "morning" | "afternoon" | "evening"))
    {
        return Some(today);
    }
    for w in words.windows(3).filter(|w| w[0] == "in") {
        match (count(&w[1]), w[2].as_str()) {
            (Some(n), "day" | "days") => return after(n),
            (Some(n), "week" | "weeks") => return after(n * 7),
            _ => {}
        }
    }
    if let Some((month, day)) = month_and_day(words) {
        let this_year = Date::new(today.year(), month, day).ok();
        return match this_year {
            Some(date) if date >= today => Some(date),
            _ => Date::new(today.year() + 1, month, day).ok(),
        };
    }
    if let Some(wanted) = words.iter().find_map(|w| weekday(w)) {
        // Today's own name means a week from now; for today people say "today".
        return (1..=7)
            .filter_map(after)
            .find(|day| day.weekday() == wanted);
    }
    words
        .windows(2)
        .any(|w| w[0] == "next" && w[1] == "week")
        .then(|| after(7))
        .flatten()
}

/// "at 3", "at 3pm", "at 3:30 pm", "at noon". A bare 1 to 7 is taken as the afternoon.
fn time_in(words: &[String]) -> Option<(i8, i8)> {
    let at = words.iter().position(|w| w == "at")?;
    let first = words.get(at + 1)?;
    if first == "noon" {
        return Some((12, 0));
    }
    let digits: String = first
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, ':' | '.'))
        .collect();
    let ending = &first[digits.len()..];
    let half = if ending.is_empty() {
        words.get(at + 2).map_or("", String::as_str)
    } else {
        ending
    };
    let (hour, minute) = digits.split_once([':', '.']).unwrap_or((&digits, "0"));
    let hour: i8 = hour.parse().ok()?;
    let minute: i8 = minute.parse().ok()?;
    let hour = match half {
        "am" | "a.m" if (1..=12).contains(&hour) => hour % 12,
        "pm" | "p.m" if (1..=12).contains(&hour) => hour % 12 + 12,
        _ if (1..=7).contains(&hour) => hour + 12,
        _ => hour,
    };
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some((hour, minute))
}

/// What is coming up according to `text`, if it says so clearly.
pub fn find(text: &str, now_ms: u64, zone: &TimeZone) -> Option<Found> {
    let now = local(now_ms, zone)?;
    statements(text).into_iter().find_map(|sentence| {
        let words = words(sentence);
        let moved = has_any(&words, &CANCELLED);
        if !has_any(&words, &MINE) || (!moved && has_any(&words, &NOT_THIS)) {
            return None;
        }
        let (at, tone) = event_in(&words)?;
        let what = describe(&words, at)?;
        let day = day_in(&words, now.date())?;
        let time = time_in(&words);
        let at_ms = match time {
            Some((hour, minute)) => instant(day, hour, minute, zone)?,
            None => instant(day, 0, 0, zone)?,
        };
        if time.is_some() && at_ms <= now_ms {
            return None;
        }
        let late = has_any(&words, &["tonight", "evening", "night"]);
        let next_morning = instant(day.tomorrow().ok()?, 9, 0, zone)?;
        let ask_ms = match time {
            Some((hour, _)) if hour < 20 => at_ms + 2 * HOUR_MS,
            None if !late => instant(day, 18, 0, zone)?,
            _ => next_morning,
        };
        // Said late in the day itself: leave it until the morning.
        let ask_ms = if ask_ms < now_ms + 2 * HOUR_MS {
            next_morning
        } else {
            ask_ms
        };
        Some(Found {
            what,
            tone,
            at_ms,
            ask_ms,
        })
    })
}

/// Whether the message calls something off (or moves it).
pub(crate) fn calls_off(words: &[String]) -> bool {
    has_any(words, &CANCELLED)
}

/// How something went, from the user's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Good,
    Bad,
    Unclear,
}

pub(crate) fn outcome(words: &[String]) -> Outcome {
    const GOOD: [&str; 26] = [
        "good",
        "great",
        "well",
        "fine",
        "amazing",
        "awesome",
        "passed",
        "won",
        "nice",
        "fun",
        "perfect",
        "excellent",
        "happy",
        "aced",
        "wonderful",
        "loved",
        "smoothly",
        "easy",
        "better",
        "fantastic",
        "okay",
        "ok",
        "relieved",
        "lovely",
        "yes",
        "nailed",
    ];
    const BAD: [&str; 22] = [
        "bad",
        "badly",
        "terrible",
        "awful",
        "failed",
        "horrible",
        "lost",
        "sad",
        "hard",
        "worse",
        "worst",
        "poorly",
        "stressful",
        "rough",
        "boring",
        "tired",
        "hurts",
        "painful",
        "difficult",
        "cried",
        "disaster",
        "nervous",
    ];
    const NOT: [&str; 9] = [
        "not", "didn't", "don't", "wasn't", "isn't", "never", "no", "cannot", "can't",
    ];
    let mut score = 0;
    for (i, word) in words.iter().enumerate() {
        let one = if GOOD.contains(&word.as_str()) {
            1
        } else if BAD.contains(&word.as_str()) {
            -1
        } else {
            continue;
        };
        let turned = words[i.saturating_sub(3)..i]
            .iter()
            .any(|w| NOT.contains(&w.as_str()));
        score += if turned { -one } else { one };
    }
    match score {
        1.. => Outcome::Good,
        0 => Outcome::Unclear,
        _ => Outcome::Bad,
    }
}

/// The user telling how something went.
pub(crate) fn is_told(words: &[String]) -> bool {
    has_any(
        words,
        &[
            "went", "was", "were", "passed", "failed", "over", "done", "finished", "aced", "won",
            "lost",
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    /// Thursday 31 December 2026, 10:00.
    fn now() -> u64 {
        at(date(2026, 12, 31), 10)
    }

    fn at(day: Date, hour: i8) -> u64 {
        instant(day, hour, 0, &TimeZone::UTC).unwrap()
    }

    fn found(text: &str) -> Option<Found> {
        find(text, now(), &TimeZone::UTC)
    }

    #[test]
    fn events_are_found_with_their_day() {
        for (text, what, tone, ask) in [
            (
                "I have a math exam tomorrow",
                "math exam",
                Tone::Challenge,
                at(date(2027, 1, 1), 18),
            ),
            (
                "ugh, my job interview is on monday at 3pm.",
                "job interview",
                Tone::Challenge,
                at(date(2027, 1, 4), 17),
            ),
            (
                "I'm going to a birthday party tonight!",
                "birthday party",
                Tone::Fun,
                at(date(2027, 1, 1), 9),
            ),
            (
                "I\u{2019}ve got a big presentation on January 5th",
                "presentation",
                Tone::Challenge,
                at(date(2027, 1, 5), 18),
            ),
            (
                "I need to go to the dentist in two days",
                "dentist visit",
                Tone::Care,
                at(date(2027, 1, 2), 18),
            ),
            (
                "Hi! My sister's wedding is next friday",
                "sister's wedding",
                Tone::Fun,
                at(date(2027, 1, 1), 18),
            ),
            (
                "i have a first date tomorrow night",
                "first date",
                Tone::Fun,
                at(date(2027, 1, 2), 9),
            ),
        ] {
            let got = found(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(
                (got.what.as_str(), got.tone, got.ask_ms),
                (what, tone, ask),
                "{text}"
            );
        }
    }

    #[test]
    fn what_is_not_the_users_or_not_certain_is_left_alone() {
        for text in [
            "I don't have an exam tomorrow",
            "do I have an exam tomorrow?",
            "my brother has an exam tomorrow",
            "I had an exam today",
            "I might have an interview on friday",
            "exam tomorrow",
            "I have an exam",
            "my birthday is tomorrow",
            "I have to keep up to date today",
            "I have a meeting at 9am today",
            "remind me of my exam tomorrow",
        ] {
            assert_eq!(found(text), None, "{text}");
        }
    }

    #[test]
    fn outcomes_see_through_a_not() {
        for (text, want) in [
            ("it went really well!", Outcome::Good),
            ("not bad", Outcome::Good),
            ("it did not go well", Outcome::Bad),
            ("I failed", Outcome::Bad),
            ("I will know next week", Outcome::Unclear),
        ] {
            assert_eq!(outcome(&words(text)), want, "{text}");
        }
    }
}
