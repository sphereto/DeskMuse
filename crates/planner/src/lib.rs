//! Reminders, timers and the to-do list (mate plan, M2).
//!
//! All times are milliseconds since 1970 (UTC). Anything about days and clock times takes a time zone, so the tests
//! can use a fixed one and the app uses the computer's. Saving is the host's job: [`Planner::to_json`] and
//! [`Planner::from_json`].

pub mod dropped;
mod facts;
pub mod loose;
mod mend;
pub mod phrase;
pub mod quick;
mod sums;
pub mod talk;
mod timers;
pub mod times;
pub mod weather;
mod when;

pub use when::{Repeat, clock_text, when_text};

pub use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

/// The longest text kept for one item.
pub const MAX_TEXT: usize = 200;
/// The most reminders, and the most to-dos.
pub const MAX_ITEMS: usize = 200;
/// How long until she says a ringing reminder again, and how many times she says it in all.
pub const NAG_MS: u64 = 5 * 60_000;
pub const NAG_TIMES: u32 = 3;
/// An alarm has to get someone out of bed.
pub const ALARM_NAG_MS: u64 = 60_000;
pub const ALARM_TIMES: u32 = 10;
const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Reminder,
    Timer,
    /// "Wake me up at 7".
    Alarm,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: u64,
    pub kind: Kind,
    pub text: String,
    /// The scheduled time. For a repeating one, the occurrence she is waiting for or ringing about.
    pub due_ms: u64,
    pub repeat: Repeat,
    /// Put off until then. Kept apart from `due_ms` so that snoozing does not move a repeating schedule.
    pub snoozed_ms: Option<u64>,
    /// Times she has said it since it came due. Above zero means it is waiting for "done" or "snooze".
    pub rung: u32,
    /// When she last said it.
    pub rung_ms: u64,
    /// How long a timer was set for. Zero for anything else, and for one saved before this was kept.
    #[serde(default)]
    pub length_ms: u64,
    /// What a paused timer has left.
    #[serde(default)]
    pub paused_ms: Option<u64>,
}

impl Reminder {
    pub fn is_ringing(&self) -> bool {
        self.rung > 0
    }

    /// When it next goes off.
    pub fn at_ms(&self) -> u64 {
        self.snoozed_ms.unwrap_or(self.due_ms)
    }

    /// What a timer has left.
    pub fn left_ms(&self, now_ms: u64) -> u64 {
        self.paused_ms
            .unwrap_or_else(|| self.at_ms().saturating_sub(now_ms))
    }

    /// When she next has something to say about it, if ever.
    fn next_ring_ms(&self, zone: &TimeZone) -> Option<u64> {
        if self.paused_ms.is_some() {
            return None;
        }
        // "Every 30 minutes" goes on without an answer: the next one takes the place of the last.
        if self.rung > 0 && matches!(self.repeat, Repeat::Minutes { .. }) {
            return self.repeat.next_after(self.due_ms, self.rung_ms, zone);
        }
        let (every, times) = match self.kind {
            Kind::Alarm => (ALARM_NAG_MS, ALARM_TIMES),
            Kind::Reminder | Kind::Timer => (NAG_MS, NAG_TIMES),
        };
        match self.rung {
            0 => Some(self.at_ms()),
            n if n < times => Some(self.rung_ms.saturating_add(every)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: u64,
    pub text: String,
    pub done: bool,
}

/// Something to remember: "my passport is in the blue drawer".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: u64,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Planner {
    version: u32,
    next_id: u64,
    pub reminders: Vec<Reminder>,
    pub todos: Vec<Todo>,
    #[serde(default)]
    pub notes: Vec<Note>,
    /// When dinner, bedtime and so on are for the user, as far as they said.
    #[serde(default)]
    pub habits: times::Habits,
}

/// Things taken off the lists, with where they stood, so that they can be put back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Removed {
    reminders: Vec<Reminder>,
    todos: Vec<(usize, Todo)>,
    notes: Vec<(usize, Note)>,
}

impl Removed {
    pub fn is_empty(&self) -> bool {
        self.reminders.is_empty() && self.todos.is_empty() && self.notes.is_empty()
    }

    /// What was removed, in words: the thing itself, or how many.
    pub fn name(&self) -> String {
        let texts: Vec<&str> = (self.reminders.iter().map(|r| r.text.as_str()))
            .chain(self.todos.iter().map(|(_, t)| t.text.as_str()))
            .chain(self.notes.iter().map(|(_, n)| n.text.as_str()))
            .collect();
        match texts[..] {
            [one] => format!("\u{201c}{one}\u{201d}"),
            _ => format!("{} items", texts.len()),
        }
    }
}

/// Takes out what matches, remembering its place in the list.
fn take_out<T>(list: &mut Vec<T>, matches: impl Fn(&T) -> bool) -> Vec<(usize, T)> {
    let (mut out, mut kept) = (Vec::new(), Vec::new());
    for (at, item) in std::mem::take(list).into_iter().enumerate() {
        if matches(&item) {
            out.push((at, item));
        } else {
            kept.push(item);
        }
    }
    *list = kept;
    out
}

/// Trims, joins lines and cuts to [`MAX_TEXT`] characters.
fn tidy(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    one_line.chars().take(MAX_TEXT).collect()
}

impl Planner {
    pub fn new() -> Self {
        Self {
            version: VERSION,
            next_id: 1,
            ..Self::default()
        }
    }

    pub fn from_json(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(bytes)
            .ok()
            .filter(|p| p.version == VERSION)
    }

    pub fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add(
        &mut self,
        kind: Kind,
        text: &str,
        due_ms: u64,
        repeat: Repeat,
    ) -> Result<u64, String> {
        let text = tidy(text);
        if text.is_empty() {
            return Err("say what it is for".into());
        }
        if self.reminders.len() >= MAX_ITEMS {
            return Err("there are too many reminders already".into());
        }
        let id = self.new_id();
        self.reminders.push(Reminder {
            id,
            kind,
            text,
            due_ms,
            repeat,
            snoozed_ms: None,
            rung: 0,
            rung_ms: 0,
            length_ms: 0,
            paused_ms: None,
        });
        self.reminders.sort_by_key(Reminder::at_ms);
        Ok(id)
    }

    pub fn add_timer(&mut self, text: &str, now_ms: u64, due_ms: u64) -> Result<u64, String> {
        let id = self.add(Kind::Timer, text, due_ms, Repeat::Once)?;
        if let Some(r) = self.reminders.iter_mut().find(|r| r.id == id) {
            r.length_ms = due_ms.saturating_sub(now_ms);
        }
        Ok(id)
    }

    /// Changes what a timer has left, and whether it runs. It no longer rings.
    fn set_left(
        &mut self,
        id: u64,
        now_ms: u64,
        change: impl Fn(&Reminder) -> Option<(u64, bool)>,
    ) -> bool {
        let timer = (self.reminders.iter_mut()).find(|r| r.id == id && r.kind == Kind::Timer);
        let Some((r, (left, paused))) = timer.and_then(|r| change(r).map(|to| (r, to))) else {
            return false;
        };
        r.due_ms = now_ms.saturating_add(left);
        r.paused_ms = paused.then_some(left);
        (r.snoozed_ms, r.rung) = (None, 0);
        self.reminders.sort_by_key(Reminder::at_ms);
        true
    }

    /// Stops a running timer where it is. False for one that is ringing or already paused.
    pub fn pause(&mut self, id: u64, now_ms: u64) -> bool {
        self.set_left(id, now_ms, |r| {
            (r.paused_ms.is_none() && !r.is_ringing()).then(|| (r.left_ms(now_ms), true))
        })
    }

    pub fn resume(&mut self, id: u64, now_ms: u64) -> bool {
        self.set_left(id, now_ms, |r| r.paused_ms.map(|left| (left, false)))
    }

    /// Starts a timer again from its full length.
    pub fn restart_timer(&mut self, id: u64, now_ms: u64) -> bool {
        self.set_left(id, now_ms, |r| {
            (r.length_ms > 0).then_some((r.length_ms, false))
        })
    }

    /// Gives a timer more time. One that has ended starts again with just that.
    pub fn extend(&mut self, id: u64, now_ms: u64, more_ms: u64) -> bool {
        self.set_left(id, now_ms, |r| {
            let left = if r.is_ringing() { 0 } else { r.left_ms(now_ms) };
            Some((left.saturating_add(more_ms), r.paused_ms.is_some()))
        })
    }

    /// Takes time off a timer. False if that would leave nothing.
    pub fn shorten(&mut self, id: u64, now_ms: u64, less_ms: u64) -> bool {
        self.set_left(id, now_ms, |r| {
            let left = r
                .left_ms(now_ms)
                .checked_sub(less_ms)
                .filter(|left| *left > 0)?;
            Some((left, r.paused_ms.is_some()))
        })
    }

    pub fn add_todo(&mut self, text: &str) -> Result<u64, String> {
        let text = tidy(text);
        if text.is_empty() {
            return Err("say what it is".into());
        }
        if self.todos.len() >= MAX_ITEMS {
            return Err("the list is full".into());
        }
        let id = self.new_id();
        self.todos.push(Todo {
            id,
            text,
            done: false,
        });
        Ok(id)
    }

    pub fn add_note(&mut self, text: &str) -> Result<u64, String> {
        let text = tidy(text);
        if text.is_empty() {
            return Err("say what to remember".into());
        }
        if self.notes.len() >= MAX_ITEMS {
            return Err("I can\u{2019}t keep any more notes".into());
        }
        let id = self.new_id();
        self.notes.push(Note { id, text });
        Ok(id)
    }

    /// Removes a reminder, a to-do or a note.
    pub fn remove(&mut self, id: u64) -> bool {
        let count = |p: &Self| p.reminders.len() + p.todos.len() + p.notes.len();
        let before = count(self);
        self.reminders.retain(|r| r.id != id);
        self.todos.retain(|t| t.id != id);
        self.notes.retain(|n| n.id != id);
        before != count(self)
    }

    /// Like [`Planner::remove`], keeping what was removed.
    pub fn take(&mut self, id: u64) -> Removed {
        Removed {
            reminders: take_out(&mut self.reminders, |r| r.id == id)
                .into_iter()
                .map(|(_, r)| r)
                .collect(),
            todos: take_out(&mut self.todos, |t| t.id == id),
            notes: take_out(&mut self.notes, |n| n.id == id),
        }
    }

    /// Takes every ticked-off to-do off the list.
    pub fn take_finished(&mut self) -> Removed {
        Removed {
            todos: take_out(&mut self.todos, |t| t.done),
            ..Removed::default()
        }
    }

    /// Puts things back where they were. The lists may have changed meanwhile.
    pub fn put_back(&mut self, removed: Removed) {
        for r in removed.reminders {
            if self.reminders.iter().all(|have| have.id != r.id) {
                self.reminders.push(r);
            }
        }
        self.reminders.sort_by_key(Reminder::at_ms);
        for (at, t) in removed.todos {
            self.todos.insert(at.min(self.todos.len()), t);
        }
        for (at, n) in removed.notes {
            self.notes.insert(at.min(self.notes.len()), n);
        }
    }

    /// Changes the words of a reminder, a to-do or a note.
    pub fn reword(&mut self, id: u64, text: &str) -> Result<bool, String> {
        let text = tidy(text);
        if text.is_empty() {
            return Err("it needs some words".into());
        }
        let old = (self.reminders.iter_mut().map(|r| (r.id, &mut r.text)))
            .chain(self.todos.iter_mut().map(|t| (t.id, &mut t.text)))
            .chain(self.notes.iter_mut().map(|n| (n.id, &mut n.text)))
            .find(|(have, _)| *have == id);
        Ok(match old {
            Some((_, old)) => {
                *old = text;
                true
            }
            None => false,
        })
    }

    pub fn set_todo_done(&mut self, id: u64, done: bool) -> bool {
        match self.todos.iter_mut().find(|t| t.id == id) {
            Some(todo) => {
                todo.done = done;
                true
            }
            None => false,
        }
    }

    /// The reminders she should say now. Each call that returns one counts as having said it.
    pub fn ring(&mut self, now_ms: u64, zone: &TimeZone) -> Vec<Reminder> {
        let mut said = Vec::new();
        for r in &mut self.reminders {
            if let Some(at) = r.next_ring_ms(zone).filter(|at| *at <= now_ms) {
                if r.rung > 0 && matches!(r.repeat, Repeat::Minutes { .. }) {
                    (r.due_ms, r.snoozed_ms, r.rung) = (at, None, 0);
                }
                r.rung += 1;
                r.rung_ms = now_ms;
                said.push(r.clone());
            }
        }
        said
    }

    /// The next moment [`Planner::ring`] will have something.
    pub fn next_ring_ms(&self, zone: &TimeZone) -> Option<u64> {
        self.reminders
            .iter()
            .filter_map(|r| r.next_ring_ms(zone))
            .min()
    }

    /// After a restart, anything still waiting is worth saying again.
    pub fn restart(&mut self) {
        for r in &mut self.reminders {
            if r.is_ringing() && !matches!(r.repeat, Repeat::Minutes { .. }) {
                r.snoozed_ms = Some(r.rung_ms);
                r.rung = 0;
            }
        }
    }

    /// The user dealt with it: a one-off goes away, a repeating one moves on to its next time.
    pub fn done(&mut self, id: u64, now_ms: u64, zone: &TimeZone) -> bool {
        let Some(at) = self.reminders.iter().position(|r| r.id == id) else {
            return false;
        };
        let r = &mut self.reminders[at];
        match r.repeat.next_after(r.due_ms, r.due_ms.max(now_ms), zone) {
            Some(next) => {
                r.due_ms = next;
                r.snoozed_ms = None;
                r.rung = 0;
                self.reminders.sort_by_key(Reminder::at_ms);
            }
            None => {
                self.reminders.remove(at);
            }
        }
        true
    }

    /// Moves it to another time. It no longer rings or waits.
    pub fn reschedule(&mut self, id: u64, due_ms: u64, repeat: Repeat) -> bool {
        let Some(r) = self.reminders.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        (r.due_ms, r.repeat) = (due_ms, repeat);
        (r.snoozed_ms, r.rung, r.paused_ms) = (None, 0, None);
        self.reminders.sort_by_key(Reminder::at_ms);
        true
    }

    pub fn is_ringing(&self) -> bool {
        self.reminders.iter().any(Reminder::is_ringing)
    }

    /// Ticks off everything that is ringing, or puts it off. False if nothing was.
    pub fn answer(&mut self, snooze: Option<u32>, now_ms: u64, zone: &TimeZone) -> bool {
        let ringing: Vec<u64> = self
            .reminders
            .iter()
            .filter(|r| r.is_ringing())
            .map(|r| r.id)
            .collect();
        for id in &ringing {
            match snooze {
                Some(minutes) => self.snooze(*id, now_ms, minutes),
                None => self.done(*id, now_ms, zone),
            };
        }
        !ringing.is_empty()
    }

    pub fn snooze(&mut self, id: u64, now_ms: u64, minutes: u32) -> bool {
        let Some(r) = self.reminders.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        r.snoozed_ms = Some(now_ms + u64::from(minutes.clamp(1, 24 * 60)) * 60_000);
        r.rung = 0;
        true
    }
}

/// A length of time in words, rounded up to the second: "1 hour 5 minutes", "4 minutes 30 seconds".
pub fn duration_text(ms: u64) -> String {
    let total = ms.div_ceil(1000);
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    // Seconds are noise once there are hours to go.
    let shown = [
        (hours, "hour"),
        (minutes, "minute"),
        (if hours == 0 { seconds } else { 0 }, "second"),
    ];
    let parts: Vec<String> = shown
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n} {unit}{}", if *n == 1 { "" } else { "s" }))
        .collect();
    if parts.is_empty() {
        "no time".into()
    } else {
        parts.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;
    const DAY: u64 = 24 * 60 * MIN;

    fn utc() -> TimeZone {
        TimeZone::UTC
    }

    #[test]
    fn a_one_off_rings_nags_three_times_and_goes_when_done() {
        let mut p = Planner::new();
        let id = p
            .add(Kind::Reminder, "  call\n mom ", 10 * MIN, Repeat::Once)
            .unwrap();
        assert_eq!(p.ring(9 * MIN, &utc()), []);
        assert_eq!(p.next_ring_ms(&utc()), Some(10 * MIN));
        assert_eq!(p.ring(10 * MIN, &utc())[0].text, "call mom");
        assert_eq!(p.ring(11 * MIN, &utc()), []);
        assert_eq!(p.ring(15 * MIN, &utc()).len(), 1);
        assert_eq!(p.ring(20 * MIN, &utc()).len(), 1);
        assert_eq!(p.ring(60 * MIN, &utc()), []);
        assert!(p.reminders[0].is_ringing());
        assert!(p.done(id, 61 * MIN, &utc()));
        assert!(p.reminders.is_empty());
    }

    #[test]
    fn snoozing_puts_it_off_without_moving_a_repeat() {
        let mut p = Planner::new();
        let id = p
            .add(Kind::Reminder, "stretch", DAY, Repeat::Daily)
            .unwrap();
        p.ring(DAY, &utc());
        p.snooze(id, DAY, 10);
        assert_eq!(p.ring(DAY + 9 * MIN, &utc()), []);
        assert_eq!(p.ring(DAY + 10 * MIN, &utc()).len(), 1);
        p.done(id, DAY + 11 * MIN, &utc());
        assert_eq!(p.reminders[0].due_ms, 2 * DAY);
        assert!(!p.reminders[0].is_ringing());
    }

    #[test]
    fn a_paused_timer_waits_and_goes_on_with_what_was_left() {
        let mut p = Planner::new();
        let id = p.add_timer("tea", MIN, 11 * MIN).unwrap();
        assert!(p.pause(id, 5 * MIN));
        assert!(!p.pause(id, 6 * MIN));
        assert_eq!(
            (p.next_ring_ms(&utc()), p.reminders[0].left_ms(99 * MIN)),
            (None, 6 * MIN)
        );
        // Through a restart of the app too.
        let mut p = Planner::from_json(&p.to_json()).unwrap();
        p.restart();
        assert_eq!(p.ring(500 * MIN, &utc()), []);
        assert!(p.extend(id, 500 * MIN, MIN));
        assert!(p.resume(id, 600 * MIN));
        assert!(!p.resume(id, 600 * MIN));
        assert_eq!(p.next_ring_ms(&utc()), Some(607 * MIN));
        assert!(!p.shorten(id, 600 * MIN, 7 * MIN));
        assert!(p.shorten(id, 600 * MIN, 2 * MIN));
        assert_eq!(p.ring(605 * MIN, &utc()).len(), 1);
        // Two more minutes after it rang, and from the start.
        assert!(!p.pause(id, 605 * MIN));
        assert!(p.extend(id, 606 * MIN, 2 * MIN));
        assert_eq!(p.next_ring_ms(&utc()), Some(608 * MIN));
        assert!(p.restart_timer(id, 607 * MIN));
        assert_eq!(p.next_ring_ms(&utc()), Some(617 * MIN));
        let other = p.add(Kind::Reminder, "x", MIN, Repeat::Once).unwrap();
        assert!(!p.pause(other, 0));
    }

    #[test]
    fn timers_saved_before_pausing_existed_still_open() {
        let mut p = Planner::new();
        p.add_timer("tea", 0, MIN).unwrap();
        let mut old: serde_json::Value = serde_json::from_slice(&p.to_json()).unwrap();
        let timer = old["reminders"][0].as_object_mut().unwrap();
        timer.remove("lengthMs");
        timer.remove("pausedMs");
        let p = Planner::from_json(old.to_string().as_bytes()).unwrap();
        assert_eq!(p.next_ring_ms(&utc()), Some(MIN));
    }

    #[test]
    fn missed_repeats_ring_once_and_move_to_the_future() {
        let mut p = Planner::new();
        let id = p.add(Kind::Reminder, "water", DAY, Repeat::Daily).unwrap();
        assert_eq!(p.ring(5 * DAY + MIN, &utc()).len(), 1);
        p.done(id, 5 * DAY + MIN, &utc());
        assert_eq!(p.reminders[0].due_ms, 6 * DAY);
    }

    #[test]
    fn something_still_waiting_is_said_again_after_a_restart() {
        let mut p = Planner::new();
        p.add(Kind::Reminder, "tea", MIN, Repeat::Once).unwrap();
        for t in [1, 6, 11] {
            p.ring(t * MIN, &utc());
        }
        let mut again = Planner::from_json(&p.to_json()).unwrap();
        again.restart();
        assert_eq!(again.ring(100 * MIN, &utc()).len(), 1);
    }

    #[test]
    fn every_half_hour_goes_on_unanswered_and_keeps_quiet_at_night() {
        let mut p = Planner::new();
        let repeat = Repeat::Minutes {
            every: 30,
            from: 8 * 60,
            to: 22 * 60,
        };
        p.add(Kind::Reminder, "water", DAY + 9 * 60 * MIN, repeat)
            .unwrap();
        let rang: Vec<u64> = (DAY / MIN..2 * DAY / MIN + 9 * 60)
            .filter(|m| !p.ring(m * MIN, &utc()).is_empty())
            .map(|m| m - DAY / MIN)
            .collect();
        assert_eq!(rang[..3], [540, 570, 600]);
        assert!(rang.iter().all(|m| (480..=1320).contains(&(m % 1440))));
        assert!(
            rang.contains(&(1440 + 480)),
            "it starts again in the morning"
        );
        assert_eq!(p.reminders.len(), 1);
    }

    #[test]
    fn lengths_of_time_read_naturally() {
        assert_eq!(duration_text(1), "1 second");
        assert_eq!(duration_text(270_000), "4 minutes 30 seconds");
        assert_eq!(duration_text(3_900_000), "1 hour 5 minutes");
    }

    #[test]
    fn the_to_do_list() {
        let mut p = Planner::new();
        assert!(p.add_todo("  ").is_err());
        let id = p.add_todo("milk").unwrap();
        assert!(p.set_todo_done(id, true));
        assert!(p.todos[0].done);
        assert!(p.remove(id));
        assert!(!p.remove(id));
    }

    #[test]
    fn what_was_removed_goes_back_to_its_place() {
        let mut p = Planner::new();
        let ids: Vec<u64> = ["milk", "eggs", "bread"]
            .map(|t| p.add_todo(t).unwrap())
            .to_vec();
        let before = p.todos.clone();
        let gone = p.take(ids[1]);
        assert_eq!(gone.name(), "\u{201c}eggs\u{201d}");
        assert_eq!(p.todos.len(), 2);
        p.put_back(gone);
        assert_eq!(p.todos, before);

        p.set_todo_done(ids[0], true);
        p.set_todo_done(ids[2], true);
        let before = p.todos.clone();
        let gone = p.take_finished();
        assert_eq!(gone.name(), "2 items");
        assert_eq!(p.todos.len(), 1);
        p.put_back(gone);
        assert_eq!(p.todos, before);
        assert!(p.take(999).is_empty());

        // Shorter than it was: the end will do.
        let gone = p.take(ids[2]);
        p.remove(ids[0]);
        p.remove(ids[1]);
        p.put_back(gone);
        assert_eq!(p.todos[0].text, "bread");
    }

    #[test]
    fn rewording_keeps_the_time() {
        let mut p = Planner::new();
        let id = p
            .add(Kind::Reminder, "call mum", MIN, Repeat::Daily)
            .unwrap();
        assert_eq!(p.reword(id, "  call \n dad "), Ok(true));
        assert_eq!(
            (p.reminders[0].text.as_str(), p.reminders[0].due_ms),
            ("call dad", MIN)
        );
        assert!(p.reword(id, " ").is_err());
        assert_eq!(p.reword(999, "x"), Ok(false));
        let note = p.add_note("the key is blue").unwrap();
        assert_eq!(p.reword(note, "the key is red"), Ok(true));
        assert_eq!(p.notes[0].text, "the key is red");
    }

    #[test]
    fn an_alarm_calls_every_minute_and_gives_up_in_the_end() {
        let mut p = Planner::new();
        p.add(Kind::Alarm, "Alarm", MIN, Repeat::Once).unwrap();
        let calls = (1..60)
            .filter(|m| !p.ring(m * MIN, &utc()).is_empty())
            .count();
        assert_eq!(calls, ALARM_TIMES as usize);
        assert!(Planner::from_json(&p.to_json()).is_some());
    }
}
