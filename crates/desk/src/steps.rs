//! Several things in one sentence ("open Notepad and set a timer for 25 minutes"), and routines: a name for such a
//! sentence ("when I say study time, open Notepad and ...").
//!
//! Only commands she already knows can be steps, so a routine can do nothing that could not be asked for directly.

use planner::TimeZone;
use planner::phrase::{self, Request};
use planner::quick::{self, Quick, tidy};
use serde::{Deserialize, Serialize};

pub const MOST_STEPS: usize = 10;
pub const MOST_ROUTINES: usize = 30;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Routine {
    pub name: String,
    pub steps: Vec<String>,
}

/// Tells whether an app of that name is installed.
pub type HasApp<'a> = &'a dyn Fn(&str) -> bool;

/// A command that makes sense as one step among others.
fn is_step(text: &str, now_ms: u64, has_app: HasApp) -> bool {
    match phrase::parse(text, now_ms, &TimeZone::UTC) {
        Some(Request::Remind { .. } | Request::Timer { .. } | Request::Todo(_) | Request::Show) => {
            return true;
        }
        // "What's the weather" could also be about a note, which only the planner knows.
        Some(Request::Recall(_)) | None => {}
        Some(_) => return false,
    }
    match quick::parse(text, now_ms, &TimeZone::UTC) {
        Some(Quick::Open { name, .. }) => has_app(&name),
        Some(Quick::Stop | Quick::Picture(_)) | None => false,
        Some(_) => true,
    }
}

/// Where a sentence could be cut: the end of one piece and the start of the next.
fn cuts(text: &str) -> Vec<(usize, usize)> {
    const JOINTS: [&str; 9] = [
        ", and then ",
        " and then ",
        ", then ",
        ", and ",
        " then ",
        " and ",
        "; ",
        ". ",
        ", ",
    ];
    // Letters keep their length in ASCII lower case, so the positions fit the original.
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut at = 0;
    while at < lower.len() {
        match JOINTS.iter().find(|j| lower[at..].starts_with(**j)) {
            Some(joint) => {
                found.push((at, at + joint.len()));
                at += joint.len();
            }
            None => at += lower[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    found
}

/// The commands a sentence is made of, in as few pieces as possible, or `None` if any part of it is something else.
pub fn split(text: &str, now_ms: u64, has_app: HasApp) -> Option<Vec<String>> {
    let text = text.trim().trim_end_matches(['.', '!', '?', ',']);
    let cuts = cuts(text);
    if cuts.len() > 3 * MOST_STEPS {
        return None;
    }
    // best[i]: the pieces of what comes before cut i, if that is all commands.
    let mut best: Vec<Option<Vec<String>>> = vec![Some(Vec::new())];
    for to in 0..=cuts.len() {
        let end = cuts.get(to).map_or(text.len(), |cut| cut.0);
        let mut found: Option<Vec<String>> = None;
        for from in 0..=to {
            let start = if from == 0 { 0 } else { cuts[from - 1].1 };
            let (Some(before), Some(piece)) = (&best[from], text.get(start..end)) else {
                continue;
            };
            let mut piece = piece.trim().to_string();
            // "Open Notepad and Calculator" names two apps but says "open" once.
            let after_open = before
                .last()
                .is_some_and(|last| tidy(last).starts_with("open "));
            if after_open && has_app(&tidy(&piece)) {
                piece = format!("open {piece}");
            }
            if found.as_ref().is_none_or(|f| before.len() + 1 < f.len())
                && is_step(&piece, now_ms, has_app)
            {
                let mut all = before.clone();
                all.push(piece);
                found = Some(all);
            }
        }
        best.push(found);
    }
    best.pop()
        .flatten()
        .filter(|steps| steps.len() <= MOST_STEPS)
}

/// The steps of a sentence that asks for more than one thing.
pub fn several(text: &str, now_ms: u64, has_app: HasApp) -> Option<Vec<String>> {
    // "Remind me to eat and open the window": that is all the reminder.
    if matches!(
        phrase::parse(text, now_ms, &TimeZone::UTC),
        Some(Request::Remind { .. } | Request::Todo(_))
    ) {
        return None;
    }
    split(text, now_ms, has_app).filter(|steps| steps.len() > 1)
}

/// What a sentence about routines asks for.
#[derive(Debug, PartialEq)]
pub enum Ask {
    Make(Routine),
    /// It was meant to be a routine, but this part is not something she can do.
    Unknown(String),
    /// The name would get in the way of something else.
    BadName(String),
    Forget(String),
    List,
}

const LEADS: [&str; 5] = [
    "when i say ",
    "whenever i say ",
    "if i say ",
    "make a routine called ",
    "create a routine called ",
];

fn plain_name(name: &str) -> String {
    tidy(
        name.trim()
            .trim_matches(['"', '\u{201c}', '\u{201d}', '\'', ',', ':']),
    )
}

/// Makes a routine, or says what is wrong with it.
pub fn make(name: &str, steps: &str, now_ms: u64, has_app: HasApp) -> Ask {
    let name = plain_name(name);
    let taken = crate::wants::parse(&name).is_some()
        || crate::wants::yes_or_no(&name).is_some()
        || quick::parse(&name, now_ms, &TimeZone::UTC).is_some()
        || phrase::parse(&name, now_ms, &TimeZone::UTC).is_some();
    match split(steps, now_ms, has_app) {
        Some(_) if taken || !(3..=40).contains(&name.chars().count()) => Ask::BadName(name),
        Some(steps) => Ask::Make(Routine { name, steps }),
        None => {
            // The first piece that means nothing by itself is the one to name.
            let mut from = 0;
            let mut ends = cuts(steps);
            ends.push((steps.len(), steps.len()));
            for (end, next) in ends {
                let piece = steps[from..end].trim();
                if !piece.is_empty() && !is_step(piece, now_ms, has_app) {
                    return Ask::Unknown(piece.trim_end_matches('.').to_string());
                }
                from = next;
            }
            Ask::Unknown(steps.trim().to_string())
        }
    }
}

pub fn parse(text: &str, now_ms: u64, has_app: HasApp) -> Option<Ask> {
    let s = tidy(text);
    if matches!(
        s.as_str(),
        "what routines do you have" | "what are my routines" | "my routines" | "list my routines"
    ) {
        return Some(Ask::List);
    }
    for lead in [
        "forget the routine ",
        "delete the routine ",
        "remove the routine ",
    ] {
        if let Some(name) = s.strip_prefix(lead) {
            return Some(Ask::Forget(plain_name(name)));
        }
    }
    for lead in ["forget the ", "delete the ", "forget my ", "delete my "] {
        if let Some(name) = s
            .strip_prefix(lead)
            .and_then(|rest| rest.strip_suffix(" routine"))
        {
            return Some(Ask::Forget(plain_name(name)));
        }
    }
    let lower = text.to_ascii_lowercase();
    let rest = LEADS.iter().find_map(|lead| {
        let at = lower.find(lead)?;
        // Only at the start, give or take a "hey" or an "okay".
        (at <= 8).then(|| text.get(at + lead.len()..)).flatten()
    })?;
    // The name is the first few words after which only commands follow. Speech recognition may leave out the comma.
    let gaps = rest.match_indices(' ').map(|(at, _)| at).take(6);
    let mut unsure = None;
    for at in gaps {
        let (name, steps) = (&rest[..at], rest[at..].trim_start());
        let steps = ["then ", "please "]
            .iter()
            .find_map(|filler| steps.strip_prefix(filler))
            .unwrap_or(steps);
        match make(name, steps, now_ms, has_app) {
            Ask::Unknown(part) => {
                // Worth a question only if it was clearly meant as one: a comma, and a command somewhere after it.
                let some = cuts(steps).iter().any(|cut| {
                    is_step(&steps[..cut.0], now_ms, has_app)
                        || steps
                            .get(cut.1..)
                            .is_some_and(|s| split(s, now_ms, has_app).is_some())
                });
                if some && name.ends_with([',', ':']) && unsure.is_none() {
                    unsure = Some(Ask::Unknown(part));
                }
            }
            done => return Some(done),
        }
    }
    unsure
}

/// The routine a sentence calls for: its name, alone or with a word such as "start" around it.
pub fn called<'a>(text: &str, routines: &'a [Routine]) -> Option<&'a Routine> {
    let s = tidy(text);
    let bare = |s: &str| -> String {
        let mut s = s;
        for lead in ["it's ", "time for ", "start ", "run ", "do ", "my ", "the "] {
            s = s.strip_prefix(lead).unwrap_or(s);
        }
        s.strip_suffix(" routine").unwrap_or(s).to_string()
    };
    routines
        .iter()
        .find(|r| r.name == s)
        .or_else(|| routines.iter().find(|r| r.name == bare(&s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(name: &str) -> bool {
        ["notepad", "calculator", "spotify"].contains(&name)
    }

    fn steps(text: &str) -> Option<Vec<String>> {
        several(text, 0, &has)
    }

    #[test]
    fn questions_and_the_computer_are_steps_too() {
        let found = several("what's the weather and lock my pc", 0, &|_| false);
        assert_eq!(found.map(|s| s.len()), Some(2));
    }

    #[test]
    fn several_things_at_once() {
        for (text, wanted) in [
            (
                "Open Notepad and set a timer for 25 minutes.",
                vec!["Open Notepad", "set a timer for 25 minutes"],
            ),
            (
                "open notepad and calculator",
                vec!["open notepad", "open calculator"],
            ),
            (
                "Open Spotify, turn it down, and then add milk and eggs to my list",
                vec![
                    "Open Spotify",
                    "turn it down",
                    "add milk and eggs to my list",
                ],
            ),
        ] {
            assert_eq!(
                steps(text),
                Some(wanted.into_iter().map(String::from).collect()),
                "{text}"
            );
        }
    }

    #[test]
    fn one_thing_stays_one_thing() {
        for text in [
            "add milk and eggs to my list",
            "remind me in 5 minutes to stretch and open notepad",
            "search for cats and dogs",
            "open notepad and tell me a story",
            "open the door and open the window",
            "I went home and then I slept",
        ] {
            assert_eq!(steps(text), None, "{text}");
        }
    }

    #[test]
    fn routines() {
        let make = |text| parse(text, 0, &has);
        let study = Routine {
            name: "study time".into(),
            steps: vec!["open Notepad".into(), "set a timer for 25 minutes".into()],
        };
        for text in [
            "When I say study time, open Notepad and set a timer for 25 minutes.",
            "Okay, when I say study time open Notepad and set a timer for 25 minutes",
            "make a routine called \u{201c}Study time\u{201d}: open Notepad, then set a timer for 25 minutes",
        ] {
            assert_eq!(make(text), Some(Ask::Make(study.clone())), "{text}");
        }
        assert_eq!(
            make("When I say movie night, open Notepad and dim the lights"),
            Some(Ask::Unknown("dim the lights".into()))
        );
        assert_eq!(
            make("when I say stop, open notepad"),
            Some(Ask::BadName("stop".into()))
        );
        for text in ["When I say that, nobody listens", "when I say no I mean no"] {
            assert_eq!(make(text), None, "{text}");
        }
        assert_eq!(
            make("delete my study time routine"),
            Some(Ask::Forget("study time".into()))
        );
        let all = [study];
        for text in [
            "Study time!",
            "start my study time routine",
            "it's study time",
        ] {
            assert!(called(text, &all).is_some(), "{text}");
        }
        assert!(called("I hate study time", &all).is_none());
    }
}
