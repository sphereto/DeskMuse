//! Clock and calendar arithmetic in the user's time zone.

use jiff::civil::{Date, DateTime, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Repeat {
    Once,
    Daily,
    /// Monday to Friday.
    Weekdays,
    /// The same day of the week.
    Weekly,
    /// Every so many days; 14 is every other week.
    EveryDays(u32),
    /// Several days of the week, one bit each from Monday.
    Days(u8),
    /// The day of the month. A shorter month uses its last day.
    Monthly(u8),
    Yearly {
        month: u8,
        day: u8,
    },
    /// Every so many minutes, between two times of day in minutes after midnight (`to` may run into the night).
    Minutes {
        every: u32,
        from: u32,
        to: u32,
    },
}

pub(crate) fn local(ms: u64, zone: &TimeZone) -> Option<Zoned> {
    let at = Timestamp::from_millisecond(i64::try_from(ms).ok()?).ok()?;
    Some(at.to_zoned(zone.clone()))
}

/// A wall-clock time as milliseconds. A time the clocks skip over (spring forward) counts as an hour later; one that
/// happens twice counts the first time.
pub(crate) fn instant(at: DateTime, zone: &TimeZone) -> Option<u64> {
    let found = zone.to_ambiguous_zoned(at).compatible().ok()?;
    u64::try_from(found.timestamp().as_millisecond()).ok()
}

pub(crate) fn days_after(date: Date, days: u64) -> Option<Date> {
    date.checked_add(i64::try_from(days).ok()?.days()).ok()
}

pub(crate) fn is_weekend(day: Date) -> bool {
    matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday)
}

/// That day of that month, or the month's last day.
pub(crate) fn clamped(year: i16, month: i8, day: i8) -> Option<Date> {
    let first = Date::new(year, month, 1).ok()?;
    Date::new(year, month, day.min(first.days_in_month())).ok()
}

pub(crate) fn day_bit(day: Weekday) -> u8 {
    1 << day.to_monday_zero_offset()
}

/// "1st", "22nd", "15th".
pub(crate) fn ordinal(n: u8) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// "a, b and c".
pub(crate) fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// 1170 is "7:30 PM".
pub(crate) fn minutes_text(minutes: u32) -> String {
    clock_text(u64::from(minutes) * 60_000, &TimeZone::UTC)
}

impl Repeat {
    fn fits(self, day: Date, start: Date) -> bool {
        match self {
            Repeat::Once => false,
            Repeat::Weekdays => !is_weekend(day),
            Repeat::Weekly => day.weekday() == start.weekday(),
            Repeat::Days(days) => days & day_bit(day.weekday()) != 0,
            _ => true,
        }
    }

    /// The first occurrence after `after_ms` of a schedule that includes `from_ms`, at the same wall-clock time.
    pub fn next_after(self, from_ms: u64, after_ms: u64, zone: &TimeZone) -> Option<u64> {
        let from = local(from_ms, zone)?;
        let after = local(after_ms, zone)?;
        let (start, time): (Date, Time) = (from.date(), from.time());
        let later = |day: Date| instant(day.to_datetime(time), zone).filter(|at| *at > after_ms);
        // Begin just before `after_ms`, so a schedule last seen years ago takes a few steps, not thousands.
        let skip_to = start.max(after.date().yesterday().ok()?);
        match self {
            Repeat::Once => None,
            Repeat::EveryDays(every) => {
                let every = u64::from(every.max(1));
                let gone = u64::try_from(start.until(skip_to).ok()?.get_days()).ok()?;
                let first = gone.div_ceil(every) * every;
                (0..4).find_map(|n| later(days_after(start, first + n * every)?))
            }
            Repeat::Monthly(day) => {
                let month = after.date().first_of_month();
                (0..3i64).find_map(|n| {
                    let first = month.checked_add(n.months()).ok()?;
                    later(clamped(
                        first.year(),
                        first.month(),
                        i8::try_from(day).ok()?,
                    )?)
                })
            }
            Repeat::Yearly { month, day } => (0..3).find_map(|n| {
                let (month, day) = (i8::try_from(month).ok()?, i8::try_from(day).ok()?);
                later(clamped(after.year() + n, month, day)?)
            }),
            Repeat::Minutes { every, from, to } => {
                let step = u64::from(every.max(1)) * 60_000;
                let at = if after_ms < from_ms {
                    from_ms
                } else {
                    from_ms + ((after_ms - from_ms) / step + 1) * step
                };
                within_day(at, from, to, zone)
            }
            _ => {
                let mut day = skip_to;
                for _ in 0..16 {
                    if self.fits(day, start)
                        && let Some(at) = later(day)
                    {
                        return Some(at);
                    }
                    day = day.tomorrow().ok()?;
                }
                None
            }
        }
    }

    /// "every day", "every Monday and Thursday", "on the 15th of every month". `due_ms` is one of its times.
    pub fn text(self, due_ms: u64, zone: &TimeZone) -> String {
        const NAMES: [&str; 7] = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ];
        match self {
            Repeat::Once => String::new(),
            Repeat::Daily => "every day".into(),
            Repeat::Weekdays => "every weekday".into(),
            Repeat::Weekly => {
                local(due_ms, zone).map_or_else(String::new, |t| t.strftime("every %A").to_string())
            }
            Repeat::EveryDays(2) => "every other day".into(),
            Repeat::EveryDays(14) => "every other week".into(),
            Repeat::EveryDays(n) if n % 7 == 0 => format!("every {} weeks", n / 7),
            Repeat::EveryDays(n) => format!("every {n} days"),
            Repeat::Days(days) => {
                let on: Vec<String> = (0..7)
                    .filter(|d| days & (1 << d) != 0)
                    .map(|d| NAMES[d].to_string())
                    .collect();
                format!("every {}", listed(&on))
            }
            Repeat::Monthly(31) => "on the last day of every month".into(),
            Repeat::Monthly(day) => format!("on the {} of every month", ordinal(day)),
            Repeat::Yearly { .. } => local(due_ms, zone).map_or_else(String::new, |t| {
                t.strftime("every year on %-d %B").to_string()
            }),
            Repeat::Minutes { every, from, to } => {
                let length = match every {
                    60 => "hour".into(),
                    n if n % 60 == 0 => format!("{} hours", n / 60),
                    n => format!("{n} minutes"),
                };
                format!(
                    "every {length} from {} to {}",
                    minutes_text(from),
                    minutes_text(to)
                )
            }
        }
    }
}

/// `at`, or the next time the stretch of day from `from` to `to` begins.
pub(crate) fn within_day(at: u64, from: u32, to: u32, zone: &TimeZone) -> Option<u64> {
    let here = local(at, zone)?;
    let minute = u32::try_from(i32::from(here.hour()) * 60 + i32::from(here.minute())).ok()?;
    if (from..=to).contains(&minute) || minute + 24 * 60 <= to {
        return Some(at);
    }
    let date = if minute < from {
        here.date()
    } else {
        here.date().tomorrow().ok()?
    };
    let time = Time::new(
        i8::try_from(from / 60 % 24).ok()?,
        i8::try_from(from % 60).ok()?,
        0,
        0,
    );
    instant(date.to_datetime(time.ok()?), zone)
}

/// "5:00 PM".
pub fn clock_text(ms: u64, zone: &TimeZone) -> String {
    local(ms, zone).map_or_else(String::new, |t| t.strftime("%-I:%M %p").to_string())
}

/// "today at 5:00 PM", "tomorrow at 9:00 AM", "Friday at 2:00 PM", "on 3 January at 2:00 PM".
pub fn when_text(ms: u64, now_ms: u64, zone: &TimeZone) -> String {
    let (Some(at), Some(now)) = (local(ms, zone), local(now_ms, zone)) else {
        return String::new();
    };
    let days = now
        .date()
        .until(at.date())
        .map_or(0, |span| span.get_days());
    let day = match days {
        0 => "today".to_string(),
        1 => "tomorrow".to_string(),
        -1 => "yesterday".to_string(),
        2..=6 => at.strftime("%A").to_string(),
        _ => at.strftime("on %-d %B").to_string(),
    };
    format!("{day} at {}", clock_text(ms, zone))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use jiff::tz;

    /// Times after `from`, each asked for right after the one before.
    fn three(repeat: Repeat, from: DateTime) -> Vec<String> {
        let zone = TimeZone::fixed(tz::offset(8));
        let mut at = instant(from, &zone).unwrap();
        let start = at;
        (0..3)
            .map(|_| {
                at = repeat.next_after(start, at, &zone).unwrap();
                local(at, &zone)
                    .unwrap()
                    .strftime("%-d %b %H:%M")
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn longer_and_shorter_repeats() {
        let at = |m, d, h| date(2027, m, d).at(h, 0, 0, 0);
        assert_eq!(
            three(Repeat::EveryDays(2), at(1, 30, 9)),
            ["1 Feb 09:00", "3 Feb 09:00", "5 Feb 09:00"]
        );
        // Short months use their last day, and the 31st comes back.
        assert_eq!(
            three(Repeat::Monthly(31), at(1, 31, 9)),
            ["28 Feb 09:00", "31 Mar 09:00", "30 Apr 09:00"]
        );
        // Monday and Thursday; 1 January 2027 is a Friday.
        assert_eq!(
            three(Repeat::Days(0b1001), at(1, 1, 9)),
            ["4 Jan 09:00", "7 Jan 09:00", "11 Jan 09:00"]
        );
        let leap = Repeat::Yearly { month: 2, day: 29 };
        assert_eq!(three(leap, at(2, 28, 9))[0], "29 Feb 09:00");
        let hours = Repeat::Minutes {
            every: 120,
            from: 9 * 60,
            to: 17 * 60,
        };
        assert_eq!(
            three(hours, at(1, 1, 14)),
            ["1 Jan 16:00", "2 Jan 09:00", "2 Jan 10:00"]
        );
        // A PC switched off for a year catches up at once.
        let zone = TimeZone::UTC;
        let day = 24 * 3_600_000;
        assert_eq!(
            Repeat::EveryDays(3).next_after(0, 1_000 * day, &zone),
            Some(1_002 * day)
        );
    }

    #[test]
    fn repeats_keep_the_clock_time_and_skip_the_weekend() {
        let zone = TimeZone::fixed(tz::offset(8));
        // Friday 25 December 2026, 09:00.
        let friday = instant(date(2026, 12, 25).at(9, 0, 0, 0), &zone).unwrap();
        let day = 24 * 3_600_000;
        assert_eq!(Repeat::Once.next_after(friday, friday, &zone), None);
        assert_eq!(
            Repeat::Daily.next_after(friday, friday, &zone),
            Some(friday + day)
        );
        assert_eq!(
            Repeat::Weekdays.next_after(friday, friday, &zone),
            Some(friday + 3 * day)
        );
        assert_eq!(
            Repeat::Weekly.next_after(friday, friday + 400 * day, &zone),
            Some(friday + 406 * day)
        );
        assert_eq!(
            when_text(friday + day, friday, &zone),
            "tomorrow at 9:00 AM"
        );
    }
}
