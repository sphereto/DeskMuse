//! Plain requests, understood without any AI: "remind me at 5 to call mom", "don't let me forget the bins after dinner",
//! "set a timer for 10 minutes", "add milk to my list". The rules are deliberately narrow: anything they do not clearly
//! match is ordinary talk. What a time means is worked out in `times`.

use crate::times::{
    Found, Guess, Habit, Habits, Here, Said, Words, clock, count, duration, find, in_a_row, number,
    said_at, unit_ms,
};
use crate::when::Repeat;
use jiff::tz::TimeZone;

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Remind {
        text: String,
        due_ms: u64,
        repeat: Repeat,
        /// "Wake me up", "set an alarm".
        alarm: bool,
        /// What the time was worked out from, if it was not said outright.
        guess: Option<Guess>,
    },
    /// The same thing at several times: each a `Remind`.
    Many(Vec<Request>),
    Timer {
        text: String,
        due_ms: u64,
    },
    Todo(String),
    /// Asked for a reminder or an alarm without a time she could make out.
    AskWhen {
        text: String,
        alarm: bool,
    },
    /// Asked for a reminder at this time, without saying what about.
    AskWhat(Found),
    /// Something else is missing: what to ask or say.
    Unclear(&'static str),
    /// "Remember that my passport is in the blue drawer".
    Note(String),
    /// "Where is my passport?": only an answer if there is a note with these words.
    Recall(String),
    /// "Forget what I said about my passport".
    DropNote(String),
    ShowNotes,
    Show,
    /// How long the running timers have to go.
    TimeLeft,
    Undo,
    /// "Make it 6": the last thing planned, at another time.
    Move(Said),
    /// "Push it back 10 minutes".
    Later(u64),
    /// "Cancel the reminder about the dentist".
    Cancel(Wanted),
    /// "I usually have dinner at 8", in minutes after midnight.
    Tell(Habit, u32),
    /// Only meaningful while something is ringing.
    Done,
    Snooze(u32),
    /// "Remind me again after dinner".
    Again(Option<Found>),
}

/// Which planned thing is meant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// Empty for "cancel my timer".
    pub about: String,
    pub kind: Option<crate::Kind>,
}

pub const ASK_WHEN: &str = "When should I remind you? Try \u{201c}in 10 minutes\u{201d}, \u{201c}at 5pm\u{201d} or \u{201c}after dinner\u{201d}.";
pub const ASK_WHEN_ALARM: &str = "When should I wake you? Try \u{201c}at 7\u{201d}.";
pub const ASK_WHAT: &str = "What should I remind you about?";
pub(crate) const DEFAULT_SNOOZE: u32 = 10;

/// Words that say nothing about what the reminder is for, at its start and its end.
const LEADING: [&str; 22] = [
    "to",
    "that",
    "about",
    "for",
    "please",
    "later",
    "again",
    "and",
    "then",
    "i have to",
    "i need to",
    "i should",
    "i must",
    "ive got to",
    "i gotta",
    "i have a",
    "i have an",
    "ive got a",
    "ive got an",
    "i dont forget to",
    "not to forget to",
    "of",
];
const TRAILING: [&str; 10] = [
    "please",
    "later today",
    "later",
    "sometime",
    "some time",
    "at some point",
    "soon",
    "koharu",
    "ok",
    "okay",
];

/// The words from `start` to `stop` outside `skip`, as the subject of the reminder.
fn subject(w: &Words, start: usize, stop: usize, skip: &[(usize, usize)]) -> String {
    let kept: Vec<&str> = (start..stop.min(w.raw.len()))
        .filter(|&i| !skip.iter().any(|s| (s.0..s.1).contains(&i)))
        .map(|i| w.raw[i])
        .collect();
    let text = kept.join(" ");
    let words = Words::new(&text);
    let (mut from, mut to) = (0, words.raw.len());
    while let Some(next) = words.any(from, &LEADING).filter(|&next| next <= to) {
        from = next;
    }
    while let Some(next) = TRAILING.iter().find_map(|tail| {
        let at = to.checked_sub(tail.split(' ').count())?;
        (at >= from && words.starts(at, tail) == Some(to)).then_some(at)
    }) {
        to = next;
    }
    words.raw[from..to]
        .join(" ")
        .trim_start_matches([',', '-', ':', ' '])
        .trim_end_matches(['.', '!', ',', '?', ' '])
        .to_string()
}

const POLITE: [&str; 20] = [
    "please",
    "hey",
    "hi",
    "ok",
    "okay",
    "koharu",
    "oh",
    "um",
    "uh",
    "so",
    "and",
    "also",
    "can you",
    "could you",
    "will you",
    "would you",
    "i need you to",
    "i want you to",
    "id like you to",
    "just",
];
const REMIND: [&str; 25] = [
    "dont forget to remind me",
    "remind me",
    "set a reminder",
    "set me a reminder",
    "set reminder",
    "add a reminder",
    "create a reminder",
    "make a reminder",
    "give me a reminder",
    "i need a reminder",
    "i want a reminder",
    "dont let me forget",
    "make sure i dont forget",
    "make sure i remember",
    "help me remember",
    "nudge me",
    "ping me",
    "poke me",
    "alert me",
    "i have to remember to",
    "remember to",
    "i need to remember to",
    "i must remember to",
    "i must not forget to",
    "i cant forget to",
];
const WAKE: [&str; 5] = [
    "wake me up",
    "wake me",
    "set an alarm",
    "set alarm",
    "set my alarm",
];

fn skip_polite(w: &Words, mut i: usize) -> usize {
    while let Some(next) = w.any(i, &POLITE) {
        i = next;
    }
    i
}

/// A time and nothing else, with the small words people put around it: "maybe at 5?", "um, after dinner please".
fn only_time(w: &Words, start: usize, alone: bool) -> Option<Said> {
    let mut i = start;
    while let Some(next) = w.any(
        i,
        &[
            "um",
            "uh",
            "oh",
            "maybe",
            "say",
            "lets say",
            "how about",
            "probably",
            "i think",
            "ok",
            "okay",
            "please",
            "remind me",
            "its",
        ],
    ) {
        i = next;
    }
    let (said, mut end) = said_at(w, i, alone)?;
    while let Some(next) = w.any(
        end,
        &[
            "or so", "please", "maybe", "then", "is fine", "is good", "works", "thanks", "koharu",
            "instead",
        ],
    ) {
        end = next;
    }
    (end == w.low.len()).then_some(said)
}

/// The answer to "When should I remind you?".
pub fn when_answer(
    text: &str,
    alarm: bool,
    now_ms: u64,
    zone: &TimeZone,
    habits: &Habits,
) -> Option<Found> {
    let here = Here {
        now_ms,
        zone,
        habits,
    };
    only_time(&Words::new(text), 0, true)?.resolve(alarm, &here)
}

/// The answer to "What should I remind you about?".
pub fn what_answer(text: &str) -> String {
    let w = Words::new(text);
    let start = skip_polite(&w, 0);
    subject(&w, start, w.raw.len(), &[])
}

/// Whether the time in this message was worked out from that habit.
pub(crate) fn uses_habit(text: &str, habit: Habit) -> bool {
    let w = Words::new(text);
    find(&w, 0, w.low.len()).is_some_and(|(said, _)| said.habit() == Some(habit))
}

/// "No", "never mind": the question is dropped.
pub fn never_mind(text: &str) -> bool {
    let w = Words::new(text);
    let i = skip_polite(&w, 0);
    [
        "no",
        "nothing",
        "never mind",
        "nevermind",
        "forget it",
        "forget about it",
        "cancel",
        "cancel that",
        "no thanks",
        "nah",
        "dont",
    ]
    .iter()
    .any(|p| w.starts(i, p) == Some(w.low.len()))
}

/// "I usually have dinner at 8", "my bedtime is normally 11".
fn habit(w: &Words, i: usize) -> Option<(Habit, u32)> {
    const USUALLY: [&str; 6] = [
        "usually",
        "normally",
        "always",
        "typically",
        "mostly",
        "generally",
    ];
    const NAMES: [(Habit, &[&str]); 8] = [
        (
            Habit::Breakfast,
            &["have breakfast", "eat breakfast", "breakfast"],
        ),
        (
            Habit::Lunch,
            &["have lunch", "eat lunch", "lunch break", "lunch"],
        ),
        (
            Habit::Dinner,
            &[
                "have dinner",
                "eat dinner",
                "have supper",
                "eat supper",
                "dinner",
                "supper",
            ],
        ),
        (
            Habit::WorkStart,
            &["start work", "start working", "go to work", "work starts"],
        ),
        (
            Habit::WorkEnd,
            &[
                "finish work",
                "finish working",
                "get off work",
                "stop working",
                "work ends",
                "work finishes",
            ],
        ),
        (
            Habit::SchoolEnd,
            &[
                "finish school",
                "school ends",
                "school finishes",
                "get out of school",
            ],
        ),
        (
            Habit::Bed,
            &["go to bed", "go to sleep", "sleep", "bedtime"],
        ),
        (Habit::Wake, &["wake up", "get up"]),
    ];
    // Without "usually" this may be about one evening only.
    let low: Vec<&str> = (i..w.low.len()).map(|n| w.at(n)).collect();
    low.iter().find(|word| USUALLY.contains(word))?;
    let rest = low
        .iter()
        .filter(|word| !USUALLY.contains(word))
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let w = Words::new(&rest);
    let start = w.any(0, &["i", "my", "we", "our"]).unwrap_or(0);
    let (habit, next) = NAMES
        .iter()
        .find_map(|(habit, names)| Some((*habit, w.any(start, names)?)))?;
    let next = w.any(next, &["is"]).unwrap_or(next);
    let (time, end) = clock(
        &w,
        w.any(next, &["at around", "at about", "at", "around", "about"])
            .unwrap_or(next),
    )?;
    if end != w.low.len() {
        return None;
    }
    let evening = matches!(
        habit,
        Habit::Dinner | Habit::WorkEnd | Habit::SchoolEnd | Habit::Bed | Habit::Lunch
    );
    let hour = match time.hour % 12 {
        h if !time.either => h + time.hour / 12 * 12,
        // Lunch at 11, bed at 12 or 1.
        h if habit == Habit::Lunch && h >= 10 => h,
        h if habit == Habit::Bed && h < 5 => h,
        h if evening => h + 12,
        h => h,
    };
    Some((habit, hour * 60 + time.minute))
}

/// "Cancel the reminder about the dentist", "delete my alarm", "stop reminding me to stretch".
fn cancel(w: &Words, i: usize) -> Option<Wanted> {
    use crate::Kind;
    let stop = w
        .any(w.low.len().saturating_sub(1), &["please"])
        .map_or(w.low.len(), |end| end - 1);
    if let Some(next) = w.any(i, &["stop reminding me", "dont remind me"]) {
        w.any(next, &["to", "about"])?;
        let about = subject(w, next, stop, &[]);
        return (!about.is_empty()).then_some(Wanted {
            about,
            kind: Some(Kind::Reminder),
        });
    }
    let next = w.any(
        i,
        &[
            "cancel",
            "delete",
            "remove",
            "turn off",
            "stop",
            "get rid of",
            "forget",
        ],
    )?;
    let next = w.any(next, &["about"]).unwrap_or(next);
    let named = w.any(next, &["my", "the", "that"]).unwrap_or(next);
    let at = (named..stop).find(|&n| matches!(w.at(n), "reminder" | "timer" | "alarm"))?;
    let kind = match w.at(at) {
        "timer" => Kind::Timer,
        "alarm" => Kind::Alarm,
        _ => Kind::Reminder,
    };
    let (before, after) = (subject(w, named, at, &[]), subject(w, at + 1, stop, &[]));
    // "The dentist reminder" or "the reminder about the dentist", not a whole sentence around it.
    let joined = at + 1 == stop
        || w.any(at + 1, &["to", "about", "for", "at", "that"])
            .is_some();
    if (!before.is_empty() && !after.is_empty()) || !joined || at - named > 5 {
        return None;
    }
    Some(Wanted {
        about: if before.is_empty() { after } else { before },
        kind: Some(kind),
    })
}

/// "Remember that the spare key is under the mat", "where is the spare key?".
fn note(w: &Words, i: usize) -> Option<Request> {
    let all = w.low.len();
    let whole = |phrases: &[&str]| phrases.iter().any(|p| w.starts(i, p) == Some(all));
    if whole(&[
        "my notes",
        "show my notes",
        "what are my notes",
        "read my notes",
        "what did i tell you to remember",
        "what did i ask you to remember",
    ]) {
        return Some(Request::ShowNotes);
    }
    let dropped = w.any(
        i,
        &[
            "forget what i said about",
            "forget what i told you about",
            "forget the note about",
            "delete the note about",
            "remove the note about",
            "delete my note about",
            "forget about",
        ],
    );
    if let Some(next) = dropped.filter(|n| *n < all) {
        return Some(Request::DropNote(subject(w, next, all, &[])));
    }
    let sure = w.any(
        i,
        &[
            "make a note that",
            "make a note of",
            "make a note",
            "take a note that",
            "take a note",
            "note that",
            "note to self",
            "write down that",
            "write down",
        ],
    );
    let told = w.any(i, &["remember that", "dont forget that", "remember"]);
    if let Some(next) = sure.or(told) {
        // "Remember that time we ..." and "remember when" are talk; her own memory takes "my name is" and "I like".
        let talk = [
            "time", "day", "night", "one", "when", "me", "how", "us", "this", "what", "to",
        ];
        let learned = [
            "my name is",
            "call me",
            "i like",
            "i love",
            "i hate",
            "i live",
            "im",
            "i am",
            "i work",
            "my birthday is",
        ];
        if sure.is_none() && (talk.contains(&w.at(next)) || w.any(next, &learned).is_some()) {
            return None;
        }
        // Without "that", it has to say something about something.
        let says = (next..all).any(|n| {
            matches!(
                w.at(n),
                "is" | "are" | "was" | "has" | "in" | "at" | "on" | "under"
            )
        });
        let text = w.raw.get(next..)?.join(" ");
        let text = text.trim_matches([':', '-', ',', '.', ' ']).to_string();
        let enough = all - next >= if sure.is_some() { 1 } else { 3 };
        return (enough && (says || sure.is_some())).then_some(Request::Note(text));
    }
    let next = w
        .any(
            i,
            &["do you remember", "remind me", "what did you say about"],
        )
        .unwrap_or(i);
    let asked = w.any(
        next,
        &[
            "where did i put",
            "where did i leave",
            "where did i park",
            "where do i keep",
            "where is",
            "where are",
            "wheres",
            "what is",
            "what are",
            "whats",
            "who is",
            "whos",
            "when is",
            "whens",
            "what did i say about",
            "what did i tell you about",
            "what do you know about",
            "do you know where",
        ],
    )?;
    // About the user's own things. "What is love" is talk.
    let own = (next..all).any(|n| matches!(w.at(n), "my" | "our" | "i" | "the"));
    own.then(|| Request::Recall(w.low[asked..].join(" ")))
}

/// "Make it 6", "no, at half past", "push it back ten minutes".
fn change(w: &Words, i: usize) -> Option<Request> {
    if let Some(next) = w.any(
        i,
        &[
            "push it back",
            "push that back",
            "delay it",
            "delay that",
            "move it back",
        ],
    ) {
        let (ms, end) = duration(w, w.any(next, &["by", "for"]).unwrap_or(next))?;
        return (end == w.low.len()).then_some(Request::Later(ms));
    }
    let asked = w.any(
        i,
        &[
            "actually make it",
            "no make it",
            "make it",
            "make that",
            "change it to",
            "change that to",
            "move it to",
            "move that to",
            "change it",
            "move it",
        ],
    );
    if let Some(next) = asked {
        if let Some((ms, end)) = duration(w, next)
            && w.starts(end, "later") == Some(w.low.len())
        {
            return Some(Request::Later(ms));
        }
        return only_time(w, next, true).map(Request::Move);
    }
    // A correction has to say "at": "no, 5" could be about anything.
    let next = w.any(
        i,
        &[
            "no wait",
            "wait no",
            "no i meant",
            "no i mean",
            "i meant",
            "i mean",
            "no",
            "actually",
            "sorry",
        ],
    )?;
    only_time(w, next, false).map(Request::Move)
}

/// What the message asks for, or `None` if it is ordinary talk.
pub fn parse(text: &str, now_ms: u64, zone: &TimeZone) -> Option<Request> {
    parse_for(text, now_ms, zone, &Habits::default())
}

/// The same, for someone whose habits she knows.
pub fn parse_for(text: &str, now_ms: u64, zone: &TimeZone, habits: &Habits) -> Option<Request> {
    let found = parse_exactly(text, now_ms, zone, habits);
    // A time she could not read may only be misspelled.
    if matches!(found, None | Some(Request::AskWhen { .. }))
        && let Some(mended) = crate::mend::mend(text)
        && let Some(better) = parse_exactly(&mended, now_ms, zone, habits)
    {
        return Some(better);
    }
    found
}

fn parse_exactly(text: &str, now_ms: u64, zone: &TimeZone, habits: &Habits) -> Option<Request> {
    let here = Here {
        now_ms,
        zone,
        habits,
    };
    let w = Words::new(text);
    // Politeness in front changes nothing.
    let i = skip_polite(&w, 0);
    let whole = |phrases: &[&str]| phrases.iter().any(|p| w.starts(i, p) == Some(w.low.len()));

    if whole(&[
        "done",
        "stop",
        "im done",
        "i did it",
        "did it",
        "dismiss",
        "stop reminding me",
        "im up",
        "i am up",
        "im awake",
        "i am awake",
    ]) {
        return Some(Request::Done);
    }
    // "Five more minutes", as said from under a blanket.
    let start = w.any(i, &["give me"]).unwrap_or(i);
    if let Some((n, next)) = count(&w, start)
        && w.at(next) == "more"
        && let Some(unit) = unit_ms(w.at(next + 1))
        && w.any(next + 2, &["please"]).unwrap_or(next + 2) == w.low.len()
    {
        let minutes = u32::try_from(u64::from(n) * unit / 60_000).unwrap_or(u32::MAX);
        return Some(Request::Snooze(minutes.max(1)));
    }
    if let Some(next) = w.starts(i, "snooze") {
        let minutes = duration(&w, w.any(next, &["for"]).unwrap_or(next))
            .map(|(ms, _)| u32::try_from(ms / 60_000).unwrap_or(u32::MAX))
            .or_else(|| number(w.at(next)));
        return Some(Request::Snooze(minutes.unwrap_or(DEFAULT_SNOOZE)));
    }
    if whole(&[
        "cancel that",
        "undo that",
        "undo",
        "never mind that reminder",
    ]) {
        return Some(Request::Undo);
    }
    if whole(&[
        "what are my reminders",
        "show my reminders",
        "my reminders",
        "whats on my list",
        "what is on my list",
        "show my list",
        "my to do list",
        "show my todo list",
        "whats on my todo list",
        "what do i have to do",
    ]) {
        return Some(Request::Show);
    }

    if whole(&[
        "time left",
        "how long left",
        "how long is left",
        "how much time left",
        "how much time is left",
        "how long is left on the timer",
        "how long left on the timer",
        "how much time is left on the timer",
        "how much time is left on my timer",
        "how long on the timer",
        "check the timer",
    ]) {
        return Some(Request::TimeLeft);
    }

    // To-do list.
    if let Some(next) = w.any(i, &["todo", "to do"])
        && w.raw.get(next - 1).is_some_and(|r| r.ends_with(':'))
    {
        return Some(Request::Todo(subject(&w, next, w.low.len(), &[])));
    }
    if let Some(next) = w.starts(i, "add") {
        for end in next + 1..w.low.len() {
            let tail = w.any(
                end,
                &[
                    "to my list",
                    "to my todo list",
                    "to my to-do list",
                    "to my to do list",
                    "to the list",
                ],
            );
            if tail == Some(w.low.len()) {
                return Some(Request::Todo(subject(&w, next, end, &[])));
            }
        }
    }

    // "Set a 5 minute timer": the length comes first.
    if let Some(next) = w.any(i, &["set a", "set an", "start a", "start an"])
        && let Some((ms, to)) = duration(&w, next)
        && w.at(to) == "timer"
    {
        let name = subject(&w, to + 1, w.low.len(), &[]);
        return Some(Request::Timer {
            text: if name.is_empty() {
                "Timer".into()
            } else {
                name
            },
            due_ms: now_ms + ms,
        });
    }

    // Timers.
    let timer = w.any(
        i,
        &[
            "set a timer for",
            "set timer for",
            "start a timer for",
            "timer for",
            "timer",
        ],
    );
    if let Some(next) = timer {
        return Some(match duration(&w, next) {
            Some((ms, to)) => {
                let name = subject(&w, to, w.low.len(), &[]);
                Request::Timer {
                    text: if name.is_empty() {
                        "Timer".into()
                    } else {
                        name
                    },
                    due_ms: now_ms + ms,
                }
            }
            None => Request::Unclear(
                "How long should the timer be? Try \u{201c}timer 10 minutes\u{201d}.",
            ),
        });
    }

    if let Some((habit, minutes)) = habit(&w, i) {
        return Some(Request::Tell(habit, minutes));
    }
    if let Some(wanted) = cancel(&w, i) {
        return Some(Request::Cancel(wanted));
    }
    if let Some(request) = note(&w, i) {
        return Some(request);
    }
    if let Some(request) = change(&w, i) {
        return Some(request);
    }
    if let Some(many) = many(&w, i, &here) {
        return Some(many);
    }
    remind(&w, i, &here)
}

/// "Remind me at 8, 12 and 6 to take my pills": worked out one time after the other.
fn many(w: &Words, i: usize, here: &Here) -> Option<Request> {
    // Commas in a list of times or days stand for "and".
    let listable = |n: usize| {
        let word = w.at(n);
        word.starts_with(|c: char| c.is_ascii_digit()) || said_at(w, n, false).is_some()
    };
    let mut plain: Vec<&str> = Vec::new();
    for n in i..w.raw.len() {
        plain.push(w.raw[n]);
        if w.raw[n].ends_with(',') && w.at(n + 1) != "and" && listable(n) && listable(n + 1) {
            plain.push("and");
        }
    }
    let text = plain.join(" ");
    let w = Words::new(&text);
    let (items, (from, to)) = in_a_row(&w, 0, w.low.len())?;
    let all: Option<Vec<Request>> = items
        .iter()
        .map(|item| {
            let one = [&w.raw[..from], &[item.as_str()], &w.raw[to..]]
                .concat()
                .join(" ");
            remind(&Words::new(&one), 0, here).filter(|r| matches!(r, Request::Remind { .. }))
        })
        .collect();
    Some(Request::Many(all?))
}

/// Reminders and alarms, in any of these orders: "remind me after dinner to call mum", "after dinner, remind me to call
/// mum", "I have to call mum after dinner, remind me".
fn remind(w: &Words, i: usize, here: &Here) -> Option<Request> {
    let all = w.low.len();
    let opener = |at: usize| {
        let alarm = w.any(at, &WAKE);
        alarm
            .or_else(|| w.any(at, &REMIND))
            .map(|next| (next, alarm.is_some()))
    };
    let (start, stop, alarm, mut said) = if let Some((start, alarm)) = opener(i) {
        (start, all, alarm, None)
    } else if let Some((said, end)) = said_at(w, i, false)
        && let Some((start, alarm)) = opener(skip_polite(w, end))
    {
        (start, all, alarm, Some((said, Vec::new())))
    } else {
        // The request comes last.
        w.any(
            i,
            &[
                "i have to",
                "i need to",
                "i should",
                "i must",
                "ive got to",
                "i gotta",
                "i have",
                "ive got",
            ],
        )?;
        let end = (i..all).find(|&n| {
            w.any(n, &["remind me", "dont let me forget"])
                .is_some_and(|next| skip_polite(w, next) == all)
        })?;
        let mut stop = end;
        while stop > i
            && [
                "can", "could", "will", "would", "you", "please", "so", "and",
            ]
            .contains(&w.at(stop - 1))
        {
            stop -= 1;
        }
        // "I have to say, don't remind me."
        if w.at(end - 1) == "dont" {
            return None;
        }
        (i, stop, false, None)
    };
    if said.is_none() && alarm {
        // "For 7" means "at 7" after "set an alarm".
        said = w
            .any(start, &["for"])
            .and_then(|from| said_at(w, from, true))
            .map(|(said, to)| (said, vec![(start, to)]));
    }
    if said.is_none() {
        said = find(w, start, stop);
    }
    let spans = said.as_ref().map_or(Vec::new(), |(_, spans)| spans.clone());
    let text = subject(w, start, stop, &spans);
    let again = !alarm && w.at(start) == "again"
        || (said.is_none() && w.starts(start, "later") == Some(stop));
    let found = said.and_then(|(said, _)| said.resolve(alarm, here));
    if again && text.is_empty() {
        return Some(Request::Again(found));
    }
    let Some(found) = found else {
        // "Remind me why I do this" is talk, not a request.
        let asks = alarm
            || !spans.is_empty()
            || w.at(start.saturating_sub(1)) == "to"
            || w.any(
                start,
                &[
                    "to", "about", "in", "at", "that", "on", "later", "after", "before",
                    "tomorrow", "every",
                ],
            )
            .is_some()
            || (w.at(start - 1) == "forget" && start < stop)
            || stop < all;
        if !asks {
            return None;
        }
        return Some(Request::AskWhen { text, alarm });
    };
    if text.is_empty() && !alarm {
        return Some(Request::AskWhat(found));
    }
    Some(Request::Remind {
        text: if text.is_empty() {
            "Alarm".into()
        } else {
            text
        },
        due_ms: found.due_ms,
        repeat: found.repeat,
        alarm,
        guess: found.guess,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::when::{instant, when_text};
    use jiff::civil::date;
    use jiff::tz;

    fn zone() -> TimeZone {
        TimeZone::fixed(tz::offset(8))
    }

    /// Wednesday 23 December 2026, 15:00.
    fn now() -> u64 {
        instant(date(2026, 12, 23).at(15, 0, 0, 0), &zone()).unwrap()
    }

    /// "call mom | today at 5:00 PM | Once"
    fn remind(text: &str) -> String {
        match parse(text, now(), &zone()) {
            Some(Request::Remind {
                text,
                due_ms,
                repeat,
                ..
            }) => format!(
                "{text} | {} | {repeat:?}",
                when_text(due_ms, now(), &zone())
            ),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn reminders_in_many_wordings() {
        for (said, meant) in [
            (
                "remind me at 5 to call mom",
                "call mom | today at 5:00 PM | Once",
            ),
            (
                "Remind me to call Mom at 5pm.",
                "call Mom | today at 5:00 PM | Once",
            ),
            (
                "remind me in 10 minutes to stretch",
                "stretch | today at 3:10 PM | Once",
            ),
            (
                "can you remind me to stretch in half an hour?",
                "stretch | today at 3:30 PM | Once",
            ),
            (
                "remind me tomorrow at 9 to email Ana",
                "email Ana | tomorrow at 9:00 AM | Once",
            ),
            ("remind me at 2 to eat", "eat | tomorrow at 2:00 PM | Once"),
            (
                "remind me to sleep tonight at 11",
                "sleep | today at 11:00 PM | Once",
            ),
            (
                "remind me every day at 8:30am to drink water",
                "drink water | tomorrow at 8:30 AM | Daily",
            ),
            (
                "remind me every weekday at 17:45 to log off",
                "log off | today at 5:45 PM | Weekdays",
            ),
            (
                "remind me on friday at noon about the party",
                "the party | Friday at 12:00 PM | Once",
            ),
            (
                "remind me every monday at 10 a.m. to plan",
                "plan | Monday at 10:00 AM | Weekly",
            ),
            (
                "remind me at 3pm to stand",
                "stand | tomorrow at 3:00 PM | Once",
            ),
            ("wake me up at 7", "Alarm | tomorrow at 7:00 AM | Once"),
            (
                "set an alarm for 6:15",
                "Alarm | tomorrow at 6:15 AM | Once",
            ),
        ] {
            assert_eq!(remind(said), meant, "{said}");
        }
    }

    /// Said on Wednesday at 15:00. "~" marks a time she had to guess.
    #[test]
    fn in_your_own_words() {
        for (said, meant) in [
            (
                "remind me to call mum after dinner",
                "call mum | today at 8:00 PM ~",
            ),
            (
                "after dinner, remind me to call mum",
                "call mum | today at 8:00 PM ~",
            ),
            (
                "Koharu, don't let me forget the bins before bed",
                "the bins | today at 10:00 PM ~",
            ),
            (
                "remind me when I wake up to take my pills",
                "take my pills | tomorrow at 7:10 AM ~",
            ),
            (
                "remind me to buy milk after work tomorrow",
                "buy milk | tomorrow at 5:00 PM ~",
            ),
            (
                "remind me before lunch to email Ana",
                "email Ana | tomorrow at 11:30 AM ~",
            ),
            (
                "I have to call mum at 5, remind me",
                "call mum | today at 5:00 PM",
            ),
            (
                "make sure I don't forget to text Sam tonight",
                "text Sam | today at 8:00 PM ~",
            ),
            (
                "set a reminder for 5pm to text Sam",
                "text Sam | today at 5:00 PM",
            ),
            (
                "remind me to stretch in a few minutes",
                "stretch | today at 3:05 PM",
            ),
            (
                "remind me in an hour and a half to check the oven",
                "check the oven | today at 4:30 PM",
            ),
            (
                "remind me to take the bread out in 10",
                "take the bread out | today at 3:10 PM",
            ),
            ("remind me at quarter to 6 to go", "go | today at 5:45 PM"),
            (
                "remind me at quarter to 1 to go",
                "go | tomorrow at 12:45 PM",
            ),
            ("wake me up at half 7", "Alarm | tomorrow at 7:30 AM"),
            ("set an alarm for 7 tomorrow", "Alarm | tomorrow at 7:00 AM"),
            (
                "remind me to pay rent tomorrow",
                "pay rent | tomorrow at 9:00 AM ~",
            ),
            (
                "remind me to pay rent on the 15th",
                "pay rent | on 15 January at 9:00 AM ~",
            ),
            (
                "remind me on march 3rd at 10am to pay rent",
                "pay rent | on 3 March at 10:00 AM",
            ),
            (
                "remind me to celebrate on 29 february",
                "celebrate | on 29 February at 9:00 AM ~",
            ),
            (
                "remind me next week to book the dentist",
                "book the dentist | Monday at 9:00 AM ~",
            ),
            (
                "remind me this weekend to clean",
                "clean | Saturday at 9:00 AM ~",
            ),
            (
                "remind me in 2 days at 5pm to water the plants",
                "water the plants | Friday at 5:00 PM",
            ),
            // A time that belongs to the thing, not to the reminder.
            (
                "remind me about the 3 o'clock meeting at 4",
                "the 3 o'clock meeting | today at 4:00 PM",
            ),
            (
                "remind me to plan friday dinner at 4",
                "plan friday dinner | today at 4:00 PM",
            ),
            (
                "remind me to cook dinner at 6",
                "cook dinner | today at 6:00 PM",
            ),
            (
                "remind me to read for 20 minutes at 9pm",
                "read for 20 minutes | today at 9:00 PM",
            ),
        ] {
            let got = match parse(said, now(), &zone()) {
                Some(Request::Remind {
                    text,
                    due_ms,
                    guess,
                    ..
                }) => {
                    let mark = if guess.is_some() { " ~" } else { "" };
                    format!("{text} | {}{mark}", when_text(due_ms, now(), &zone()))
                }
                other => format!("{other:?}"),
            };
            assert_eq!(got, meant, "{said}");
        }
    }

    #[test]
    fn typing_mistakes() {
        assert_eq!(
            remind("remnd me tommorow at 9 to call Ana"),
            "call Ana | tomorrow at 9:00 AM | Once"
        );
        assert_eq!(
            remind("remind me to call Ana tmrw"),
            "call Ana | tomorrow at 9:00 AM | Once"
        );
        assert_eq!(
            remind("remember to call Ana at 5"),
            "call Ana | today at 5:00 PM | Once"
        );
    }

    #[test]
    fn repeats_of_every_kind() {
        for (said, meant) in [
            (
                "remind me every month to pay rent",
                "pay rent | on the 23rd of every month | 23 Jan 09:00",
            ),
            (
                "remind me to pay rent on the 1st of every month",
                "pay rent | on the 1st of every month | 1 Jan 09:00",
            ),
            (
                "remind me to pay rent every month on the 1st at noon",
                "pay rent | on the 1st of every month | 1 Jan 12:00",
            ),
            (
                "remind me on the first of every month to pay rent",
                "pay rent | on the 1st of every month | 1 Jan 09:00",
            ),
            (
                "remind me on the last day of every month at 5pm to send invoices",
                "send invoices | on the last day of every month | 31 Dec 17:00",
            ),
            (
                "remind me every 15th to pay rent",
                "pay rent | on the 15th of every month | 15 Jan 09:00",
            ),
            (
                "remind me every year on march 3rd to buy a cake",
                "buy a cake | every year on 3 March | 3 Mar 09:00",
            ),
            (
                "remind me to walk the dog every other day at 6",
                "walk the dog | every other day | 23 Dec 18:00",
            ),
            (
                "remind me every 3 days to water the plants",
                "water the plants | every 3 days | 24 Dec 09:00",
            ),
            (
                "remind me every other friday at 5 to do the laundry",
                "do the laundry | every other week | 25 Dec 17:00",
            ),
            (
                "remind me every two weeks to vacuum",
                "vacuum | every other week | 24 Dec 09:00",
            ),
            (
                "remind me every monday and thursday at 6 to train",
                "train | every Monday and Thursday | 24 Dec 18:00",
            ),
            (
                "remind me on mondays, wednesdays and fridays at 7am to run",
                "run | every Monday, Wednesday and Friday | 25 Dec 07:00",
            ),
            (
                "remind me every weekend to call Jo",
                "call Jo | every Saturday and Sunday | 26 Dec 09:00",
            ),
            (
                "remind me every 30 minutes to drink water",
                "drink water | every 30 minutes from 7:00 AM to 10:30 PM | 23 Dec 15:30",
            ),
            (
                "remind me every hour from 9 to 5 to stretch",
                "stretch | every hour from 9:00 AM to 5:00 PM | 23 Dec 16:00",
            ),
            (
                "remind me to drink water every 2 hours",
                "drink water | every 2 hours from 7:00 AM to 10:30 PM | 23 Dec 17:00",
            ),
            (
                "remind me on christmas to call Jo",
                "call Jo |  | 25 Dec 09:00",
            ),
            (
                "remind me to buy a gift before christmas",
                "buy a gift |  | 24 Dec 09:00",
            ),
            (
                "remind me before friday to call Jo",
                "call Jo |  | 24 Dec 09:00",
            ),
        ] {
            let got = match parse(said, now(), &zone()) {
                Some(Request::Remind {
                    text,
                    due_ms,
                    repeat,
                    ..
                }) => {
                    let when = crate::when::local(due_ms, &zone()).unwrap();
                    let when = when.strftime("%-d %b %H:%M");
                    format!("{text} | {} | {when}", repeat.text(due_ms, &zone()))
                }
                other => format!("{other:?}"),
            };
            assert_eq!(got, meant, "{said}");
        }
    }

    #[test]
    fn several_times_at_once() {
        for (said, text, times) in [
            (
                "remind me at 5 and 7 to take pills",
                "take pills",
                "today at 5:00 PM, today at 7:00 PM",
            ),
            (
                "remind me to take pills at 8am, 12 and 6pm",
                "take pills",
                "tomorrow at 8:00 AM, tomorrow at 12:00 PM, today at 6:00 PM",
            ),
            (
                "remind me every day at 9am and 9pm to take pills",
                "take pills",
                "tomorrow at 9:00 AM, today at 9:00 PM",
            ),
            (
                "remind me on friday and sunday at 6 to call",
                "call",
                "Friday at 6:00 PM, Sunday at 6:00 PM",
            ),
        ] {
            let Some(Request::Many(all)) = parse(said, now(), &zone()) else {
                panic!("{said}: {:?}", parse(said, now(), &zone()));
            };
            let got: Vec<String> = all
                .iter()
                .map(|r| match r {
                    Request::Remind {
                        text: t, due_ms, ..
                    } if t == text => when_text(*due_ms, now(), &zone()),
                    other => format!("{other:?}"),
                })
                .collect();
            assert_eq!(got.join(", "), times, "{said}");
        }
        // One time, and an "and" that belongs to the thing itself.
        for said in [
            "remind me to buy eggs and milk at 5",
            "remind me to call mum at 5 and dad",
        ] {
            assert!(
                matches!(parse(said, now(), &zone()), Some(Request::Remind { .. })),
                "{said}"
            );
        }
    }

    #[test]
    fn what_she_cannot_place_is_asked_about() {
        for text in [
            "remind me after the match to call Jo",
            "remind me to prepare for tomorrow",
            "remind me this morning to lock the door",
            "wake me up in the morning",
        ] {
            let got = parse(text, now(), &zone());
            assert!(
                matches!(got, Some(Request::AskWhen { .. })),
                "{text}: {got:?}"
            );
        }
    }

    /// The times around midnight, where a day is easily lost.
    #[test]
    fn late_at_night() {
        let at = |day, hour, minute, habits: &Habits, text: &str| {
            let now = instant(date(2026, 12, day).at(hour, minute, 0, 0), &zone()).unwrap();
            match parse_for(text, now, &zone(), habits) {
                Some(Request::Remind { due_ms, .. }) => when_text(due_ms, now, &zone()),
                other => format!("{other:?}"),
            }
        };
        let (usual, mut owl) = (Habits::default(), Habits::default());
        owl.tell(Habit::Bed, 60);
        let bed = "remind me before bed to lock the door";
        assert_eq!(at(23, 22, 10, &usual, bed), "today at 10:20 PM");
        assert_eq!(at(23, 23, 0, &usual, bed), "tomorrow at 10:00 PM");
        assert_eq!(at(23, 23, 0, &owl, bed), "tomorrow at 12:30 AM");
        assert_eq!(at(24, 0, 10, &owl, bed), "today at 12:30 AM");
        let tonight = "remind me tonight to lock the door";
        assert_eq!(at(23, 21, 0, &usual, tonight), "today at 10:00 PM");
        let one = "remind me tonight at 1 to sleep";
        assert_eq!(at(23, 21, 0, &usual, one), "tomorrow at 1:00 AM");
    }

    #[test]
    fn timers_to_dos_and_answers() {
        let z = zone();
        let at = |s: &str| parse(s, 0, &z);
        let timer = |text: &str, ms| {
            Some(Request::Timer {
                text: text.into(),
                due_ms: ms,
            })
        };
        assert_eq!(at("set a timer for 5 minutes"), timer("Timer", 300_000));
        assert_eq!(at("timer 1 hour and 30 minutes"), timer("Timer", 5_400_000));
        assert_eq!(at("timer 10min for the eggs"), timer("the eggs", 600_000));
        assert_eq!(
            at("add oat milk to my list"),
            Some(Request::Todo("oat milk".into()))
        );
        assert_eq!(at("todo: pay rent"), Some(Request::Todo("pay rent".into())));
        assert_eq!(at("what's on my list?"), Some(Request::Show));
        assert_eq!(at("done!"), Some(Request::Done));
        assert_eq!(at("snooze"), Some(Request::Snooze(10)));
        assert_eq!(at("snooze for 1 hour"), Some(Request::Snooze(60)));
        for (said, minutes) in [
            ("five more minutes", 5),
            ("just 10 more minutes please", 10),
            ("give me 5 more minutes!", 5),
            ("one more hour", 60),
        ] {
            assert_eq!(at(said), Some(Request::Snooze(minutes)), "{said}");
        }
        assert_eq!(at("I'm up!"), Some(Request::Done));
        assert_eq!(at("cancel that"), Some(Request::Undo));
    }

    #[test]
    fn as_speech_recognition_writes_it() {
        let due = |text| match parse(text, 0, &TimeZone::UTC) {
            Some(Request::Timer { due_ms, .. } | Request::Remind { due_ms, .. }) => Some(due_ms),
            _ => None,
        };
        for (text, minutes) in [
            ("Set a 5-minute timer.", 5),
            ("Set a ten minute timer.", 10),
            ("Set a timer for forty-five minutes.", 45),
            ("Remind me in twenty five minutes to stretch.", 25),
        ] {
            assert_eq!(due(text), Some(minutes * 60_000), "{text}");
        }
    }

    #[test]
    fn asking_about_a_timer() {
        let z = zone();
        for text in ["How long is left?", "how much time is left on the timer"] {
            assert_eq!(parse(text, 0, &z), Some(Request::TimeLeft), "{text}");
        }
        assert_eq!(parse("how long is left of the film", 0, &z), None);
    }

    #[test]
    fn unclear_requests_are_asked_about_and_talk_is_left_alone() {
        let z = zone();
        let at = |s: &str| parse(s, now(), &z);
        assert_eq!(
            at("remind me to call mom"),
            Some(Request::AskWhen {
                text: "call mom".into(),
                alarm: false
            })
        );
        assert!(matches!(at("remind me at 5"), Some(Request::AskWhat(_))));
        assert!(matches!(
            at("remind me at 99 to x"),
            Some(Request::AskWhen { .. })
        ));
        for talk in [
            "hello there",
            "I have to do my homework",
            "add some salt",
            "that was done well",
            "remind me why I like you",
            "what time is it",
            "i will be there at 5",
            "see you after dinner",
            "I had dinner at 8",
            "cancel my netflix subscription",
            "make it stop",
            "don't remind me",
            "",
        ] {
            assert_eq!(at(talk), None, "{talk}");
        }
    }
}
