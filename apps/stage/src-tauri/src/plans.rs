//! Her side of reminders and the to-do list: the saved file, what she says, and what the chat window shows.
//! The rules live in the `planner` crate; this joins it to the computer's clock and time zone and to her memory's key.

use memory::Memory;
use planner::talk::{Talk, timer_name};
use planner::{
    Kind, Note, Planner, Reminder, Removed, Repeat, TimeZone, Todo, clock_text, when_text,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Sealed with the same key as her memory.
const FILE: &str = "planner.enc";

/// What the panel can ask for.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PlanOp {
    View,
    Add {
        text: String,
        at_ms: u64,
        repeat: Repeat,
    },
    /// A timer without a name is called by its length.
    AddTimer {
        text: String,
        ms: u64,
    },
    AddTodo {
        text: String,
    },
    TodoDone {
        id: u64,
        done: bool,
    },
    AddNote {
        text: String,
    },
    /// New words, and a new time and repeat if those were changed too.
    Change {
        id: u64,
        text: String,
        at_ms: Option<u64>,
        repeat: Option<Repeat>,
    },
    Remove {
        id: u64,
    },
    /// Takes the ticked-off to-dos off the list.
    ClearFinished,
    /// Puts back what was removed last.
    PutBack,
    PauseTimer {
        id: u64,
    },
    ResumeTimer {
        id: u64,
    },
    /// From its full length again.
    RestartTimer {
        id: u64,
    },
    ExtendTimer {
        id: u64,
        ms: u64,
    },
    Done {
        id: u64,
    },
    Snooze {
        id: u64,
        minutes: u32,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderView {
    id: u64,
    kind: Kind,
    text: String,
    at_ms: u64,
    repeat: Repeat,
    /// "every other day". Empty for a one-off.
    every: String,
    ringing: bool,
    /// How long a timer was set for, or 0 if that is not known.
    length_ms: u64,
    /// What a paused timer has left.
    paused_ms: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlansView {
    reminders: Vec<ReminderView>,
    todos: Vec<Todo>,
    notes: Vec<Note>,
    /// What was removed last, if it can be put back: “Milk”, or "3 items".
    removed: Option<String>,
    /// False when nothing will survive quitting (no data folder, or her memory is locked).
    saved: bool,
    problem: Option<String>,
}

/// Something has come due.
pub struct Due {
    pub kind: Kind,
    /// What it is for, e.g. "tea". Empty for a timer or an alarm without a name.
    pub title: String,
    pub more: usize,
    /// How many times it has been said, this time included.
    pub times: u32,
    /// The plain words for it.
    pub line: String,
}

pub struct Plans {
    planner: Planner,
    /// Her side of a conversation about plans.
    talk: Talk,
    /// Removed in the panel last. Only kept while the app runs.
    removed: Removed,
}

impl Plans {
    pub fn open(memory: &Memory) -> Self {
        let mut plans = Self {
            planner: Planner::new(),
            talk: Talk::default(),
            removed: Removed::default(),
        };
        plans.reload(memory);
        plans
    }

    /// Reads the saved file, if it can be read now. What is waiting is said again.
    pub fn reload(&mut self, memory: &Memory) {
        let empty = self.planner.reminders.is_empty()
            && self.planner.todos.is_empty()
            && self.planner.notes.is_empty();
        if !empty {
            return;
        }
        if let Some(saved) = memory
            .load_beside(FILE)
            .and_then(|bytes| Planner::from_json(&bytes))
        {
            self.planner = saved;
            self.planner.restart();
        }
    }

    fn save(&self, memory: &Memory) {
        if let Err(e) = memory.save_beside(FILE, &self.planner.to_json()) {
            eprintln!("warning: could not save reminders: {e}");
        }
    }

    /// How long until something needs saying.
    pub fn until_next(&self, now_ms: u64) -> Option<Duration> {
        self.planner
            .next_ring_ms(&TimeZone::system())
            .map(|at| Duration::from_millis(at.saturating_sub(now_ms)))
    }

    pub fn is_ringing(&self) -> bool {
        self.planner.is_ringing()
    }

    /// Whatever has come due. Each call counts as having said it.
    pub fn ring(&mut self, memory: &Memory, now_ms: u64) -> Option<Due> {
        let due = self.planner.ring(now_ms, &TimeZone::system());
        self.save_if(memory, !due.is_empty());
        Self::describe(&due, now_ms)
    }

    /// What is still ringing, to show it again without counting it.
    pub fn ringing(&self, now_ms: u64) -> Option<Due> {
        let still: Vec<Reminder> = self
            .planner
            .reminders
            .iter()
            .filter(|r| r.is_ringing())
            .cloned()
            .collect();
        Self::describe(&still, now_ms)
    }

    /// Ticks off everything that is ringing, or puts it off. False if nothing was.
    pub fn answer(&mut self, memory: &Memory, snooze: Option<u32>, now_ms: u64) -> bool {
        let answered = self.planner.answer(snooze, now_ms, &TimeZone::system());
        self.save_if(memory, answered);
        answered
    }

    fn save_if(&self, memory: &Memory, changed: bool) {
        if changed {
            self.save(memory);
        }
    }

    fn describe(due: &[Reminder], now_ms: u64) -> Option<Due> {
        // An alarm goes before a reminder that happens to fall on the same minute.
        let first = due.iter().find(|r| r.kind == Kind::Alarm).or(due.first())?;
        // More than a minute late means she was not running at the time.
        let late = now_ms.saturating_sub(first.at_ms()) > 60_000 && first.rung == 1;
        let mut line = match first.kind {
            Kind::Timer if first.text == "Timer" => {
                format!("Time\u{2019}s up on {}!", timer_name(first))
            }
            Kind::Timer => format!("Time\u{2019}s up: {}!", first.text),
            Kind::Reminder => format!("Reminder: {}!", first.text),
            Kind::Alarm => format!("It\u{2019}s {}!", clock_text(now_ms, &TimeZone::system())),
        };
        if late {
            line.push_str(&format!(
                " (That was due {}.)",
                when_text(first.at_ms(), now_ms, &TimeZone::system())
            ));
        }
        if due.len() > 1 {
            line.push_str(&format!(" And {} more.", due.len() - 1));
        }
        let unnamed = matches!(first.text.as_str(), "Timer" | "Alarm");
        Some(Due {
            kind: first.kind,
            title: if unnamed {
                String::new()
            } else {
                first.text.clone()
            },
            more: due.len() - 1,
            times: first.rung,
            line,
        })
    }

    /// The next thing said may answer her own question, so it stays on this PC.
    pub fn is_waiting(&self, now_ms: u64) -> bool {
        self.talk.is_waiting(now_ms)
    }

    /// Carries out a request typed in the chat, returning her answer. `None` means it was ordinary talk.
    pub fn chat(&mut self, memory: &Memory, text: &str, now_ms: u64) -> Option<String> {
        let reply = self
            .talk
            .hear(&mut self.planner, text, now_ms, &TimeZone::system())?;
        self.save(memory);
        Some(reply)
    }

    /// Remembers what was just removed. False if nothing was.
    fn keep(&mut self, gone: Removed) -> bool {
        let any = !gone.is_empty();
        if any {
            self.removed = gone;
        }
        any
    }

    pub fn edit(&mut self, memory: &Memory, op: PlanOp, now_ms: u64) -> PlansView {
        let mut problem = None;
        let mut worked = |result: Result<bool, String>| {
            result.unwrap_or_else(|why| {
                problem = Some(why);
                false
            })
        };
        let changed = match op {
            PlanOp::View => false,
            PlanOp::Add {
                text,
                at_ms,
                repeat,
            } => worked(
                self.planner
                    .add(Kind::Reminder, &text, at_ms, repeat)
                    .map(|_| true),
            ),
            PlanOp::AddTimer { text, ms } => {
                let name = if text.trim().is_empty() {
                    "Timer"
                } else {
                    &text
                };
                let due_ms = now_ms.saturating_add(ms);
                worked(self.planner.add_timer(name, now_ms, due_ms).map(|_| true))
            }
            PlanOp::AddTodo { text } => worked(self.planner.add_todo(&text).map(|_| true)),
            PlanOp::AddNote { text } => worked(self.planner.add_note(&text).map(|_| true)),
            PlanOp::Change {
                id,
                text,
                at_ms,
                repeat,
            } => {
                let found = worked(self.planner.reword(id, &text));
                let old = self.planner.reminders.iter().find(|r| r.id == id);
                if let (true, Some(at), Some(old)) = (found, at_ms, old) {
                    let repeat = repeat.unwrap_or(old.repeat);
                    self.planner.reschedule(id, at, repeat);
                }
                found
            }
            PlanOp::ClearFinished => {
                let gone = self.planner.take_finished();
                self.keep(gone)
            }
            PlanOp::PutBack => {
                let back = std::mem::take(&mut self.removed);
                let any = !back.is_empty();
                self.planner.put_back(back);
                any
            }
            PlanOp::TodoDone { id, done } => self.planner.set_todo_done(id, done),
            PlanOp::Remove { id } => {
                let gone = self.planner.take(id);
                self.keep(gone)
            }
            PlanOp::PauseTimer { id } => self.planner.pause(id, now_ms),
            PlanOp::ResumeTimer { id } => self.planner.resume(id, now_ms),
            PlanOp::RestartTimer { id } => self.planner.restart_timer(id, now_ms),
            PlanOp::ExtendTimer { id, ms } => self.planner.extend(id, now_ms, ms),
            PlanOp::Done { id } => self.planner.done(id, now_ms, &TimeZone::system()),
            PlanOp::Snooze { id, minutes } => self.planner.snooze(id, now_ms, minutes),
        };
        if changed {
            self.save(memory);
        }
        PlansView {
            reminders: self
                .planner
                .reminders
                .iter()
                .map(|r| ReminderView {
                    id: r.id,
                    kind: r.kind,
                    text: r.text.clone(),
                    at_ms: r.at_ms(),
                    repeat: r.repeat,
                    every: r.repeat.text(r.due_ms, &TimeZone::system()),
                    ringing: r.is_ringing(),
                    length_ms: r.length_ms,
                    paused_ms: r.paused_ms,
                })
                .collect(),
            todos: self.planner.todos.clone(),
            notes: self.planner.notes.clone(),
            removed: (!self.removed.is_empty()).then(|| self.removed.name()),
            saved: memory.is_saved() && !memory.is_locked(),
            problem,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3_600_000;
    const NOW: u64 = 1_800_000_000_000;

    /// Sends what the panel sends, as JSON, and gives back what it would show.
    fn press(plans: &mut Plans, op: serde_json::Value) -> serde_json::Value {
        let op = serde_json::from_value(op).expect("the panel's words are understood");
        serde_json::to_value(plans.edit(&Memory::in_memory(), op, NOW)).unwrap()
    }

    #[test]
    fn a_reminder_is_changed_from_the_panel() {
        use serde_json::json;
        let mut plans = Plans::open(&Memory::in_memory());
        let view = press(
            &mut plans,
            json!({"type": "add", "text": "call mum", "atMs": NOW + HOUR, "repeat": "daily"}),
        );
        let id = &view["reminders"][0]["id"];
        // Only the words: a snoozed one keeps its schedule.
        press(
            &mut plans,
            json!({"type": "snooze", "id": id, "minutes": 10}),
        );
        let view = press(
            &mut plans,
            json!({"type": "change", "id": id, "text": "call dad", "atMs": null, "repeat": null}),
        );
        let shown = &view["reminders"][0];
        assert_eq!(shown["text"], "call dad");
        assert_eq!(shown["kind"], "reminder");
        assert_eq!(shown["atMs"], NOW + 10 * 60_000);
        assert_eq!(plans.planner.reminders[0].due_ms, NOW + HOUR);

        let view = press(
            &mut plans,
            json!({"type": "change", "id": id, "text": "call dad", "atMs": NOW + 5 * HOUR,
                "repeat": {"yearly": {"month": 1, "day": 15}}}),
        );
        let shown = &view["reminders"][0];
        assert_eq!(shown["atMs"], NOW + 5 * HOUR);
        assert_eq!(shown["repeat"], json!({"yearly": {"month": 1, "day": 15}}));

        // No words: nothing changes, and it says why.
        let view = press(
            &mut plans,
            json!({"type": "change", "id": id, "text": " ", "atMs": NOW + 9 * HOUR, "repeat": "once"}),
        );
        assert!(view["problem"].is_string());
        assert_eq!(view["reminders"][0]["atMs"], NOW + 5 * HOUR);
    }

    #[test]
    fn a_timer_is_run_from_the_panel() {
        use serde_json::json;
        let mut plans = Plans::open(&Memory::in_memory());
        let view = press(
            &mut plans,
            json!({"type": "addTimer", "text": " ", "ms": 600_000}),
        );
        let id = view["reminders"][0]["id"].clone();
        assert_eq!(view["reminders"][0]["lengthMs"], 600_000);
        press(&mut plans, json!({"type": "pauseTimer", "id": id}));
        let view = press(
            &mut plans,
            json!({"type": "extendTimer", "id": id, "ms": 60_000}),
        );
        assert_eq!(view["reminders"][0]["pausedMs"], 660_000);
        assert!(plans.until_next(NOW).is_none());
        press(&mut plans, json!({"type": "resumeTimer", "id": id}));
        let view = press(&mut plans, json!({"type": "restartTimer", "id": id}));
        assert_eq!(view["reminders"][0]["pausedMs"], json!(null));
        assert_eq!(view["reminders"][0]["atMs"], NOW + 600_000);
    }

    #[test]
    fn what_the_panel_removes_can_be_put_back_once() {
        use serde_json::json;
        let mut plans = Plans::open(&Memory::in_memory());
        press(&mut plans, json!({"type": "addTodo", "text": "Milk"}));
        let view = press(
            &mut plans,
            json!({"type": "addNote", "text": "The key is red"}),
        );
        assert_eq!(view["removed"], json!(null));
        let todo = &view["todos"][0]["id"];
        press(
            &mut plans,
            json!({"type": "todoDone", "id": todo, "done": true}),
        );
        let view = press(&mut plans, json!({"type": "clearFinished"}));
        assert_eq!(view["removed"], "\u{201c}Milk\u{201d}");
        assert_eq!(view["todos"], json!([]));
        let view = press(&mut plans, json!({"type": "putBack"}));
        assert_eq!(view["todos"][0]["done"], true);
        assert_eq!(view["removed"], json!(null));
        let view = press(&mut plans, json!({"type": "putBack"}));
        assert_eq!(view["todos"].as_array().map(Vec::len), Some(1));
    }
}
