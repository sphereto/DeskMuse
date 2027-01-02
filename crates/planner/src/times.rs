//! When something is meant: "in 10 minutes", "tomorrow at 9", "after dinner", "on the 15th at half past five".
//!
//! Everything here is rules. A time that had to be guessed ("after dinner") says so, and she always says the time back.

use crate::when::{Repeat, clamped, day_bit, days_after, instant, is_weekend, local, within_day};
use jiff::civil::{Date, Time as ClockTime, Weekday};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

const DAY_MS: u64 = 86_400_000;
/// Minutes in a day. A time of day past this is in the small hours of the night it belongs to.
const DAY_MIN: u32 = 24 * 60;

/// Parts of the day she places other things around.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Habit {
    Wake,
    Breakfast,
    WorkStart,
    Lunch,
    SchoolEnd,
    WorkEnd,
    Dinner,
    Bed,
}

/// When those are for this user, in minutes after midnight. Anything not told is a guess.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Habits {
    wake: Option<u32>,
    breakfast: Option<u32>,
    work_start: Option<u32>,
    lunch: Option<u32>,
    school_end: Option<u32>,
    work_end: Option<u32>,
    dinner: Option<u32>,
    bed: Option<u32>,
}

impl Habits {
    fn slot(&mut self, habit: Habit) -> &mut Option<u32> {
        match habit {
            Habit::Wake => &mut self.wake,
            Habit::Breakfast => &mut self.breakfast,
            Habit::WorkStart => &mut self.work_start,
            Habit::Lunch => &mut self.lunch,
            Habit::SchoolEnd => &mut self.school_end,
            Habit::WorkEnd => &mut self.work_end,
            Habit::Dinner => &mut self.dinner,
            Habit::Bed => &mut self.bed,
        }
    }

    pub fn told(&self, habit: Habit) -> Option<u32> {
        *self.clone().slot(habit)
    }

    /// `minutes` after midnight. Going to bed at 1 belongs to the night before.
    pub fn tell(&mut self, habit: Habit, minutes: u32) {
        let small_hours = habit == Habit::Bed && minutes < 6 * 60;
        *self.slot(habit) = Some(minutes % DAY_MIN + if small_hours { DAY_MIN } else { 0 });
    }

    /// What was told, or else a guess.
    pub(crate) fn minutes(&self, habit: Habit) -> u32 {
        self.told(habit).unwrap_or(match habit {
            Habit::Wake => 7 * 60,
            Habit::Breakfast => 8 * 60,
            Habit::WorkStart => 9 * 60,
            Habit::Lunch => 12 * 60,
            Habit::SchoolEnd => 15 * 60,
            Habit::WorkEnd => 17 * 60,
            Habit::Dinner => 19 * 60,
            Habit::Bed => 22 * 60 + 30,
        })
    }
}

/// What a time was worked out from, when no clock time was said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guess {
    Habit(Habit),
    /// "Tomorrow", "in the evening": a usual hour for it.
    Hour,
}

/// The moment and the place it is asked in.
pub(crate) struct Here<'a> {
    pub now_ms: u64,
    pub zone: &'a TimeZone,
    pub habits: &'a Habits,
}

/// The message as words: `raw` as typed, `low` lower-cased and without punctuation at the ends.
pub(crate) struct Words<'a> {
    pub raw: Vec<&'a str>,
    pub low: Vec<String>,
}

impl<'a> Words<'a> {
    pub fn new(text: &'a str) -> Self {
        let raw: Vec<&str> = text.split_whitespace().collect();
        let low = raw
            .iter()
            .map(|w| {
                w.to_lowercase()
                    .replace(['\u{2019}', '\''], "")
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_string()
            })
            .collect();
        Self { raw, low }
    }

    pub fn at(&self, i: usize) -> &str {
        self.low.get(i).map_or("", String::as_str)
    }

    pub fn starts(&self, i: usize, words: &str) -> Option<usize> {
        let mut end = i;
        for word in words.split(' ') {
            if self.at(end) != word {
                return None;
            }
            end += 1;
        }
        Some(end)
    }

    /// The first of the alternatives found at `i`.
    pub fn any(&self, i: usize, alternatives: &[&str]) -> Option<usize> {
        alternatives.iter().find_map(|a| self.starts(i, a))
    }
}

/// "twenty" to "ninety".
fn tens(word: &str) -> Option<u32> {
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let index = TENS.iter().position(|t| *t == word)?;
    Some((index as u32 + 2) * 10)
}

/// A number as one or two words ("twenty five", "twenty-five") followed by where it ends.
pub(crate) fn count(w: &Words, i: usize) -> Option<(u32, usize)> {
    if let Some(next) = w.any(i, &["a couple of", "a couple", "couple of"]) {
        return Some((2, next));
    }
    if let Some(next) = w.any(i, &["a few", "few"]) {
        // "A few minutes" is longer than a few hours are many.
        return Some((if w.at(next).starts_with("min") { 5 } else { 3 }, next));
    }
    let word = w.at(i);
    let (first, second) = word.split_once('-').unwrap_or((word, w.at(i + 1)));
    if let (Some(t), Some(units @ 1..=9)) = (tens(first), number(second))
        && second != "a"
        && second != "an"
    {
        return Some((t + units, if word.contains('-') { i + 1 } else { i + 2 }));
    }
    number(word).map(|n| (n, i + 1))
}

pub(crate) fn number(word: &str) -> Option<u32> {
    const NAMES: [&str; 12] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve",
    ];
    if let Ok(n) = word.parse::<u32>() {
        return Some(n);
    }
    match word {
        "a" | "an" => Some(1),
        "thirteen" => Some(13),
        "fourteen" => Some(14),
        "fifteen" => Some(15),
        "sixteen" => Some(16),
        "seventeen" => Some(17),
        "eighteen" => Some(18),
        "nineteen" => Some(19),
        _ => tens(word).or_else(|| NAMES.iter().position(|n| *n == word).map(|i| i as u32 + 1)),
    }
}

pub(crate) fn unit_ms(word: &str) -> Option<u64> {
    match word {
        "second" | "seconds" | "sec" | "secs" => Some(1_000),
        "minute" | "minutes" | "min" | "mins" => Some(60_000),
        "hour" | "hours" | "hr" | "hrs" => Some(3_600_000),
        "day" | "days" => Some(DAY_MS),
        "week" | "weeks" => Some(7 * DAY_MS),
        _ => None,
    }
}

/// "10 minutes", "an hour", "half an hour", "10min", "1 hour and 30 minutes". Returns the length and where it ends.
pub(crate) fn duration(w: &Words, i: usize) -> Option<(u64, usize)> {
    let mut total = 0u64;
    let mut end = i;
    loop {
        let (part, next) = if let Some(next) = w.any(end, &["half an hour", "half hour"]) {
            (1_800_000, next)
        } else if let Some((n, to)) = count(w, end)
            && let Some(unit) = unit_ms(w.at(to))
        {
            // "An hour and a half".
            let half = w.starts(to + 1, "and a half");
            let extra = if half.is_some() { unit / 2 } else { 0 };
            (
                u64::from(n).checked_mul(unit)?.checked_add(extra)?,
                half.unwrap_or(to + 1),
            )
        } else if let Some((n, to)) = count(w, end)
            && let Some(to) = w.starts(to, "and a half")
            && let Some(unit) = unit_ms(w.at(to))
        {
            (
                u64::from(n).checked_mul(unit)?.checked_add(unit / 2)?,
                to + 1,
            )
        } else {
            let word = w.at(end);
            let split = word.find(|c: char| !c.is_ascii_digit()).filter(|&s| s > 0);
            let Some((n, unit)) = split.and_then(|s| {
                Some((
                    word[..s].parse::<u64>().ok()?,
                    unit_ms(word[s..].trim_start_matches('-'))?,
                ))
            }) else {
                break;
            };
            (n.checked_mul(unit)?, end + 1)
        };
        total = total.checked_add(part)?;
        end = next;
        if w.at(end) == "and" && duration(w, end + 1).is_some() {
            end += 1;
        }
    }
    // Ten years is nonsense, not a reminder.
    (total > 0 && total <= 3_650 * DAY_MS).then_some((total, end))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Half {
    Am,
    Pm,
}

/// A clock time: "5", "5pm", "5:30", "17:00", "5 pm", "noon". `hour` is 0-23 once `half` is applied.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Clock {
    pub hour: u32,
    pub minute: u32,
    /// The hour could be morning or evening.
    pub either: bool,
    /// Written so that it can only be a time: "5pm", "17:30", "noon".
    pub plain: bool,
}

pub(crate) fn clock(w: &Words, i: usize) -> Option<(Clock, usize)> {
    let fixed = |hour| Clock {
        hour,
        minute: 0,
        either: false,
        plain: true,
    };
    match w.at(i) {
        "noon" | "midday" => return Some((fixed(12), i + 1)),
        "midnight" => return Some((fixed(0), i + 1)),
        _ => {}
    }
    // "Half past five", "quarter to six", "ten past 5".
    let (minutes, next) = match w.any(i, &["half", "a quarter", "quarter"]) {
        Some(next) if w.at(i) == "half" => (Some(30), next),
        Some(next) => (Some(15), next),
        None => count(w, i).map_or((None, i), |(n, next)| (Some(n), next)),
    };
    // "Half 7" is half past seven.
    if w.at(i) == "half"
        && let Some((hour, end)) = clock(w, next)
        && hour.either
        && hour.minute == 0
    {
        let plain = true;
        let minute = 30;
        return Some((
            Clock {
                minute,
                plain,
                ..hour
            },
            end,
        ));
    }
    let spelled = w.any(next, &["minutes", "mins"]);
    // "9 to 5" is a working day, not nine minutes to five.
    let minutes = minutes.filter(|n| n % 5 == 0 || spelled.is_some());
    let next = spelled.unwrap_or(next);
    if let Some(minutes @ 1..=59) = minutes
        && let Some(hour_at) = w.any(next, &["past", "after", "to"])
        && (w.at(next) != "after" || w.at(i).contains("quarter") || w.at(i) == "half")
        && let Some((hour, end)) = clock(w, hour_at)
        && hour.minute == 0
    {
        let back = w.at(next) == "to";
        let whole = if !back {
            hour.hour
        } else if hour.either && hour.hour == 1 {
            12
        } else {
            (hour.hour + 23) % 24
        };
        return Some((
            Clock {
                hour: whole,
                minute: if back { 60 - minutes } else { minutes },
                either: hour.either,
                plain: true,
            },
            end,
        ));
    }
    digital(w, i)
}

/// "5", "5pm", "5:30", "17:00", "5 o'clock".
fn digital(w: &Words, i: usize) -> Option<(Clock, usize)> {
    let mut word = w
        .at(i)
        .trim_end_matches("ish")
        .trim_end_matches('-')
        .replace('.', ":")
        .replace("::", ":");
    let mut end = i + 1;
    let mut half = None;
    for (suffix, value) in [
        ("a:m", Half::Am),
        ("p:m", Half::Pm),
        ("am", Half::Am),
        ("pm", Half::Pm),
    ] {
        if let Some(rest) = word.strip_suffix(suffix) {
            word = rest.trim_end_matches(':').to_string();
            half = Some(value);
            break;
        }
    }
    if half.is_none() {
        half = match w.at(end).replace('.', "").as_str() {
            "am" => Some(Half::Am),
            "pm" => Some(Half::Pm),
            _ => None,
        };
        end += usize::from(half.is_some());
    }
    let (h, m) = match word.split_once(':') {
        Some((h, m)) if m.len() == 2 => (h.parse().ok()?, m.parse().ok()?),
        Some(_) => return None,
        // "At 530", as it is often typed.
        None if (3..=4).contains(&word.len()) && word.parse::<u32>().is_ok() => {
            let n: u32 = word.parse().ok()?;
            (n / 100, n % 100)
        }
        None => (number(&word).filter(|_| word != "a" && word != "an")?, 0),
    };
    if h > 23 || m > 59 || (half.is_some() && !(1..=12).contains(&h)) {
        return None;
    }
    let either = half.is_none() && (1..=12).contains(&h) && !word.starts_with('0');
    let hour = match half {
        Some(Half::Am) => h % 12,
        Some(Half::Pm) => h % 12 + 12,
        None => h,
    };
    let oclock = w.at(end) == "oclock";
    end += usize::from(oclock);
    Some((
        Clock {
            hour,
            minute: m,
            either,
            plain: half.is_some() || oclock || word.contains(':'),
        },
        end,
    ))
}

pub(crate) fn weekday(word: &str) -> Option<Weekday> {
    match word {
        "monday" => Some(Weekday::Monday),
        "tuesday" => Some(Weekday::Tuesday),
        "wednesday" => Some(Weekday::Wednesday),
        "thursday" => Some(Weekday::Thursday),
        "friday" => Some(Weekday::Friday),
        "saturday" => Some(Weekday::Saturday),
        "sunday" => Some(Weekday::Sunday),
        _ => None,
    }
}

fn month(word: &str) -> Option<i8> {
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
    let index = MONTHS
        .iter()
        .position(|m| *m == word || (word.len() == 3 && m.starts_with(word)))?;
    i8::try_from(index + 1).ok()
}

/// "15th", and with `plain` also "15".
fn day_number(word: &str, plain: bool) -> Option<i8> {
    let bare = ["st", "nd", "rd", "th"]
        .iter()
        .find_map(|end| word.strip_suffix(end));
    let digits = if plain { bare.unwrap_or(word) } else { bare? };
    digits.parse().ok().filter(|n| (1..=31).contains(n))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Morning,
    Afternoon,
    Evening,
    Night,
}

impl Part {
    fn named(word: &str) -> Option<Self> {
        match word {
            "morning" => Some(Self::Morning),
            "afternoon" => Some(Self::Afternoon),
            "evening" => Some(Self::Evening),
            "night" => Some(Self::Night),
            _ => None,
        }
    }

    /// The hour meant when only the part of the day is said, in minutes.
    fn usual(self) -> u32 {
        match self {
            Self::Morning => 9 * 60,
            Self::Afternoon => 15 * 60,
            Self::Evening => 19 * 60,
            Self::Night => 20 * 60,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Day {
    offset: Option<u64>,
    weekday: Option<Weekday>,
    /// Day of the month, and the month if it was said.
    date: Option<(i8, Option<i8>)>,
    /// The Monday after this week.
    next_week: bool,
    repeat: Option<Repeat>,
    part: Option<Part>,
}

impl Day {
    /// Says which day, not only which part of it.
    fn names_a_day(&self) -> bool {
        self.offset.is_some()
            || self.weekday.is_some()
            || self.date.is_some()
            || self.next_week
            || self.repeat.is_some()
    }
}

/// What a day word says about the day.
type Meaning = fn(&mut Day);

/// "tomorrow", "on friday", "every day", "in the evening", "on the 15th"... at `i`.
fn day_words(w: &Words, i: usize, day: &mut Day) -> Option<usize> {
    if let Some(end) = repeats(w, i, day) {
        return Some(end);
    }
    // "Before christmas", "before friday": the day before it.
    if w.at(i) == "before" {
        let mut next = Day::default();
        let end = day_words(w, i + 1, &mut next).filter(|_| next.repeat.is_none())?;
        if let Some(wd) = next.weekday {
            day.weekday = Some(wd.previous());
        } else {
            let (number, month) = next.date?;
            day.date = Some(match (number, month) {
                (2.., _) => (number - 1, month),
                // A leap year makes no difference to a day's warning.
                (_, Some(m)) => {
                    let m = if m == 1 { 12 } else { m - 1 };
                    (clamped(2027, m, 31)?.day(), Some(m))
                }
                _ => return None,
            });
        }
        return Some(end);
    }
    const SIMPLE: [(&str, Meaning); 15] = [
        ("every weekday", |d| d.repeat = Some(Repeat::Weekdays)),
        ("on weekdays", |d| d.repeat = Some(Repeat::Weekdays)),
        ("every day", |d| d.repeat = Some(Repeat::Daily)),
        ("each day", |d| d.repeat = Some(Repeat::Daily)),
        ("everyday", |d| d.repeat = Some(Repeat::Daily)),
        ("daily", |d| d.repeat = Some(Repeat::Daily)),
        ("the day after tomorrow", |d| d.offset = Some(2)),
        ("day after tomorrow", |d| d.offset = Some(2)),
        ("tomorrow", |d| d.offset = Some(1)),
        ("today", |d| d.offset = Some(0)),
        ("tonight", |d| {
            (d.offset, d.part) = (Some(0), Some(Part::Night))
        }),
        ("this weekend", |d| d.weekday = Some(Weekday::Saturday)),
        ("at the weekend", |d| d.weekday = Some(Weekday::Saturday)),
        ("on the weekend", |d| d.weekday = Some(Weekday::Saturday)),
        ("next week", |d| d.next_week = true),
    ];
    let i = match w.any(i, &["by", "on", "for"]) {
        Some(next)
            if SIMPLE[6..]
                .iter()
                .any(|(words, _)| w.starts(next, words).is_some()) =>
        {
            next
        }
        _ => i,
    };
    let mut end = None;
    for (words, apply) in SIMPLE {
        if let Some(next) = w.starts(i, words) {
            apply(day);
            end = Some(next);
            break;
        }
    }
    // "Every morning", "this afternoon", "in the evening", "at night".
    if end.is_none()
        && let Some(next) = w.any(i, &["every", "each", "this", "in the", "at"])
        && let Some(part) = Part::named(w.at(next))
        && (w.at(i) != "at" || part == Part::Night)
    {
        day.part = Some(part);
        match w.at(i) {
            "every" | "each" => day.repeat = Some(Repeat::Daily),
            "this" => day.offset = Some(0),
            _ => {}
        }
        return Some(next + 1);
    }
    if end.is_none() {
        let after = w
            .any(i, &["every", "each", "on", "by", "next", "this"])
            .unwrap_or(i);
        if let Some(found) = weekday(w.at(after).trim_end_matches('s')) {
            day.weekday = Some(found);
            if matches!(w.at(i), "every" | "each") || w.at(after).ends_with('s') {
                day.repeat = Some(Repeat::Weekly);
            }
            end = Some(after + 1);
        }
    }
    let end = match end {
        Some(end) => end,
        None => calendar_day(w, i, day)?,
    };
    // "Tomorrow morning", "friday night".
    match Part::named(w.at(end)) {
        Some(part) if day.part.is_none() => {
            day.part = Some(part);
            Some(end + 1)
        }
        _ => Some(end),
    }
}

/// A repeat still to be filled in from the day it starts on.
const MONTHLY: Repeat = Repeat::Monthly(0);
const YEARLY: Repeat = Repeat::Yearly { month: 0, day: 0 };

/// "every other day", "every month on the 1st", "every monday and thursday", "every 30 minutes".
fn repeats(w: &Words, i: usize, day: &mut Day) -> Option<usize> {
    if let Some(end) = w.any(
        i,
        &[
            "of every month",
            "of each month",
            "every month",
            "each month",
            "monthly",
        ],
    ) {
        day.repeat = Some(MONTHLY);
        return Some(end);
    }
    if let Some(end) = w.any(
        i,
        &[
            "of every year",
            "every year",
            "each year",
            "yearly",
            "annually",
            "once a year",
        ],
    ) {
        day.repeat = Some(YEARLY);
        return Some(end);
    }
    if let Some(end) = w.any(
        i,
        &["every weekend", "on weekends", "at weekends", "weekends"],
    ) {
        day.repeat = Some(Repeat::Days(0b110_0000));
        return Some(end);
    }
    let minutes = |every| Repeat::Minutes {
        every,
        from: 0,
        to: 0,
    };
    if w.at(i) == "hourly" {
        day.repeat = Some(minutes(60));
        return Some(i + 1);
    }
    // "On mondays and thursdays", "every monday, wednesday and friday".
    let from = w.any(i, &["every", "each", "on"]).unwrap_or(i);
    let (mut days, mut end, mut plural) = (0u8, from, false);
    while let Some(found) = weekday(w.at(end).trim_end_matches('s')) {
        days |= day_bit(found);
        plural |= w.at(end).ends_with('s');
        end += 1;
        let next = w.any(end, &["and on", "and every", "and"]).unwrap_or(end);
        if weekday(w.at(next).trim_end_matches('s')).is_none() {
            break;
        }
        end = next;
    }
    if days.count_ones() > 1 && (plural || matches!(w.at(i), "every" | "each")) {
        day.repeat = Some(Repeat::Days(days));
        return Some(end);
    }
    let every = w.any(i, &["every", "each"])?;
    if let Some(n) = day_number(w.at(every), false) {
        // "Every 15th", "every 3rd of march".
        day.date = Some((n, None));
        day.repeat = Some(MONTHLY);
        return Some(w.any(every + 1, &["of the month"]).unwrap_or(every + 1));
    }
    if month(w.at(every)).is_some() {
        let end = calendar_day(w, every, day)?;
        day.repeat = Some(YEARLY);
        return Some(end);
    }
    let (n, unit) = match w.any(every, &["other", "second"]) {
        Some(next) => (2, next),
        None if w.at(every) == "half" => {
            let end = w.any(every, &["half an hour", "half hour"])?;
            day.repeat = Some(minutes(30));
            return Some(end);
        }
        None => count(w, every).unwrap_or((1, every)),
    };
    let word = w.at(unit);
    day.repeat = Some(match word {
        "day" | "days" if n > 1 => Repeat::EveryDays(n.min(366)),
        "week" | "weeks" if n > 1 => Repeat::EveryDays(n.min(52) * 7),
        "week" => Repeat::Weekly,
        _ if weekday(word).is_some() && n == 2 => {
            day.weekday = weekday(word);
            Repeat::EveryDays(14)
        }
        _ => {
            let (ms, end) = duration(w, every)
                .or_else(|| Some((unit_ms(word)?.checked_mul(u64::from(n))?, unit + 1)))?;
            let every = u32::try_from(ms / 60_000).ok()?;
            if !(1..DAY_MIN).contains(&every) {
                return None;
            }
            day.repeat = Some(minutes(every));
            return Some(end);
        }
    });
    Some(unit + 1)
}

/// The same date every year, by name. Apostrophes are gone by now ("new year's eve").
pub(crate) fn holiday(w: &Words, i: usize) -> Option<((i8, i8), usize)> {
    const DAYS: [(&str, (i8, i8)); 13] = [
        ("christmas eve", (24, 12)),
        ("christmas day", (25, 12)),
        ("christmas", (25, 12)),
        ("xmas", (25, 12)),
        ("boxing day", (26, 12)),
        ("new years eve", (31, 12)),
        ("new year eve", (31, 12)),
        ("new years day", (1, 1)),
        ("new years", (1, 1)),
        ("new year", (1, 1)),
        ("valentines day", (14, 2)),
        ("valentines", (14, 2)),
        ("halloween", (31, 10)),
    ];
    DAYS.iter()
        .find_map(|(name, on)| Some((*on, w.starts(i, name)?)))
}

/// "first" to "tenth".
fn spelled_day(word: &str) -> Option<i8> {
    const NAMES: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    let index = NAMES.iter().position(|n| *n == word)?;
    i8::try_from(index + 1).ok()
}

/// "on the 15th", "march 3rd", "on 3 march", "the 3rd of march".
fn calendar_day(w: &Words, i: usize, day: &mut Day) -> Option<usize> {
    let on = w
        .any(i, &["on", "by", "at"])
        .or((i > 0 && w.at(i - 1) == "before").then_some(i));
    let start = on.unwrap_or(i);
    // "Buy a christmas card" is not a day, "on christmas" is.
    if on.is_some()
        && let Some(((number, month), end)) = holiday(w, start)
    {
        day.date = Some((number, Some(month)));
        return Some(end);
    }
    let of_month = |at: usize| {
        let end = w.any(at, &["of the month", "of every month", "of each month"])?;
        Some((end, w.at(at + 1) != "the"))
    };
    if on.is_some()
        && let Some(next) = w.any(start, &["the last day", "the last"])
        && let Some((end, every)) = of_month(next)
    {
        day.date = Some((31, None));
        day.repeat = every.then_some(MONTHLY).or(day.repeat);
        return Some(end);
    }
    if on.is_some()
        && let Some(n) = w.any(start, &["the"]).and_then(|at| spelled_day(w.at(at)))
        && let Some((end, every)) = of_month(start + 2)
    {
        day.date = Some((n, None));
        day.repeat = every.then_some(MONTHLY).or(day.repeat);
        return Some(end);
    }
    if let Some(m) = month(w.at(start))
        && let Some(n) = day_number(w.at(start + 1), true)
    {
        day.date = Some((n, Some(m)));
        return Some(start + 2);
    }
    let at = w.any(start, &["the"]).unwrap_or(start);
    let after = w.any(at + 1, &["of"]).unwrap_or(at + 1);
    if let Some(m) = month(w.at(after))
        && let Some(n) = day_number(w.at(at), true)
    {
        day.date = Some((n, Some(m)));
        return Some(after + 1);
    }
    // "The 15th" on its own could be anything; "on the 15th" is a day.
    on?;
    day.date = Some((day_number(w.at(at), false)?, None));
    Some(w.any(at + 1, &["of the month"]).unwrap_or(at + 1))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Before,
    At,
    After,
}

/// "after dinner", "before bed", "when I wake up".
fn around(w: &Words, i: usize) -> Option<((Side, Habit), usize)> {
    const NAMES: [(Habit, &[&str]); 7] = [
        (Habit::Breakfast, &["breakfast"]),
        (
            Habit::Lunch,
            &["lunch time", "lunchtime", "lunch break", "lunch"],
        ),
        (
            Habit::Dinner,
            &["dinner time", "dinnertime", "dinner", "supper"],
        ),
        (Habit::WorkEnd, &["work", "finish work", "get off work"]),
        (Habit::SchoolEnd, &["school"]),
        (
            Habit::Bed,
            &[
                "bed time",
                "bedtime",
                "bed",
                "go to bed",
                "go to sleep",
                "sleep",
            ],
        ),
        (Habit::Wake, &["wake up", "waking up", "get up"]),
    ];
    let (side, next) = if let Some(next) = w.any(i, &["right after", "just after", "after"]) {
        (Side::After, next)
    } else if let Some(next) = w.any(i, &["right before", "just before", "before"]) {
        (Side::Before, next)
    } else if let Some(next) = w.any(i, &["as soon as", "when", "once"]) {
        // Only for something the user does: "when I wake up".
        w.starts(next, "i")?;
        (Side::After, next)
    } else {
        (Side::At, w.any(i, &["at", "during", "around"])?)
    };
    let next = w
        .any(
            next,
            &[
                "i have", "i eat", "having", "eating", "going to", "i", "my", "the", "our",
            ],
        )
        .unwrap_or(next);
    let (habit, end) = NAMES
        .iter()
        .find_map(|(habit, names)| Some((*habit, w.any(next, names)?)))?;
    let habit = match (side, habit) {
        // "At work" is a place, and after bed comes nothing.
        (Side::At, Habit::WorkEnd | Habit::SchoolEnd | Habit::Wake)
        | (Side::Before, Habit::SchoolEnd)
        | (Side::After, Habit::Bed) => return None,
        (Side::Before, Habit::WorkEnd) => Habit::WorkStart,
        _ => habit,
    };
    Some(((side, habit), end))
}

/// The minute meant by "after dinner", and for "before" the minute it must not pass.
fn around_minutes(side: Side, habit: Habit, habits: &Habits) -> (u32, Option<u32>) {
    let at = habits.minutes(habit);
    match side {
        Side::At => (at, None),
        Side::Before => (at.saturating_sub(30), Some(at)),
        Side::After => match habit {
            Habit::Breakfast => (at + 30, None),
            Habit::Lunch | Habit::Dinner => (at + 60, None),
            Habit::Wake => (at + 10, None),
            _ => (at, None),
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Hour {
    Clock(Clock),
    Around(Side, Habit),
}

/// A time as it was said, not yet placed on the calendar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Said {
    day: Day,
    hour: Option<Hour>,
    /// "In 10 minutes".
    length_ms: Option<u64>,
    /// "From 9 to 5", for something that repeats within the day.
    window: Option<(u32, u32)>,
}

/// Where a time was said.
pub(crate) type Span = (usize, usize);

/// The whole time expression at `i`, as far as it goes. `alone` is for an answer to "when?", where "5" is enough.
pub(crate) fn said_at(w: &Words, i: usize, alone: bool) -> Option<(Said, usize)> {
    let mut said = Said::default();
    let mut end = i;
    let length = w.any(i, &["in about", "in around", "in"]);
    if let Some((ms, to)) = length
        .or(alone.then_some(i))
        .and_then(|from| duration(w, from))
    {
        said.length_ms = Some(ms);
        end = to;
    } else if let Some((ms, to)) = duration(w, i)
        && let Some(to) = w.any(to, &["from now"])
    {
        said.length_ms = Some(ms);
        end = to;
    } else if w.at(i) == "in"
        && let Some(n @ 5..=90) = number(w.at(i + 1))
        && matches!(w.at(i + 2), "" | "to")
    {
        // "Take the bread out in 10."
        said.length_ms = Some(u64::from(n) * 60_000);
        end = i + 2;
    }
    if let Some(to) = w.any(end, &["or so"]).filter(|_| said.length_ms.is_some()) {
        end = to;
    }
    loop {
        if said.hour.is_none()
            && let Some(((side, habit), to)) = around(w, end)
        {
            said.hour = Some(Hour::Around(side, habit));
            end = to;
            continue;
        }
        if matches!(said.day.repeat, Some(Repeat::Minutes { .. }))
            && said.window.is_none()
            && let Some((window, to)) = stretch(w, end)
        {
            said.window = Some(window);
            end = to;
            continue;
        }
        if let Some(to) = w.any(end, &["starting from", "starting"])
            && end > i
            && (clock(w, w.any(to, &["at"]).unwrap_or(to)).is_some()
                || day_words(w, to, &mut Day::default()).is_some())
        {
            end = to;
            if let Some((time, to)) = clock(w, w.any(to, &["at"]).unwrap_or(to)) {
                said.hour = Some(Hour::Clock(time));
                end = to;
            }
            continue;
        }
        if !matches!(said.hour, Some(Hour::Clock(_))) {
            let at = w.any(
                end,
                &["at around", "at about", "at", "by", "around", "about"],
            );
            let bare = w.at(end) == "about" && !alone;
            let found = clock(w, at.unwrap_or(end))
                .filter(|(c, _)| (at.is_some() && !bare) || c.plain || alone);
            if let Some((time, to)) = found {
                said.hour = Some(Hour::Clock(time));
                end = to;
                continue;
            }
        }
        let mut day = said.day.clone();
        if let Some(to) = day_words(w, end, &mut day)
            && day != said.day
        {
            said.day = day;
            end = to;
            continue;
        }
        break;
    }
    (end > i).then_some((said, end))
}

/// "From 9 to 5", "between 10 am and 6 pm", in minutes after midnight.
fn stretch(w: &Words, i: usize) -> Option<((u32, u32), usize)> {
    let (from, next) = digital(w, w.any(i, &["from", "between"])?)?;
    let (to, end) = digital(w, w.any(next, &["to", "until", "till", "and"])?)?;
    let minutes = |c: &Clock, hour: u32| hour * 60 + c.minute;
    let first = if from.either && from.hour % 12 < 5 {
        from.hour % 12 + 12
    } else if from.either {
        from.hour % 12
    } else {
        from.hour
    };
    let from = minutes(&from, first);
    let mut last = minutes(&to, if to.either { to.hour % 12 } else { to.hour });
    while last <= from {
        last += if to.either { DAY_MIN / 2 } else { DAY_MIN };
    }
    Some(((from, last), end))
}

/// The time said anywhere between `start` and `stop`, and the words it took up.
pub(crate) fn find(w: &Words, start: usize, stop: usize) -> Option<(Said, Vec<Span>)> {
    let subject_at = (start..stop)
        .find(|&i| matches!(w.at(i), "to" | "about" | "that"))
        .unwrap_or(stop);
    let mut days: Vec<(Said, Span)> = Vec::new();
    let mut timed: Option<(Said, Span)> = None;
    let mut i = start;
    while i < stop {
        let Some((said, end)) = said_at(w, i, false).filter(|(_, end)| *end <= stop) else {
            i += 1;
            continue;
        };
        // "The 3 o'clock meeting" is a name.
        let name = i > start && ["the", "my", "our", "a"].contains(&w.at(i - 1));
        if name && matches!(said.hour, Some(Hour::Clock(_))) {
            i += 1;
            continue;
        }
        if said.hour.is_some() || said.length_ms.is_some() {
            timed = timed.or(Some((said, (i, end))));
        } else {
            // "Prepare for tomorrow" and "plan friday dinner" are what to do, not when.
            let named = weekday(w.at(i).trim_end_matches('s')).is_some();
            let belongs = i > start
                && ["for", "of", "from", "until", "about", "before", "after"]
                    .contains(&w.at(i - 1));
            let for_day = w.at(i) == "for" && i > start;
            let loose = named && i != start && end != stop;
            if !belongs && !for_day && !loose {
                days.push((said, (i, end)));
            }
        }
        i = end;
    }
    let Some((mut said, span)) = timed else {
        // "Today" alone does not say when.
        let (said, span) = days
            .into_iter()
            .find(|(s, _)| s.day.offset != Some(0) || s.day.part.is_some())?;
        return Some((said, vec![span]));
    };
    let mut spans = vec![span];
    if said.length_ms.is_none() && !said.day.names_a_day() {
        // "Remind me tomorrow to call mum at 5". A weekday after the subject is likely part of it ("the party on friday").
        let other = days.into_iter().find(|(s, at)| {
            at.0 < subject_at
                || s.day.offset.is_some()
                || s.day.repeat.is_some()
                || s.day.part.is_some()
        });
        if let Some((more, at)) = other {
            let part = said.day.part.or(more.day.part);
            said.day = Day { part, ..more.day };
            spans.push(at);
        }
    }
    Some((said, spans))
}

/// "At 5 and 7", "on monday and thursday": the times in a row, as they would be said alone, and the words they took up.
pub(crate) fn in_a_row(w: &Words, start: usize, stop: usize) -> Option<(Vec<String>, Span)> {
    for and in start + 1..stop {
        if w.at(and) != "and" {
            continue;
        }
        // "Every monday and thursday" is one time already.
        if (start..and).any(|i| said_at(w, i, false).is_some_and(|(_, end)| end > and)) {
            continue;
        }
        // "Every 30 minutes and ..." is no list, and "in 5 minutes and ..." neither.
        let Some(from) = (start..and).rev().find(|&i| {
            said_at(w, i, false)
                .is_some_and(|(s, end)| end == and && s.length_ms.is_none() && s.window.is_none())
        }) else {
            continue;
        };
        let from = if from > start && w.at(from - 1) == "at" {
            from - 1
        } else {
            from
        };
        let words = |a: usize, b: usize| w.raw[a..b].join(" ");
        let mut items = vec![words(from, and)];
        let mut end = and;
        while w.at(end) == "and" {
            let next = end + 1;
            let number = || {
                let (_, to) = clock(w, next)?;
                let over =
                    to == stop || matches!(w.at(to), "to" | "and" | "every" | "on" | "tomorrow");
                over.then(|| (format!("at {}", words(next, to)), to))
            };
            let time = || {
                let (said, to) = said_at(w, next, false)?;
                (said.length_ms.is_none() && to <= stop).then(|| (words(next, to), to))
            };
            let Some((item, to)) = number().or_else(time) else {
                break;
            };
            items.push(item);
            end = to;
        }
        if items.len() > 1 {
            // "On friday and sunday at 6": the hour is for both.
            let hour = (and + 1..end).find(|&m| {
                said_at(w, m, false)
                    .is_some_and(|(s, to)| to == end && s.hour.is_some() && !s.day.names_a_day())
            });
            let hourless = said_at(w, from, false).is_some_and(|(s, _)| s.hour.is_none());
            if let Some(hour) = hour.filter(|_| hourless) {
                let last = items.len() - 1;
                for item in &mut items[..last] {
                    *item = format!("{item} {}", words(hour, end));
                }
            }
            return Some((items, (from, end)));
        }
    }
    None
}

/// A day on its own, as in "how many days until friday": the next one, or the one in the year that was said.
pub(crate) fn day_of(w: &Words, i: usize, today: Date) -> Option<(Date, usize)> {
    let mut day = Day::default();
    let named = holiday(w, i).map(|((number, month), end)| {
        day.date = Some((number, Some(month)));
        end
    });
    // "The 15th" is a day here, without the "on".
    let plain = || {
        let at = w.any(i, &["the"]).unwrap_or(i);
        Some((day_number(w.at(at), false)?, at + 1))
    };
    let end = match named.or_else(|| day_words(w, i, &mut day)) {
        Some(end) => end,
        None if w.at(i) == "yesterday" => return Some((today.yesterday().ok()?, i + 1)),
        None => {
            let (number, end) = plain()?;
            day.date = Some((number, None));
            end
        }
    };
    if day.repeat.is_some() || day.part.is_some() {
        return None;
    }
    if let Some(offset) = day.offset {
        return Some((days_after(today, offset)?, end));
    }
    if day.weekday.is_some() || day.next_week {
        let wanted = day.weekday.unwrap_or(Weekday::Monday);
        let date = (1..=7).find_map(|n| days_after(today, n).filter(|d| d.weekday() == wanted))?;
        return Some((date, end));
    }
    let (number, month) = day.date?;
    if let Some(month) = month
        && let Some(year) = w
            .at(end)
            .parse::<i16>()
            .ok()
            .filter(|y| (1000..=9999).contains(y))
    {
        return Some((Date::new(year, month, number).ok()?, end + 1));
    }
    let first = today.first_of_month();
    let date = (0..=96i64)
        .filter_map(|n| first.checked_add(jiff::Span::new().months(n)).ok())
        .filter(|d| month.is_none_or(|m| d.month() == m))
        .filter_map(|d| Date::new(d.year(), d.month(), number).ok())
        .find(|d| *d >= today)?;
    Some((date, end))
}

/// A time worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub due_ms: u64,
    pub repeat: Repeat,
    pub guess: Option<Guess>,
}

/// A date and minutes after its midnight (which may run into the next day) as milliseconds.
pub(crate) fn moment(date: Date, minutes: u32, zone: &TimeZone) -> Option<u64> {
    let date = days_after(date, u64::from(minutes / DAY_MIN))?;
    let (h, m) = (minutes % DAY_MIN / 60, minutes % 60);
    let at = ClockTime::new(i8::try_from(h).ok()?, i8::try_from(m).ok()?, 0, 0).ok()?;
    instant(date.to_datetime(at), zone)
}

impl Said {
    pub(crate) fn habit(&self) -> Option<Habit> {
        match self.hour {
            Some(Hour::Around(_, habit)) => Some(habit),
            _ => None,
        }
    }

    /// The minutes after midnight this could mean, the one it must not pass, and whether that is a guess.
    fn minutes(&self, wake: bool, here: &Here) -> Option<(Vec<u32>, Option<u32>, Option<Guess>)> {
        let day = &self.day;
        match &self.hour {
            Some(Hour::Clock(time)) => {
                let on = |h: u32| h * 60 + time.minute;
                if !time.either {
                    return Some((vec![on(time.hour)], None, None));
                }
                let (am, pm) = (time.hour % 12, time.hour % 12 + 12);
                let hours = match day.part {
                    Some(Part::Morning) => vec![am],
                    // "Tonight at 1" is after midnight.
                    Some(Part::Night) if am < 5 => vec![am + 24],
                    Some(_) => vec![pm],
                    None if wake => vec![am],
                    // On another day there is no "sooner": take the hour people usually mean.
                    None if day.offset.unwrap_or(0) > 0
                        || (day.names_a_day() && day.offset != Some(0))
                        || self.length_ms.is_some() =>
                    {
                        vec![if (7..12).contains(&am) { am } else { pm }]
                    }
                    None => vec![am, pm],
                };
                Some((hours.into_iter().map(on).collect(), None, None))
            }
            Some(Hour::Around(side, habit)) => {
                let (at, limit) = around_minutes(*side, *habit, here.habits);
                let guess = here.habits.told(*habit).is_none();
                Some((vec![at], limit, guess.then_some(Guess::Habit(*habit))))
            }
            // Nobody wants to be woken at a time she made up.
            None if wake => None,
            None => {
                let at = match day.part {
                    Some(part) => part.usual(),
                    None if day.names_a_day() && day.offset != Some(0) => Part::Morning.usual(),
                    None => return None,
                };
                Some((vec![at], None, Some(Guess::Hour)))
            }
        }
    }

    /// The next moment this can mean.
    pub(crate) fn resolve(&self, wake: bool, here: &Here) -> Option<Found> {
        let Here { now_ms, zone, .. } = *here;
        let once = |due_ms, guess| Found {
            due_ms,
            repeat: Repeat::Once,
            guess,
        };
        if let (Some(ms), None, None) = (self.length_ms, &self.hour, self.day.part) {
            return Some(once(now_ms.checked_add(ms)?, None));
        }
        let today = local(now_ms, zone)?.date();
        let mut day = self.day.clone();
        if let Some(Repeat::Minutes { every, from, to }) = day.repeat {
            let waking = (
                here.habits.minutes(Habit::Wake),
                here.habits.minutes(Habit::Bed),
            );
            let filled = if to > 0 { (from, to) } else { waking };
            let (from, to) = self.window.unwrap_or(filled);
            let repeat = Repeat::Minutes { every, from, to };
            let due_ms = match &self.hour {
                Some(hour) => {
                    let only = Said {
                        hour: Some(hour.clone()),
                        ..Said::default()
                    };
                    only.resolve(wake, here)?.due_ms
                }
                None => within_day(now_ms + u64::from(every) * 60_000, from, to, zone)?,
            };
            return Some(Found {
                due_ms,
                repeat,
                guess: None,
            });
        }
        // "Every month", without saying which day: this one.
        if day.repeat == Some(MONTHLY) && day.date.is_none() && day.weekday.is_none() {
            day.date = Some((today.day(), None));
        }
        if day.repeat == Some(YEARLY) && day.date.is_none() {
            day.date = Some((today.day(), Some(today.month())));
        }
        if let Some(ms) = self.length_ms {
            // "In two days at 5": only whole days go with a clock time.
            (ms % DAY_MS == 0).then_some(())?;
            day.offset = Some(ms / DAY_MS);
        }
        let (minutes, limit, guess) = self.minutes(wake, here)?;
        let repeat = day.repeat.unwrap_or(Repeat::Once);
        let found = |due_ms| Found {
            due_ms,
            repeat,
            guess,
        };
        let next_on = |date: Date, rolled: bool| {
            // Rolling over to another day: "at 2", said at 3 pm, means 2 pm tomorrow, not the middle of the night.
            let usual = |m: u32| !rolled || minutes.len() == 1 || (7 * 60..19 * 60).contains(&m);
            minutes
                .iter()
                .filter(|&&m| usual(m))
                .filter_map(|&m| moment(date, m, zone))
                .filter(|&at| at > now_ms)
                .min()
        };
        if let Some((number, month)) = day.date {
            // This month or year, or the next one that has such a day.
            let start = today.first_of_month();
            return (0..=48i64)
                .filter_map(|ahead| start.checked_add(jiff::Span::new().months(ahead)).ok())
                .filter(|first| month.is_none_or(|m| first.month() == m))
                .filter_map(|first| {
                    let monthly =
                        matches!(repeat, Repeat::Monthly(_)) || (number, month) == (31, None);
                    if monthly {
                        clamped(first.year(), first.month(), number)
                    } else {
                        Date::new(first.year(), first.month(), number).ok()
                    }
                })
                .filter(|date| *date >= today)
                .find_map(|date| Some((date, next_on(date, false)?)))
                .and_then(|(date, due_ms)| {
                    let repeat = match repeat {
                        MONTHLY => Repeat::Monthly(u8::try_from(number).ok()?),
                        YEARLY => Repeat::Yearly {
                            month: u8::try_from(date.month()).ok()?,
                            day: u8::try_from(date.day()).ok()?,
                        },
                        other => other,
                    };
                    Some(Found {
                        due_ms,
                        repeat,
                        guess,
                    })
                });
        }
        if day.next_week {
            let monday = (1..=7).find_map(|ahead| {
                days_after(today, ahead).filter(|d| d.weekday() == Weekday::Monday)
            })?;
            return next_on(monday, false).map(found);
        }
        // "Before bed", said when that half hour has already begun; "tonight", said at nine.
        if !day.names_a_day() || day.offset == Some(0) {
            for date in [today.yesterday().ok()?, today] {
                let from = moment(date, minutes[0], zone)?;
                if let Some(to) = limit.and_then(|m| moment(date, m, zone))
                    && (from..to).contains(&now_ms)
                {
                    return Some(once(now_ms + (to - now_ms) / 2, guess));
                }
                // The night that began yesterday, for someone up until two.
                if date < today && from > now_ms {
                    return Some(once(from, guess));
                }
            }
            if guess == Some(Guess::Hour)
                && day.offset == Some(0)
                && moment(today, minutes[0], zone)? <= now_ms
            {
                // "This morning", said after noon, cannot be done any more.
                let over = match day.part {
                    Some(Part::Morning) => 12 * 60,
                    Some(Part::Afternoon) => 18 * 60,
                    _ => DAY_MIN,
                };
                if moment(today, over, zone)? <= now_ms + 3_600_000 && over < DAY_MIN {
                    return None;
                }
                return Some(once(now_ms + 3_600_000, guess));
            }
        }
        (0..370u64)
            .take_while(|ahead| *ahead < 15 || day.offset.is_some_and(|o| *ahead <= o))
            .find_map(|ahead| {
                let date = days_after(today, ahead)?;
                let fits = day
                    .offset
                    .is_none_or(|o| ahead >= o && (o == 0 || ahead == o))
                    && day.weekday.is_none_or(|wd| date.weekday() == wd)
                    && !(day.repeat == Some(Repeat::Weekdays) && is_weekend(date))
                    && !matches!(day.repeat, Some(Repeat::Days(on)) if on & day_bit(date.weekday()) == 0);
                fits.then(|| next_on(date, ahead > 0))?
            })
            .map(found)
    }

    /// The same for something already planned: what is not said stays as it was ("make it 6" keeps the day).
    pub fn instead_of(
        &self,
        due_ms: u64,
        repeat: Repeat,
        now_ms: u64,
        zone: &TimeZone,
        habits: &Habits,
    ) -> Option<Found> {
        let here = Here {
            now_ms,
            zone,
            habits,
        };
        if self.length_ms.is_some() {
            return Some(Found {
                repeat,
                ..self.resolve(false, &here)?
            });
        }
        let old = local(due_ms, zone)?;
        let mut said = self.clone();
        let only_day = said.hour.is_none() && said.day.part.is_none();
        if only_day {
            said.hour = Some(Hour::Clock(Clock {
                hour: u32::try_from(old.hour()).ok()?,
                minute: u32::try_from(old.minute()).ok()?,
                either: false,
                plain: true,
            }));
        }
        let keep_day = !said.day.names_a_day();
        if keep_day {
            let dated = matches!(
                repeat,
                Repeat::EveryDays(_) | Repeat::Monthly(_) | Repeat::Yearly { .. }
            );
            if dated {
                said.day.repeat = Some(repeat);
            }
            if dated || repeat == Repeat::Once {
                let date = old.date();
                said.day.date = Some((date.day(), Some(date.month())));
                // Six or eighteen hundred: whichever is nearer to what it was.
                if let Some(Hour::Clock(clock)) = &mut said.hour
                    && clock.either
                    && said.day.part.is_none()
                {
                    let was = i32::from(old.hour()) * 60 + i32::from(old.minute());
                    let (am, pm) = (clock.hour % 12, clock.hour % 12 + 12);
                    let far = |h: u32| (h as i32 * 60 + clock.minute as i32 - was).abs();
                    clock.hour = if far(am) < far(pm) { am } else { pm };
                    clock.either = false;
                }
            } else {
                said.day.repeat = Some(repeat);
                said.day.weekday = (repeat == Repeat::Weekly).then(|| old.date().weekday());
            }
        }
        // "Make it friday" moves a weekly one to another day of the week.
        if repeat == Repeat::Weekly && said.day.weekday.is_some() {
            said.day.repeat = Some(repeat);
        }
        let found = said.resolve(false, &here)?;
        // The day it was for is over by then: the next time the clock says so, not a year on.
        if keep_day && found.due_ms > due_ms.max(now_ms) + 2 * DAY_MS && repeat == Repeat::Once {
            return self.resolve(false, &here);
        }
        Some(found)
    }
}
