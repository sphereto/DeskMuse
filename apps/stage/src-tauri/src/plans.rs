//! Her side of reminders and the to-do list: the saved file, what she says, and what the chat window shows.
//! The rules live in the `planner` crate; this joins it to the computer's clock and time zone and to her memory's key.

use memory::Memory;
use planner::talk::Talk;
use planner::{Kind, Note, Planner, Reminder, Repeat, TimeZone, Todo, clock_text, when_text};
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
    AddTodo {
        text: String,
    },
    TodoDone {
        id: u64,
        done: bool,
    },
    Remove {
        id: u64,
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
    text: String,
    at_ms: u64,
    /// "every other day". Empty for a one-off.
    every: String,
    ringing: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlansView {
    reminders: Vec<ReminderView>,
    todos: Vec<Todo>,
    notes: Vec<Note>,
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
}

impl Plans {
    pub fn open(memory: &Memory) -> Self {
        let mut plans = Self {
            planner: Planner::new(),
            talk: Talk::default(),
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

    pub fn edit(&mut self, memory: &Memory, op: PlanOp, now_ms: u64) -> PlansView {
        let mut problem = None;
        let changed = match op {
            PlanOp::View => false,
            PlanOp::Add {
                text,
                at_ms,
                repeat,
            } => match self.planner.add(Kind::Reminder, &text, at_ms, repeat) {
                Ok(_) => true,
                Err(why) => {
                    problem = Some(why);
                    false
                }
            },
            PlanOp::AddTodo { text } => match self.planner.add_todo(&text) {
                Ok(_) => true,
                Err(why) => {
                    problem = Some(why);
                    false
                }
            },
            PlanOp::TodoDone { id, done } => self.planner.set_todo_done(id, done),
            PlanOp::Remove { id } => self.planner.remove(id),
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
                    text: r.text.clone(),
                    at_ms: r.at_ms(),
                    every: r.repeat.text(r.due_ms, &TimeZone::system()),
                    ringing: r.is_ringing(),
                })
                .collect(),
            todos: self.planner.todos.clone(),
            notes: self.planner.notes.clone(),
            saved: memory.is_saved() && !memory.is_locked(),
            problem,
        }
    }
}
