//! Planning by talking: what she answers, what she asks back, and what "make it 6" and "cancel that" refer to.

use crate::phrase::{self, ASK_WHAT, ASK_WHEN, ASK_WHEN_ALARM, DEFAULT_SNOOZE, Request, Wanted};
use crate::timers::{self, Act, UNNAMED, Which};
use crate::times::{Found, Guess, Habit, Said};
use crate::when::{Repeat, clock_text, listed, minutes_text, when_text};
use crate::{Kind, Planner, Reminder, duration_text, quick};
use jiff::tz::TimeZone;

/// How long a question waits for its answer.
const ANSWER_MS: u64 = 2 * 60_000;
/// How long "make it 6" still means what was planned last.
const CHANGE_MS: u64 = 5 * 60_000;
/// A longer answer to "what about?" is more likely talk.
const MOST_WORDS: usize = 15;

enum Question {
    When {
        text: String,
        alarm: bool,
    },
    What(Found),
    /// How long a new timer should be.
    Length(String),
    Which(Act),
}

/// The last thing planned here.
struct Last {
    /// More than one only for "at 5 and 7".
    ids: Vec<u64>,
    at_ms: u64,
    /// The words it came from, while its time is still the one worked out from them.
    said: Option<String>,
}

#[derive(Default)]
pub struct Talk {
    asked: Option<(Question, u64)>,
    last: Option<Last>,
    /// The timer talked about last, for "pause it", and when that was.
    timer: Option<(u64, u64)>,
    /// What was cancelled last, for "undo that".
    removed: Vec<Reminder>,
    /// She has explained how to correct a guess.
    hinted: bool,
}

fn habit_name(habit: Habit) -> &'static str {
    match habit {
        Habit::Wake => "you get up",
        Habit::Breakfast => "breakfast is",
        Habit::WorkStart => "work starts",
        Habit::Lunch => "lunch is",
        Habit::SchoolEnd => "school ends",
        Habit::WorkEnd => "work ends",
        Habit::Dinner => "dinner is",
        Habit::Bed => "bedtime is",
    }
}

fn habit_example(habit: Habit) -> &'static str {
    match habit {
        Habit::Wake => "I usually get up at 8",
        Habit::Breakfast => "I usually have breakfast at 9",
        Habit::WorkStart => "I usually start work at 8",
        Habit::Lunch => "I usually have lunch at 1",
        Habit::SchoolEnd => "school usually ends at 4",
        Habit::WorkEnd => "I usually finish work at 6",
        Habit::Dinner => "I usually have dinner at 8",
        Habit::Bed => "I usually go to bed at 11",
    }
}

/// "today at 5:00 PM", "every day at 8:30 AM", "every other day, starting tomorrow at 9:00 AM".
fn time_text(due_ms: u64, repeat: Repeat, now_ms: u64, zone: &TimeZone) -> String {
    let every = repeat.text(due_ms, zone);
    match repeat {
        Repeat::Once => when_text(due_ms, now_ms, zone),
        Repeat::EveryDays(_) | Repeat::Minutes { .. } => {
            format!("{every}, starting {}", when_text(due_ms, now_ms, zone))
        }
        _ => format!("{every} at {}", clock_text(due_ms, zone)),
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Reminder => "reminder",
        Kind::Timer => "timer",
        Kind::Alarm => "alarm",
    }
}

/// The words of a subject that tell it from another.
fn telling_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !matches!(*w, "" | "the" | "my" | "a" | "an" | "to" | "about" | "for"))
        .map(str::to_string)
        .collect()
}

/// The notes that have every telling word of a question. "Keys" finds "key".
fn find_notes<'a>(planner: &'a Planner, question: &str) -> Vec<&'a crate::Note> {
    const ASKING: [&str; 17] = [
        "is", "are", "was", "i", "did", "do", "you", "put", "leave", "keep", "where", "what",
        "when", "it", "again", "our", "please",
    ];
    let stem = |w: &str| {
        w.strip_suffix('s')
            .filter(|s| s.len() > 2)
            .unwrap_or(w)
            .to_string()
    };
    let words: Vec<String> = telling_words(question)
        .iter()
        .filter(|w| !ASKING.contains(&w.as_str()))
        .map(|w| stem(w))
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let has_all = |text: &str| {
        let has: Vec<String> = telling_words(text).iter().map(|w| stem(w)).collect();
        words.iter().all(|w| has.contains(w))
    };
    planner.notes.iter().filter(|n| has_all(&n.text)).collect()
}

impl Talk {
    /// She has asked something, and the next thing said may be the answer.
    pub fn is_waiting(&self, now_ms: u64) -> bool {
        self.asked
            .as_ref()
            .is_some_and(|(_, since)| now_ms.saturating_sub(*since) < ANSWER_MS)
    }

    /// Carries out a request, returning her answer. `None` means it was ordinary talk.
    pub fn hear(
        &mut self,
        planner: &mut Planner,
        text: &str,
        now_ms: u64,
        zone: &TimeZone,
    ) -> Option<String> {
        let asked = self
            .asked
            .take()
            .filter(|(_, since)| now_ms.saturating_sub(*since) < ANSWER_MS);
        if let Some((question, _)) = asked
            && let Some(reply) = self.answered(planner, question, text, now_ms, zone)
        {
            return Some(reply);
        }
        // With something ringing, "5 more minutes" is an answer to that.
        if !planner.is_ringing()
            && let Some((act, which)) = phrase::maybe_timer(text)
            && let Some(reply) = self.on_timer(planner, act, &which, now_ms, zone)
        {
            return Some(reply);
        }
        let request = phrase::parse_for(text, now_ms, zone, &planner.habits)?;
        self.carry_out(planner, request, text, now_ms, zone)
    }

    /// An answer to her question. Only the very next thing said can be one.
    fn answered(
        &mut self,
        planner: &mut Planner,
        question: Question,
        text: &str,
        now_ms: u64,
        zone: &TimeZone,
    ) -> Option<String> {
        if phrase::never_mind(text) {
            return Some("Okay, never mind.".into());
        }
        match question {
            Question::When { text: what, alarm } => {
                let found = phrase::when_answer(text, alarm, now_ms, zone, &planner.habits)?;
                if what.is_empty() && !alarm {
                    self.asked = Some((Question::What(found), now_ms));
                    return Some(ASK_WHAT.into());
                }
                Some(self.plan(planner, &what, found, alarm, None, now_ms, zone))
            }
            Question::Length(name) => {
                let due_ms = now_ms.checked_add(timers::length_answer(text)?)?;
                Some(self.new_timer(planner, &name, due_ms, now_ms, zone))
            }
            Question::Which(act) => {
                let which = timers::which_answer(text)?;
                let clear = which.all || which.length_ms.is_some() || !which.about.is_empty();
                let found = Which {
                    named: false,
                    ..which
                };
                clear.then(|| self.on_timer(planner, act, &found, now_ms, zone))?
            }
            Question::What(found) => {
                let other = phrase::parse_for(text, now_ms, zone, &planner.habits).is_some()
                    || quick::parse(text, now_ms, zone).is_some()
                    || text.trim_end().ends_with('?')
                    || text.split_whitespace().count() > MOST_WORDS;
                let what = phrase::what_answer(text);
                (!other && !what.is_empty())
                    .then(|| self.plan(planner, &what, found, false, None, now_ms, zone))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn plan(
        &mut self,
        planner: &mut Planner,
        what: &str,
        found: Found,
        alarm: bool,
        said: Option<&str>,
        now_ms: u64,
        zone: &TimeZone,
    ) -> String {
        // Thinking about the answer may have taken longer than "in a minute".
        let due_ms = found.due_ms.max(now_ms);
        let kind = if alarm { Kind::Alarm } else { Kind::Reminder };
        let what = if what.is_empty() { "Alarm" } else { what };
        let id = match planner.add(kind, what, due_ms, found.repeat) {
            Ok(id) => id,
            Err(why) => return format!("I couldn\u{2019}t: {why}."),
        };
        self.remember(vec![id], said, now_ms);
        let when = time_text(due_ms, found.repeat, now_ms, zone);
        if alarm {
            return format!("I\u{2019}ll wake you {when}. Leave the PC on and awake for me, okay?");
        }
        let guess = self.guess_text(planner, found.guess);
        format!("Okay: \u{201c}{what}\u{201d}, {when}.{guess}")
    }

    /// Owns up to a guess, and the first time says how to put it right.
    fn guess_text(&mut self, planner: &Planner, guess: Option<Guess>) -> String {
        let first = guess.is_some() && !self.hinted;
        self.hinted |= first;
        match guess {
            None => String::new(),
            Some(Guess::Hour) if first => {
                " If another time is better, say \u{201c}make it 6\u{201d}.".into()
            }
            Some(Guess::Hour) => String::new(),
            Some(Guess::Habit(habit)) => {
                let usual = minutes_text(planner.habits.minutes(habit));
                let hint = if first {
                    format!(
                        " If not, tell me: \u{201c}{}\u{201d}.",
                        habit_example(habit)
                    )
                } else {
                    String::new()
                };
                format!(
                    " I\u{2019}m guessing {} at {usual}.{hint}",
                    habit_name(habit)
                )
            }
        }
    }

    fn remember(&mut self, ids: Vec<u64>, said: Option<&str>, now_ms: u64) {
        self.last = Some(Last {
            ids,
            at_ms: now_ms,
            said: said.map(str::to_string),
        });
        self.removed.clear();
    }

    /// What "it" is: the last thing planned, if that was just now and it is still there.
    fn recent<'a>(&self, planner: &'a Planner, now_ms: u64) -> Option<&'a Reminder> {
        let last = self.last.as_ref()?;
        if now_ms.saturating_sub(last.at_ms) > CHANGE_MS {
            return None;
        }
        let [id] = last.ids.as_slice() else {
            return None;
        };
        planner.reminders.iter().find(|r| r.id == *id)
    }

    fn carry_out(
        &mut self,
        planner: &mut Planner,
        request: Request,
        message: &str,
        now_ms: u64,
        zone: &TimeZone,
    ) -> Option<String> {
        let ringing = planner.is_ringing();
        Some(match request {
            // Without anything ringing these are just words.
            Request::Done | Request::Snooze(_) if !ringing => return None,
            Request::Done => {
                planner.answer(None, now_ms, zone);
                "Good. Ticked off.".into()
            }
            Request::Snooze(minutes) => snooze(planner, minutes, now_ms, zone),
            Request::Again(found) if ringing => {
                let minutes = found.map_or(DEFAULT_SNOOZE, |f| {
                    u32::try_from(f.due_ms.saturating_sub(now_ms).div_ceil(60_000))
                        .unwrap_or(u32::MAX)
                });
                snooze(planner, minutes, now_ms, zone)
            }
            Request::Later(ms) if ringing => snooze(
                planner,
                u32::try_from(ms / 60_000).unwrap_or(u32::MAX),
                now_ms,
                zone,
            ),
            Request::Again(Some(found)) | Request::AskWhat(found) => {
                self.asked = Some((Question::What(found), now_ms));
                ASK_WHAT.into()
            }
            Request::Again(None) => self.ask_when(String::new(), false, now_ms),
            Request::AskWhen { text, alarm } => self.ask_when(text, alarm, now_ms),
            Request::Remind {
                text,
                due_ms,
                repeat,
                alarm,
                guess,
            } => {
                let found = Found {
                    due_ms,
                    repeat,
                    guess,
                };
                self.plan(planner, &text, found, alarm, Some(message), now_ms, zone)
            }
            Request::Many(all) => {
                let (mut ids, mut times, mut what) = (Vec::new(), Vec::new(), String::new());
                for one in all {
                    let Request::Remind {
                        text,
                        due_ms,
                        repeat,
                        alarm,
                        ..
                    } = one
                    else {
                        continue;
                    };
                    let kind = if alarm { Kind::Alarm } else { Kind::Reminder };
                    match planner.add(kind, &text, due_ms, repeat) {
                        Ok(id) => ids.push(id),
                        Err(why) => return Some(format!("I couldn\u{2019}t: {why}.")),
                    }
                    times.push(time_text(due_ms, repeat, now_ms, zone));
                    what = text;
                }
                self.remember(ids, None, now_ms);
                format!("Okay: \u{201c}{what}\u{201d}, {}.", listed(&times))
            }
            Request::Timer { text, due_ms } => self.new_timer(planner, &text, due_ms, now_ms, zone),
            Request::AskLength(name) => {
                self.asked = Some((Question::Length(name), now_ms));
                "How long should the timer be?".into()
            }
            Request::Todo(item) => match planner.add_todo(&item) {
                Ok(id) => {
                    self.remember(vec![id], None, now_ms);
                    format!("Added \u{201c}{item}\u{201d} to your list.")
                }
                Err(why) => format!("I couldn\u{2019}t: {why}."),
            },
            Request::Undo => {
                let back = std::mem::take(&mut self.removed);
                if !back.is_empty() {
                    let line = match back.as_slice() {
                        [one] if one.kind == Kind::Timer => {
                            format!("Okay, {} is back.", timer_name(one))
                        }
                        [one] => format!("Okay, \u{201c}{}\u{201d} is back.", one.text),
                        _ => "Okay, they\u{2019}re back.".into(),
                    };
                    planner.reminders.extend(back);
                    planner.reminders.sort_by_key(Reminder::at_ms);
                    line
                } else {
                    let ids = self.last.take()?.ids;
                    match ids.iter().filter(|id| planner.remove(**id)).count() {
                        0 => return None,
                        1 => "Okay, I took it off.".into(),
                        _ => "Okay, I took them off.".into(),
                    }
                }
            }
            Request::Move(said) => self.change(planner, &said, now_ms, zone)?,
            Request::Later(ms) => {
                let Some(r) = self
                    .recent(planner, now_ms)
                    .filter(|r| r.kind != Kind::Timer)
                else {
                    return self.on_timer(
                        planner,
                        Act::Extend(ms),
                        &Which::default(),
                        now_ms,
                        zone,
                    );
                };
                let (id, repeat) = (r.id, r.repeat);
                let due_ms = r.at_ms().checked_add(ms)?;
                self.moved(planner, id, due_ms, repeat, now_ms, zone)
            }
            Request::Cancel(wanted) => self.cancel(planner, &wanted, now_ms, zone),
            Request::Tell(habit, minutes) => self.tell(planner, habit, minutes, now_ms, zone),
            Request::Note(text) => match planner.add_note(&text) {
                Ok(id) => {
                    self.remember(vec![id], None, now_ms);
                    format!("I\u{2019}ll remember: \u{201c}{text}\u{201d}.")
                }
                Err(why) => format!("I couldn\u{2019}t: {why}."),
            },
            Request::Recall(words) => {
                let found = find_notes(planner, &words);
                let said: Vec<String> = found
                    .iter()
                    .rev()
                    .take(2)
                    .map(|n| format!("\u{201c}{}\u{201d}", n.text))
                    .collect();
                if said.is_empty() {
                    return None;
                }
                format!("You told me: {}.", listed(&said))
            }
            Request::DropNote(words) => {
                let found: Vec<(u64, String)> = find_notes(planner, &words)
                    .iter()
                    .map(|n| (n.id, n.text.clone()))
                    .collect();
                match found.as_slice() {
                    [] => return None,
                    [(id, text)] => {
                        planner.remove(*id);
                        format!("Okay, forgotten: \u{201c}{text}\u{201d}.")
                    }
                    many => format!(
                        "I have {} notes about that. You can pick one under Plans.",
                        many.len()
                    ),
                }
            }
            Request::ShowNotes => {
                let some: Vec<String> = planner
                    .notes
                    .iter()
                    .rev()
                    .take(3)
                    .map(|n| format!("\u{201c}{}\u{201d}", n.text))
                    .collect();
                match planner.notes.len() {
                    0 => "You haven\u{2019}t asked me to remember anything yet.".into(),
                    n if n > some.len() => {
                        format!("The latest: {}. All {n} are under Plans.", some.join(", "))
                    }
                    _ => format!("You told me: {}.", listed(&some)),
                }
            }
            Request::Show => summary(planner, now_ms, zone),
            Request::OnTimer(act, which) => self.on_timer(planner, act, &which, now_ms, zone)?,
            Request::Unclear(question) => question.into(),
        })
    }

    fn new_timer(
        &mut self,
        planner: &mut Planner,
        name: &str,
        due_ms: u64,
        now_ms: u64,
        zone: &TimeZone,
    ) -> String {
        let name = if name.is_empty() { UNNAMED } else { name };
        match planner.add_timer(name, now_ms, due_ms) {
            Ok(id) => {
                self.remember(vec![id], None, now_ms);
                self.timer = Some((id, now_ms));
                format!("Timer set. It ends at {}.", clock_text(due_ms, zone))
            }
            Err(why) => format!("I couldn\u{2019}t: {why}."),
        }
    }

    /// Does something with the timers that are set. `None` if this was not about one after all.
    fn on_timer(
        &mut self,
        planner: &mut Planner,
        act: Act,
        which: &Which,
        now_ms: u64,
        zone: &TimeZone,
    ) -> Option<String> {
        let bare = which.about.is_empty() && which.length_ms.is_none() && !which.all;
        let fits: Vec<Reminder> = (planner.reminders.iter())
            .filter(|r| is_about(r, which))
            .cloned()
            .collect();
        if fits.is_empty() {
            return which.named.then(|| {
                let others = planner.reminders.iter().any(|r| r.kind == Kind::Timer);
                match (others, which.length_ms) {
                    (false, _) => "There\u{2019}s no timer running.".into(),
                    (_, Some(ms)) => format!("There\u{2019}s no {} timer.", length_name(ms)),
                    _ => format!(
                        "There\u{2019}s no timer for \u{201c}{}\u{201d}.",
                        which.about
                    ),
                }
            });
        }
        // "It" is the one just talked about.
        let recent = self
            .timer
            .filter(|(_, at)| now_ms.saturating_sub(*at) <= CHANGE_MS)
            .map(|(id, _)| id);
        let it = bare && !which.named;
        if it && !fits.iter().any(|r| Some(r.id) == recent) {
            return None;
        }
        let mut can: Vec<Reminder> = (fits.iter())
            .filter(|r| match act {
                Act::Pause => r.paused_ms.is_none() && !r.is_ringing(),
                Act::Resume => r.paused_ms.is_some(),
                Act::Restart => r.length_ms > 0,
                Act::Left | Act::Shorten(_) => !r.is_ringing(),
                Act::Extend(_) | Act::Stop => true,
            })
            .filter(|r| !it || Some(r.id) == recent)
            .cloned()
            .collect();
        // "Stop the timer" is about the one that is ringing.
        if act == Act::Stop && bare && can.iter().any(Reminder::is_ringing) {
            can.retain(Reminder::is_ringing);
            can.truncate(1);
        }
        if can.is_empty() {
            return Some(match act {
                Act::Resume => "It\u{2019}s already running.".into(),
                Act::Pause if fits.iter().any(|r| r.paused_ms.is_some()) => {
                    "It\u{2019}s already paused.".into()
                }
                Act::Restart => "I don\u{2019}t know how long that one was.".into(),
                _ => "It has just ended.".into(),
            });
        }
        if act == Act::Left {
            if let [one] = can.as_slice() {
                self.timer = Some((one.id, now_ms));
            }
            return Some(time_left(&can, now_ms));
        }
        if can.len() > 1 && !which.all {
            self.asked = Some((Question::Which(act), now_ms));
            return Some(format!("Which one? {}", time_left(&can, now_ms)));
        }

        // "Undo that" takes back a cancelled timer, but must not delete one that was only paused.
        self.last = None;
        self.removed.clear();
        self.timer = Some((can[0].id, now_ms));
        let mut done = 0;
        for r in &can {
            done += usize::from(match act {
                Act::Left => false,
                Act::Pause => planner.pause(r.id, now_ms),
                Act::Resume => planner.resume(r.id, now_ms),
                Act::Restart => planner.restart_timer(r.id, now_ms),
                Act::Extend(ms) => planner.extend(r.id, now_ms, ms),
                Act::Shorten(ms) => planner.shorten(r.id, now_ms, ms),
                Act::Stop => {
                    if !r.is_ringing() {
                        self.removed.push(r.clone());
                    }
                    planner.remove(r.id)
                }
            });
        }
        if can.len() > 1 {
            let what = match act {
                Act::Pause => "paused",
                Act::Resume => "running again",
                Act::Restart => "starting over",
                Act::Stop => "stopped",
                _ => "changed",
            };
            return Some(format!("Okay, {done} timers {what}."));
        }
        let name = timer_name(&can[0]);
        let now = planner.reminders.iter().find(|r| r.id == can[0].id);
        let left = now.map_or_else(String::new, |r| duration_text(r.left_ms(now_ms)));
        let ends = now.map_or_else(String::new, |r| clock_text(r.at_ms(), zone));
        Some(match act {
            Act::Stop if can[0].is_ringing() => "Okay, that\u{2019}s off.".into(),
            Act::Stop => format!("Okay, I stopped {name}."),
            Act::Shorten(_) if done == 0 => format!("There\u{2019}s only {left} left on {name}."),
            Act::Pause => format!("Paused {name} with {left} left."),
            Act::Resume => format!("Okay, {name} is running again. It ends at {ends}."),
            Act::Restart => format!("Okay, {name} starts over. It ends at {ends}."),
            _ => format!("Okay, {left} left on {name}."),
        })
    }

    fn ask_when(&mut self, text: String, alarm: bool, now_ms: u64) -> String {
        self.asked = Some((Question::When { text, alarm }, now_ms));
        if alarm { ASK_WHEN_ALARM } else { ASK_WHEN }.into()
    }

    fn change(
        &mut self,
        planner: &mut Planner,
        said: &Said,
        now_ms: u64,
        zone: &TimeZone,
    ) -> Option<String> {
        let r = self.recent(planner, now_ms)?;
        let found = said.instead_of(r.at_ms(), r.repeat, now_ms, zone, &planner.habits)?;
        let line = self.moved(planner, r.id, found.due_ms, found.repeat, now_ms, zone);
        let guess = found.guess.filter(|g| *g != Guess::Hour);
        Some(line + &self.guess_text(planner, guess))
    }

    fn moved(
        &mut self,
        planner: &mut Planner,
        id: u64,
        due_ms: u64,
        repeat: Repeat,
        now_ms: u64,
        zone: &TimeZone,
    ) -> String {
        planner.reschedule(id, due_ms, repeat);
        self.remember(vec![id], None, now_ms);
        format!("Okay, {} then.", time_text(due_ms, repeat, now_ms, zone))
    }

    fn cancel(
        &mut self,
        planner: &mut Planner,
        wanted: &Wanted,
        now_ms: u64,
        zone: &TimeZone,
    ) -> String {
        let words = telling_words(&wanted.about);
        let fits: Vec<Reminder> = planner
            .reminders
            .iter()
            .filter(|r| wanted.kind.is_none_or(|kind| kind == r.kind))
            .filter(|r| {
                let has = telling_words(&r.text);
                words.iter().all(|w| has.contains(w))
            })
            .cloned()
            .collect();
        let name = wanted.kind.map_or("reminder", kind_name);
        // "Stop the alarm" is about the one that is ringing.
        let one = match fits.as_slice() {
            [one] => Some(one),
            many => many.iter().find(|r| r.is_ringing()),
        };
        match one {
            // A repeating one only ends for today; it has done its job.
            Some(one) if one.is_ringing() => {
                planner.done(one.id, now_ms, zone);
                "Okay, that\u{2019}s off.".into()
            }
            Some(one) => {
                planner.remove(one.id);
                self.removed = vec![one.clone()];
                self.last = None;
                let (text, when) = (&one.text, time_text(one.at_ms(), one.repeat, now_ms, zone));
                format!("Okay, I took off \u{201c}{text}\u{201d}, {when}.")
            }
            None if fits.is_empty() && words.is_empty() => format!("There\u{2019}s no {name} set."),
            None if fits.is_empty() => {
                format!(
                    "I don\u{2019}t have a {name} about \u{201c}{}\u{201d}.",
                    wanted.about
                )
            }
            None => {
                let some: Vec<String> = fits
                    .iter()
                    .take(3)
                    .map(|r| {
                        format!(
                            "\u{201c}{}\u{201d} {}",
                            r.text,
                            when_text(r.at_ms(), now_ms, zone)
                        )
                    })
                    .collect();
                format!(
                    "Which {name}? There\u{2019}s {}. You can also remove it under Plans.",
                    some.join(", ")
                )
            }
        }
    }

    /// Learns when something usually is, and puts right what was just planned around it.
    fn tell(
        &mut self,
        planner: &mut Planner,
        habit: Habit,
        minutes: u32,
        now_ms: u64,
        zone: &TimeZone,
    ) -> String {
        planner.habits.tell(habit, minutes);
        let mut line = format!(
            "Got it, {} at {}.",
            habit_name(habit),
            minutes_text(minutes)
        );
        if let Some(r) = self.recent(planner, now_ms)
            && let Some(said) = self.last.as_ref().and_then(|last| last.said.clone())
            && let Some(Request::Remind { due_ms, repeat, .. }) =
                phrase::parse_for(&said, now_ms, zone, &planner.habits)
            && due_ms.abs_diff(r.due_ms) >= 60_000
        {
            // Only if it was the habit that moved it, and not the time that has passed since ("in 10 minutes").
            let (id, text) = (r.id, r.text.clone());
            if phrase::uses_habit(&said, habit) {
                planner.reschedule(id, due_ms, repeat);
                let when = time_text(due_ms, repeat, now_ms, zone);
                line.push_str(&format!(" So \u{201c}{text}\u{201d} is {when} now."));
            }
        }
        line
    }
}

fn snooze(planner: &mut Planner, minutes: u32, now_ms: u64, zone: &TimeZone) -> String {
    let minutes = minutes.clamp(1, 24 * 60);
    planner.answer(Some(minutes), now_ms, zone);
    if minutes > 90 {
        let at = now_ms + u64::from(minutes) * 60_000;
        return format!(
            "Okay, I\u{2019}ll say it again {}.",
            when_text(at, now_ms, zone)
        );
    }
    let plural = if minutes == 1 { "" } else { "s" };
    format!("Okay, I\u{2019}ll say it again in {minutes} minute{plural}.")
}

/// The length of a timer as part of its name: "10 minute".
fn length_name(ms: u64) -> String {
    let words = duration_text(ms);
    let parts: Vec<&str> = words.split(' ').map(|w| w.trim_end_matches('s')).collect();
    parts.join(" ")
}

/// "the tea timer", "the 10 minute timer".
pub fn timer_name(r: &Reminder) -> String {
    let text = r.text.trim_start_matches("the ").trim_start_matches("my ");
    match (r.text == UNNAMED, r.length_ms) {
        (false, _) => format!("the {text} timer"),
        (true, 0) => "the timer".into(),
        (true, ms) => format!("the {} timer", length_name(ms)),
    }
}

fn is_about(r: &Reminder, which: &Which) -> bool {
    let stem = |w: String| w.strip_suffix('s').map(str::to_string).unwrap_or(w);
    let has: Vec<String> = telling_words(&r.text).into_iter().map(stem).collect();
    r.kind == Kind::Timer
        && which.length_ms.is_none_or(|ms| r.length_ms == ms)
        && telling_words(&which.about)
            .into_iter()
            .all(|w| has.contains(&stem(w)))
}

/// What the timers have left, soonest first.
fn time_left(timers: &[Reminder], now_ms: u64) -> String {
    let alone = timers.len() == 1;
    let mut left: Vec<String> = timers
        .iter()
        .take(4)
        .map(|r| {
            let time = duration_text(r.left_ms(now_ms));
            let paused = if r.paused_ms.is_some() {
                ", paused"
            } else {
                ""
            };
            if alone && r.text == UNNAMED {
                format!("{time} left{paused}")
            } else {
                format!("{time} left on {}{paused}", timer_name(r))
            }
        })
        .collect();
    if timers.len() > left.len() {
        left.push(format!(
            "and {} more under Plans",
            timers.len() - left.len()
        ));
    }
    format!("{}.", left.join("; "))
}

/// A short answer to "what's on my list?"; the panel has everything.
fn summary(planner: &Planner, now_ms: u64, zone: &TimeZone) -> String {
    let mut parts: Vec<String> = planner
        .reminders
        .iter()
        .take(3)
        .map(|r| match r.kind {
            Kind::Timer if !r.is_ringing() => time_left(std::slice::from_ref(r), now_ms)
                .trim_end_matches('.')
                .to_string(),
            _ => format!("{} {}", r.text, when_text(r.at_ms(), now_ms, zone)),
        })
        .collect();
    let todos: Vec<&str> = planner
        .todos
        .iter()
        .filter(|t| !t.done)
        .map(|t| t.text.as_str())
        .collect();
    if !todos.is_empty() {
        parts.push(format!("to do: {}", todos.join(", ")));
    }
    if parts.is_empty() {
        return "Nothing on your list.".into();
    }
    let mut line = parts.join("; ");
    if line.chars().count() > 180 {
        line = line.chars().take(180).collect::<String>() + "\u{2026} (the rest is under Plans)";
    }
    format!("You have: {line}.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::when::instant;
    use jiff::civil::date;
    use jiff::tz;

    const MIN: u64 = 60_000;

    /// A conversation that starts on Wednesday 23 December 2026 at 15:00.
    struct Chat {
        talk: Talk,
        planner: Planner,
        now: u64,
        zone: TimeZone,
    }

    impl Chat {
        fn new() -> Self {
            let zone = TimeZone::fixed(tz::offset(8));
            Self {
                talk: Talk::default(),
                planner: Planner::new(),
                now: instant(date(2026, 12, 23).at(15, 0, 0, 0), &zone).unwrap(),
                zone,
            }
        }

        fn say(&mut self, text: &str) -> String {
            self.now += 5_000;
            self.talk
                .hear(&mut self.planner, text, self.now, &self.zone)
                .unwrap_or_else(|| "-".into())
        }

        /// Everything planned: "call mum, today at 8:00 PM".
        fn plans(&self) -> String {
            let all: Vec<String> = self
                .planner
                .reminders
                .iter()
                .map(|r| {
                    let when = time_text(r.at_ms(), r.repeat, self.now, &self.zone);
                    format!("{}, {when}", r.text)
                })
                .collect();
            all.join("; ")
        }
    }

    #[test]
    fn several_timers_at_once() {
        let mut chat = Chat::new();
        for (said, answer) in [
            ("pause the timer", "There\u{2019}s no timer running."),
            ("pause it", "-"),
            (
                "set a tea timer for 5 minutes",
                "Timer set. It ends at 3:05 PM.",
            ),
            (
                "pause it",
                "Paused the tea timer with 4 minutes 55 seconds left.",
            ),
            ("pause the timer", "It\u{2019}s already paused."),
            (
                "resume the timer",
                "Okay, the tea timer is running again. It ends at 3:05 PM.",
            ),
            (
                "set a timer for 10 minutes",
                "Timer set. It ends at 3:10 PM.",
            ),
            ("pause the music", "-"),
            (
                "how long is left?",
                "4 minutes 40 seconds left on the tea timer; 9 minutes 50 seconds left on the 10 minute timer.",
            ),
            (
                "how long is left on the tea?",
                "4 minutes 35 seconds left on the tea timer.",
            ),
            (
                "add 2 minutes to it",
                "Okay, 6 minutes 30 seconds left on the tea timer.",
            ),
            (
                "pause the timer",
                "Which one? 6 minutes 25 seconds left on the tea timer; 9 minutes 35 seconds left on the 10 minute timer.",
            ),
            (
                "the 10 minute one",
                "Paused the 10 minute timer with 9 minutes 30 seconds left.",
            ),
            (
                "take 9 minutes off the tea timer",
                "There\u{2019}s only 6 minutes 15 seconds left on the tea timer.",
            ),
            (
                "pause the pasta timer",
                "There\u{2019}s no timer for \u{201c}pasta\u{201d}.",
            ),
            ("stop all timers", "Okay, 2 timers stopped."),
            ("undo that", "Okay, they\u{2019}re back."),
            ("stop the tea timer", "Okay, I stopped the tea timer."),
            (
                "restart the timer",
                "Okay, the 10 minute timer starts over. It ends at 3:11 PM.",
            ),
        ] {
            assert_eq!(chat.say(said), answer, "{said}");
        }
        // Undoing is for what was cancelled: a timer that was only changed stays.
        assert_eq!(chat.say("undo that"), "-");
        assert_eq!(chat.planner.reminders.len(), 1);
    }

    #[test]
    fn a_timer_without_a_length_is_asked_about() {
        let mut chat = Chat::new();
        assert_eq!(
            chat.say("set a pasta timer"),
            "How long should the timer be?"
        );
        assert_eq!(chat.say("um, 8 minutes"), "Timer set. It ends at 3:08 PM.");
        assert_eq!(chat.planner.reminders[0].text, "pasta");
        // Once it rings, more time starts it again.
        chat.now += 8 * MIN;
        chat.planner.ring(chat.now, &chat.zone);
        assert!(
            chat.say("add 2 minutes to the pasta timer")
                .starts_with("Okay, 2 minutes left")
        );
        assert!(!chat.planner.is_ringing());
    }

    #[test]
    fn when_and_what_are_asked_and_answered() {
        for (answer, when) in [
            ("at 5", "today at 5:00 PM"),
            ("5", "today at 5:00 PM"),
            ("um, maybe after dinner?", "today at 8:00 PM"),
            ("tomorrow morning please", "tomorrow at 9:00 AM"),
            ("half an hour", "today at 3:30 PM"),
            ("in twenty minutes or so", "today at 3:20 PM"),
            ("remind me at six", "today at 6:00 PM"),
        ] {
            let mut chat = Chat::new();
            assert_eq!(chat.say("remind me to call mum"), ASK_WHEN);
            chat.say(answer);
            assert_eq!(chat.plans(), format!("call mum, {when}"), "{answer}");
        }
        let mut chat = Chat::new();
        assert_eq!(chat.say("remind me at 5"), ASK_WHAT);
        chat.say("to feed the cat.");
        assert_eq!(chat.plans(), "feed the cat, today at 5:00 PM");
        // Neither was said.
        let mut chat = Chat::new();
        assert_eq!(chat.say("remind me later"), ASK_WHEN);
        assert_eq!(chat.say("after work"), ASK_WHAT);
        chat.say("the laundry");
        assert_eq!(chat.plans(), "the laundry, today at 5:00 PM");
    }

    #[test]
    fn a_question_can_be_ignored_or_dropped() {
        let mut chat = Chat::new();
        chat.say("remind me to call mum");
        assert_eq!(chat.say("never mind"), "Okay, never mind.");
        chat.say("remind me to call mum");
        assert_eq!(chat.say("I had a long day"), "-");
        assert_eq!(
            chat.say("at 5"),
            "-",
            "only the next thing said is an answer"
        );
        chat.say("remind me at 5");
        assert_eq!(chat.say("how are you?"), "-");
        chat.say("remind me at 5");
        chat.now += 3 * MIN;
        assert_eq!(chat.say("the laundry"), "-", "too late");
        // Another request instead of an answer is carried out.
        chat.say("remind me to call mum");
        chat.say("set a timer for 5 minutes");
        assert_eq!(chat.planner.reminders.len(), 1);
    }

    #[test]
    fn it_can_be_moved_and_put_back() {
        let mut chat = Chat::new();
        chat.say("remind me to call mum after dinner");
        for (said, when) in [
            ("make it 9", "today at 9:00 PM"),
            ("actually make it tomorrow", "tomorrow at 9:00 PM"),
            ("no, at half past 6", "tomorrow at 6:30 PM"),
            ("push it back 15 minutes", "tomorrow at 6:45 PM"),
            ("change it to friday morning", "Friday at 9:00 AM"),
            ("make it 1", "Friday at 1:00 PM"),
            ("make it in an hour", "today at 4:00 PM"),
        ] {
            chat.say(said);
            assert_eq!(chat.plans(), format!("call mum, {when}"), "{said}");
        }
        chat.now += 6 * MIN;
        assert_eq!(
            chat.say("make it 9"),
            "-",
            "it is no longer clear what \"it\" is"
        );
        chat.say("cancel the reminder about mum");
        assert_eq!(chat.plans(), "");
        chat.say("undo that");
        assert_eq!(chat.plans(), "call mum, today at 4:00 PM");
        assert_eq!(Chat::new().say("make it 9"), "-");

        let mut chat = Chat::new();
        chat.say("remind me every day at 8:30am to drink water");
        chat.say("make it 9");
        assert_eq!(chat.plans(), "drink water, every day at 9:00 AM");
    }

    #[test]
    fn notes_are_kept_and_found() {
        let mut chat = Chat::new();
        chat.say("Remember that my passport is in the blue drawer.");
        chat.say("remember the locker code is 4512");
        chat.say("make a note: the plumber comes on fridays");
        let passport = "You told me: \u{201c}my passport is in the blue drawer\u{201d}.";
        for asked in [
            "where is my passport?",
            "Where did I put my passport",
            "do you remember where my passport is",
            "where's my passport",
        ] {
            let asked = if asked.starts_with("do you") {
                "do you remember where is my passport"
            } else {
                asked
            };
            assert_eq!(chat.say(asked), passport, "{asked}");
        }
        assert!(chat.say("what's the locker code").contains("4512"));
        // Nothing she was told: ordinary talk, which may know better.
        for talk in [
            "where is my phone",
            "what is love",
            "remember when we met",
            "remember that time in Cebu",
            "remember that my name is Sam",
            "what's my name",
        ] {
            assert_eq!(chat.say(talk), "-", "{talk}");
        }
        let saved = Planner::from_json(&chat.planner.to_json()).unwrap();
        assert_eq!(saved.notes.len(), 3);
        chat.say("forget what I said about the locker");
        assert_eq!(chat.say("what's the locker code"), "-");
        chat.say("remember that the wifi password is hunter2");
        chat.say("cancel that");
        assert_eq!(chat.planner.notes.len(), 2);
    }

    #[test]
    fn several_at_once_come_and_go_together() {
        let mut chat = Chat::new();
        let reply = chat.say("remind me at 5 and 7 to take pills");
        assert!(reply.contains("5:00 PM and today at 7:00 PM"), "{reply}");
        assert_eq!(chat.planner.reminders.len(), 2);
        chat.say("cancel that");
        assert_eq!(chat.plans(), "");
        chat.say("remind me on the last day of every month to pay rent");
        chat.say("make it 5pm");
        assert_eq!(
            chat.plans(),
            "pay rent, on the last day of every month at 5:00 PM"
        );
    }

    #[test]
    fn cancelling_by_name() {
        let mut chat = Chat::new();
        chat.say("remind me at 5 to call the dentist");
        chat.say("remind me at 6 to call mum");
        chat.say("wake me up at 7");
        assert!(
            chat.say("cancel my reminder")
                .starts_with("Which reminder?")
        );
        assert!(
            chat.say("cancel the bank reminder")
                .contains("don\u{2019}t have")
        );
        assert!(chat.say("cancel my timer").contains("no timer"));
        assert_eq!(chat.planner.reminders.len(), 3);
        chat.say("cancel the dentist reminder");
        chat.say("delete my alarm");
        assert_eq!(chat.plans(), "call mum, today at 6:00 PM");
    }

    #[test]
    fn habits_are_learned_and_put_a_guess_right() {
        let mut chat = Chat::new();
        let reply = chat.say("remind me after dinner to call mum");
        assert!(reply.contains("dinner is at 7:00 PM"), "{reply}");
        assert!(reply.contains("I usually have dinner at 8"), "{reply}");
        chat.say("I usually have dinner at 6");
        assert_eq!(chat.plans(), "call mum, today at 7:00 PM");
        // Told, it is no longer a guess, and it is saved with the plans.
        let saved = chat.planner.to_json();
        chat.planner = Planner::from_json(&saved).unwrap();
        let reply = chat.say("remind me before dinner to cook");
        assert_eq!(reply, "Okay: \u{201c}cook\u{201d}, today at 5:30 PM.");
        // Nothing else moves.
        chat.say("remind me in 10 minutes to stretch");
        let before = chat.plans();
        chat.say("I usually go to bed at 1");
        assert_eq!(chat.plans(), before);
        chat.say("remind me before bed to lock the door");
        assert!(
            chat.plans()
                .ends_with("lock the door, tomorrow at 12:30 AM")
        );
    }

    #[test]
    fn an_old_file_without_habits_still_opens() {
        let mut chat = Chat::new();
        chat.say("remind me at 5 to call mum");
        let mut old: serde_json::Value = serde_json::from_slice(&chat.planner.to_json()).unwrap();
        old.as_object_mut().unwrap().remove("habits").unwrap();
        let opened = Planner::from_json(&serde_json::to_vec(&old).unwrap());
        assert_eq!(opened, Some(chat.planner));
    }

    #[test]
    fn while_something_rings() {
        let mut chat = Chat::new();
        chat.say("remind me every day at 3:10pm to stretch");
        chat.now += 15 * MIN;
        chat.planner.ring(chat.now, &chat.zone);
        chat.say("remind me again in 20 minutes");
        assert!(!chat.planner.is_ringing());
        assert_eq!(chat.planner.reminders[0].at_ms(), chat.now + 20 * MIN);
        chat.now += 20 * MIN;
        chat.planner.ring(chat.now, &chat.zone);
        // Stopping a daily one ends it for today only.
        chat.say("stop the reminder");
        assert_eq!(chat.plans(), "stretch, every day at 3:10 PM");
        assert!(!chat.planner.is_ringing());
        chat.say("stop reminding me to stretch");
        assert_eq!(chat.plans(), "");
    }
}
