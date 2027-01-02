//! Talking about timers: "set a pasta timer for 8 minutes", "pause the tea timer", "how long is left on the eggs?".
//! This file works out what was said; `talk` carries it out.

use crate::phrase::{Request, subject};
use crate::times::{Words, count, duration, unit_ms};

/// What a timer without a name is stored as.
pub(crate) const UNNAMED: &str = "Timer";
/// A longer name is more likely a whole sentence that happens to hold the word.
const MOST_WORDS: usize = 5;

/// What to do with a timer. Lengths are in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Left,
    Pause,
    Resume,
    /// From its full length again.
    Restart,
    Extend(u64),
    Shorten(u64),
    Stop,
}

/// Which timers are meant.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Which {
    /// "tea". Empty for "the timer" and "it".
    pub about: String,
    /// "The 10 minute timer".
    pub length_ms: Option<u64>,
    pub all: bool,
    /// The word "timer" was said. Without it, "pause the music" looks just like "pause the eggs".
    pub named: bool,
}

/// Where the message ends, not counting the small words after it.
fn end_of(w: &Words) -> usize {
    let mut end = w.low.len();
    while end > 0 && matches!(w.at(end - 1), "please" | "now" | "again" | "koharu") {
        end -= 1;
    }
    end
}

/// "The tea timer", "my timer for the eggs", "the 10 minute one", "both timers", "it".
fn which(w: &Words, mut i: usize, end: usize, called: &[&str]) -> Option<Which> {
    let mut found = Which::default();
    while i < end
        && matches!(
            w.at(i),
            "all" | "both" | "every" | "of" | "my" | "the" | "that" | "this"
        )
    {
        found.all |= matches!(w.at(i), "all" | "both" | "every");
        i += 1;
    }
    if i + 1 == end && matches!(w.at(i), "it" | "them") {
        found.all |= w.at(i) == "them";
        return Some(found);
    }
    let at = (i..end).find(|&n| called.contains(&w.at(n)));
    let (mut from, mut to) = (i, end);
    if let Some(at) = at {
        found.named = true;
        found.all |= matches!(w.at(at), "timers" | "ones");
        if at + 1 == end {
            to = at;
        } else {
            // A name on both sides is a sentence.
            from = w
                .any(at + 1, &["for", "called", "named", "on"])
                .filter(|_| at == i)?;
        }
    }
    if to - from > MOST_WORDS {
        return None;
    }
    match duration(w, from) {
        Some((ms, next)) if next == to => found.length_ms = Some(ms),
        _ => found.about = subject(w, from, to, &[]),
    }
    Some(found)
}

/// "5 minutes", "5 more minutes", "another minute", "5 minutes more".
fn more(w: &Words, i: usize) -> Option<(u64, usize)> {
    if let Some((n, to)) = count(w, i)
        && w.at(to) == "more"
        && let Some(unit) = unit_ms(w.at(to + 1))
    {
        return Some((u64::from(n) * unit, to + 2));
    }
    if let Some(next) = w.starts(i, "another") {
        return unit_ms(w.at(next))
            .map(|unit| (unit, next + 1))
            .or_else(|| duration(w, next));
    }
    let (ms, to) = duration(w, i)?;
    Some((ms, w.starts(to, "more").unwrap_or(to)))
}

/// What is asked of the timers, sure or not (see [`Which::named`]).
pub(crate) fn parse(w: &Words, i: usize) -> Option<(Act, Which)> {
    const TIMER: [&str; 3] = ["timer", "timers", "countdown"];
    let end = end_of(w);
    let target = |from: usize, to: usize| which(w, from, to, &TIMER);
    let only_named = |found: Option<Which>| found.filter(|which| which.named);
    // Nothing after the verb: "pause" alone is about the music.
    let after = |from: usize| if from < end { target(from, end) } else { None };
    let it = Which::default();

    if let Some(next) = w.any(
        i,
        &[
            "how long is left",
            "how long left",
            "how long do i have left",
            "how much time is left",
            "how much time left",
            "how much time do i have left",
            "how many minutes are left",
            "how many minutes left",
            "how much longer",
            "time left",
            "whats left",
        ],
    ) {
        if next >= end {
            let named = w.at(next - 1) == "left" && w.at(i) != "whats";
            return Some((Act::Left, Which { named, ..it }));
        }
        let next = w.any(next, &["on", "for", "in", "until", "till"])?;
        return Some((Act::Left, after(next)?));
    }
    // "How long until the tea timer ends?", "when does my timer go off?"
    const ENDS: [&str; 11] = [
        "ends", "end", "goes off", "go off", "is done", "done", "is up", "up", "rings", "ring",
        "finish",
    ];
    let ending = (ENDS.iter())
        .find_map(|tail| {
            let at = end.checked_sub(tail.split(' ').count())?;
            (w.starts(at, tail) == Some(end)).then_some(at)
        })
        .unwrap_or(end);
    if let Some(next) = w.any(
        i,
        &[
            "how long until",
            "how long till",
            "how long on",
            "how long for",
            "how long does",
            "how long has",
            "when does",
            "when do",
            "when will",
            "when is",
            "check on",
            "check",
            "hows",
            "how is",
        ],
    ) && let Some(found) = only_named(target(next, ending))
    {
        return Some((Act::Left, found));
    }

    if let Some(next) = w.any(i, &["pause", "hold", "freeze"]) {
        return Some((Act::Pause, after(next)?));
    }
    if let Some(next) = w.any(i, &["restart", "reset", "start over"]) {
        return Some((Act::Restart, after(next)?));
    }
    if let Some(next) = w.any(i, &["resume", "unpause", "continue", "carry on with"]) {
        return Some((Act::Resume, after(next)?));
    }
    // "Start a timer" is a new one.
    if let Some(next) = w.any(i, &["start", "run"])
        && !matches!(w.at(next), "a" | "an" | "another")
    {
        return Some((Act::Resume, only_named(after(next))?));
    }

    if let Some(next) = w.any(i, &["add", "put", "give me"])
        && let Some((ms, to)) = more(w, next)
    {
        if to >= end {
            // "Give me 5 more minutes" is an answer to something ringing first.
            return (w.at(i) != "put").then_some((Act::Extend(ms), it));
        }
        return Some((Act::Extend(ms), after(w.any(to, &["to", "on", "for"])?)?));
    }
    // "5 more minutes on the eggs".
    if let Some((ms, to)) = more(w, i).filter(|(_, to)| {
        *to > i
            && w.low[i..*to]
                .iter()
                .any(|word| word == "more" || word == "another")
    }) {
        if to >= end {
            return Some((Act::Extend(ms), it));
        }
        return Some((Act::Extend(ms), after(w.any(to, &["on", "for", "to"])?)?));
    }
    for (verbs, longer) in [
        (&["give", "extend", "lengthen"][..], true),
        (&["shorten"][..], false),
    ] {
        let Some(next) = w.any(i, verbs) else {
            continue;
        };
        let (at, ms) = (next + 1..end).find_map(|at| {
            let start = w.starts(at, "by").unwrap_or(at);
            more(w, start)
                .filter(|(_, to)| *to == end)
                .map(|(ms, _)| (at, ms))
        })?;
        let act = if longer {
            Act::Extend(ms)
        } else {
            Act::Shorten(ms)
        };
        return Some((act, target(next, at)?));
    }
    if let Some(next) = w.any(i, &["take", "subtract", "remove"])
        && let Some((ms, to)) = duration(w, next)
    {
        let to = w.any(to, &["off of", "off", "from"])?;
        let found = if to >= end { it } else { after(to)? };
        return Some((Act::Shorten(ms), found));
    }

    if let Some(next) = w.any(i, &["cancel", "stop", "turn off", "end"]) {
        return Some((Act::Stop, after(next)?));
    }
    if let Some(next) = w.any(i, &["delete", "remove", "get rid of", "clear", "forget"]) {
        return Some((Act::Stop, only_named(after(next))?));
    }
    None
}

/// The answer to "Which one?": "tea", "the 10 minute one", "both".
pub(crate) fn which_answer(text: &str) -> Option<Which> {
    let w = Words::new(text);
    let start = w.any(0, &["um", "oh", "just"]).unwrap_or(0);
    which(&w, start, end_of(&w), &["timer", "timers", "one", "ones"])
}

/// The answer to "How long?": "10 minutes", "um, for half an hour".
pub(crate) fn length_answer(text: &str) -> Option<u64> {
    let w = Words::new(text);
    let mut i = 0;
    while let Some(next) = w.any(
        i,
        &[
            "um", "uh", "oh", "maybe", "for", "about", "make it", "lets say",
        ],
    ) {
        i = next;
    }
    duration(&w, i)
        .filter(|(_, to)| *to == end_of(&w))
        .map(|(ms, _)| ms)
}

/// A new timer: "set a 5 minute tea timer", "start a pasta timer for 8 minutes", "timer for the eggs, 10 minutes".
pub(crate) fn set(w: &Words, i: usize, now_ms: u64) -> Option<Request> {
    let asked = w.any(i, &["set", "start", "make", "create"]);
    let end = end_of(w);
    let mut start = asked.unwrap_or(i);
    let new = |text: String, ms: u64| {
        Some(Request::Timer {
            text: if text.is_empty() {
                UNNAMED.into()
            } else {
                text
            },
            due_ms: now_ms.checked_add(ms)?,
        })
    };
    // "An hour timer" needs its article, "a 5 minute timer" must lose it.
    let length = duration(w, start).or_else(|| {
        duration(w, start + 1)
            .filter(|_| matches!(w.at(start), "a" | "an" | "my" | "the" | "another"))
    });
    while matches!(w.at(start), "a" | "an" | "my" | "the" | "another" | "new") {
        start += 1;
    }
    let at = (start..end).find(|&n| w.at(n) == "timer")?;
    if let Some((ms, to)) = length.filter(|(_, to)| *to <= at) {
        if at - to > MOST_WORDS {
            return None;
        }
        let before = subject(w, to, at, &[]);
        let name = if before.is_empty() {
            subject(w, at + 1, end, &[])
        } else {
            before
        };
        return new(name, ms);
    }
    let before = subject(w, start, at, &[]);
    // "Is the timer for 10 minutes?" sets nothing.
    if !before.is_empty() && (asked.is_none() || at - start > MOST_WORDS) {
        return None;
    }
    let after = w.any(at + 1, &["for", "of", "to"]).unwrap_or(at + 1);
    if let Some((ms, to)) = duration(w, after) {
        let rest = subject(w, to, end, &[]);
        if before.is_empty() || rest.is_empty() {
            return new(if before.is_empty() { rest } else { before }, ms);
        }
        return None;
    }
    if before.is_empty()
        && let Some((to, ms)) = (after + 1..end).find_map(|n| {
            let from = w.any(n, &["for", "in"]).unwrap_or(n);
            duration(w, from)
                .filter(|(_, to)| *to == end)
                .map(|(ms, _)| (n, ms))
        })
    {
        let from = w.any(after, &["called", "named"]).unwrap_or(after);
        return new(subject(w, from, to, &[]), ms);
    }
    // A new one without a length. "Start the tea timer" is about one there is.
    let fresh = match asked {
        Some(next) => w.at(i) != "start" || matches!(w.at(next), "a" | "an" | "another"),
        None => at == i,
    };
    let name = if before.is_empty() {
        subject(
            w,
            w.any(after, &["called", "named"]).unwrap_or(after),
            end,
            &[],
        )
    } else {
        before
    };
    (fresh && name.split(' ').count() <= MOST_WORDS).then_some(Request::AskLength(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> String {
        let Some((act, which)) = parse(&Words::new(text), 0) else {
            return "-".into();
        };
        let mut line = format!("{act:?}");
        if which.all {
            line += " all";
        }
        if let Some(ms) = which.length_ms {
            line += &format!(" {}m", ms / 60_000);
        }
        if !which.about.is_empty() {
            line += &format!(" {}", which.about);
        }
        line + if which.named { "" } else { "?" }
    }

    #[test]
    fn what_is_asked_of_which_timer() {
        for (text, want) in [
            ("How long is left?", "Left"),
            ("how long is left on the tea timer", "Left tea"),
            ("how much time is left on the eggs?", "Left eggs?"),
            ("how long until my pasta timer goes off?", "Left pasta"),
            ("when does the timer end", "Left"),
            ("check the timers", "Left all"),
            ("how long is left of the film", "-"),
            ("how long until christmas", "-"),
            ("when is dinner", "-"),
            ("pause the timer", "Pause"),
            ("Pause my timer for the eggs, please.", "Pause the eggs"),
            ("pause the 10-minute timer", "Pause 10m"),
            ("pause both timers", "Pause all"),
            ("pause it", "Pause?"),
            ("pause the music", "Pause music?"),
            ("pause", "-"),
            ("resume all my timers", "Resume all"),
            ("start the timer again", "Resume"),
            ("start the music", "-"),
            ("restart the tea timer", "Restart tea"),
            ("add 5 minutes to the tea timer", "Extend(300000) tea"),
            ("add five more minutes", "Extend(300000)?"),
            ("add another minute to it", "Extend(60000)?"),
            (
                "give the pasta timer 2 more minutes",
                "Extend(120000) pasta",
            ),
            ("5 more minutes on the eggs", "Extend(300000) eggs?"),
            ("extend the timer by half an hour", "Extend(1800000)"),
            ("take 2 minutes off the timer", "Shorten(120000)"),
            ("add milk to my list", "-"),
            ("stop the tea timer", "Stop tea"),
            ("cancel all timers", "Stop all"),
            ("cancel the eggs", "Stop eggs?"),
            ("forget the eggs", "-"),
            ("i paused the timer", "-"),
        ] {
            assert_eq!(said(text), want, "{text}");
        }
    }

    #[test]
    fn new_timers_with_a_name_anywhere() {
        let new = |text: &str| match set(&Words::new(text), 0, 0) {
            Some(Request::Timer { text, due_ms }) => format!("{text} {}", due_ms / 1000),
            Some(Request::AskLength(name)) => format!("{name}?"),
            _ => "-".into(),
        };
        for (text, want) in [
            ("set a tea timer for 5 minutes", "tea 300"),
            ("set a 5 minute tea timer", "tea 300"),
            ("Set a 10-minute timer for the pasta.", "the pasta 600"),
            ("set the timer for 10 minutes", "Timer 600"),
            ("set an hour timer", "Timer 3600"),
            ("10 minute timer", "Timer 600"),
            ("start another timer for 90 seconds", "Timer 90"),
            ("set a timer called laundry for 40 minutes", "laundry 2400"),
            ("set a timer for the eggs for 7 minutes", "the eggs 420"),
            ("timer for the eggs 7 minutes", "the eggs 420"),
            ("set a pasta timer", "pasta?"),
            ("set a timer for the eggs", "the eggs?"),
            ("set a timer", "?"),
            ("timer", "?"),
            ("start the tea timer", "-"),
            ("is the timer for 10 minutes", "-"),
            ("my timer is broken", "-"),
        ] {
            assert_eq!(new(text), want, "{text}");
        }
        assert_eq!(
            length_answer("um, for half an hour please"),
            Some(1_800_000)
        );
        assert_eq!(length_answer("5 minutes is too long"), None);
        assert_eq!(
            which_answer("the 10 minute one").unwrap().length_ms,
            Some(600_000)
        );
        assert!(which_answer("both of them").unwrap().all);
    }
}
