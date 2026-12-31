//! Her side of reminders and the to-do list: the saved file, what she says, and what the chat window shows.
//! The rules live in the `planner` crate; this joins it to the computer's clock and time zone and to her memory's key.

use memory::Memory;
use planner::phrase::{self, Request};
use planner::{
    Kind, Planner, Reminder, Repeat, TimeZone, Todo, clock_text, duration_text, when_text,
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
    repeat: Repeat,
    ringing: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlansView {
    reminders: Vec<ReminderView>,
    todos: Vec<Todo>,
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
    /// The last thing added from the chat, for "cancel that".
    last_added: Option<u64>,
}

impl Plans {
    pub fn open(memory: &Memory) -> Self {
        let mut plans = Self {
            planner: Planner::new(),
            last_added: None,
        };
        plans.reload(memory);
        plans
    }

    /// Reads the saved file, if it can be read now. What is waiting is said again.
    pub fn reload(&mut self, memory: &Memory) {
        let empty = self.planner.reminders.is_empty() && self.planner.todos.is_empty();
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
            .next_ring_ms()
            .map(|at| Duration::from_millis(at.saturating_sub(now_ms)))
    }

    pub fn is_ringing(&self) -> bool {
        self.planner.reminders.iter().any(|r| r.is_ringing())
    }

    /// Whatever has come due. Each call counts as having said it.
    pub fn ring(&mut self, memory: &Memory, now_ms: u64) -> Option<Due> {
        let due = self.planner.ring(now_ms);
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
        let ringing: Vec<u64> = self
            .planner
            .reminders
            .iter()
            .filter(|r| r.is_ringing())
            .map(|r| r.id)
            .collect();
        for id in &ringing {
            match snooze {
                Some(minutes) => self.planner.snooze(*id, now_ms, minutes),
                None => self.planner.done(*id, now_ms, &TimeZone::system()),
            };
        }
        self.save_if(memory, !ringing.is_empty());
        !ringing.is_empty()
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

    /// Carries out a request typed in the chat, returning her answer. `None` means it was ordinary talk.
    pub fn chat(&mut self, memory: &Memory, text: &str, now_ms: u64) -> Option<String> {
        let reply = match phrase::parse(text, now_ms, &TimeZone::system())? {
            // Without anything ringing these are just words.
            Request::Done | Request::Snooze(_) if !self.is_ringing() => return None,
            Request::Done => {
                self.answer(memory, None, now_ms);
                "Good. Ticked off.".to_string()
            }
            Request::Snooze(minutes) => {
                self.answer(memory, Some(minutes), now_ms);
                let plural = if minutes == 1 { "" } else { "s" };
                format!("Okay, I\u{2019}ll say it again in {minutes} minute{plural}.")
            }
            Request::Remind {
                text,
                due_ms,
                repeat,
                alarm,
            } => {
                let when = match repeat {
                    Repeat::Once => when_text(due_ms, now_ms, &TimeZone::system()),
                    Repeat::Daily => {
                        format!("every day at {}", clock_text(due_ms, &TimeZone::system()))
                    }
                    Repeat::Weekdays => format!(
                        "every weekday at {}",
                        clock_text(due_ms, &TimeZone::system())
                    ),
                    Repeat::Weekly => {
                        format!(
                            "every week, starting {}",
                            when_text(due_ms, now_ms, &TimeZone::system())
                        )
                    }
                };
                let kind = if alarm { Kind::Alarm } else { Kind::Reminder };
                match self.planner.add(kind, &text, due_ms, repeat) {
                    Ok(id) => {
                        self.last_added = Some(id);
                        if alarm {
                            format!(
                                "I\u{2019}ll wake you {when}. Leave the PC on and awake for me, okay?"
                            )
                        } else {
                            format!("Okay: \u{201c}{text}\u{201d}, {when}.")
                        }
                    }
                    Err(why) => format!("I couldn\u{2019}t: {why}."),
                }
            }
            Request::Timer { text, due_ms } => {
                match self.planner.add(Kind::Timer, &text, due_ms, Repeat::Once) {
                    Ok(id) => {
                        self.last_added = Some(id);
                        format!(
                            "Timer set. It ends at {}.",
                            clock_text(due_ms, &TimeZone::system())
                        )
                    }
                    Err(why) => format!("I couldn\u{2019}t: {why}."),
                }
            }
            Request::Todo(item) => match self.planner.add_todo(&item) {
                Ok(id) => {
                    self.last_added = Some(id);
                    format!("Added \u{201c}{item}\u{201d} to your list.")
                }
                Err(why) => format!("I couldn\u{2019}t: {why}."),
            },
            Request::Undo => match self.last_added.take() {
                Some(id) if self.planner.remove(id) => "Okay, I took it off.".to_string(),
                _ => return None,
            },
            Request::Show => self.summary(now_ms),
            Request::TimeLeft => self.time_left(now_ms),
            Request::Unclear(question) => question.to_string(),
        };
        self.save(memory);
        Some(reply)
    }

    /// How long each running timer has to go, soonest first.
    fn time_left(&self, now_ms: u64) -> String {
        let left: Vec<String> = self
            .planner
            .reminders
            .iter()
            .filter(|r| r.kind == Kind::Timer && !r.is_ringing())
            .take(3)
            .map(|r| {
                let time = duration_text(r.at_ms().saturating_sub(now_ms));
                // A timer without a name is stored as "Timer".
                if r.text == "Timer" {
                    format!("{time} left")
                } else {
                    format!("{time} left on {}", r.text)
                }
            })
            .collect();
        if left.is_empty() {
            "There\u{2019}s no timer running.".into()
        } else {
            format!("{}.", left.join(", "))
        }
    }

    /// A short answer to "what's on my list?"; the panel has everything.
    fn summary(&self, now_ms: u64) -> String {
        let mut parts: Vec<String> = self
            .planner
            .reminders
            .iter()
            .take(3)
            .map(|r| {
                format!(
                    "{} {}",
                    r.text,
                    when_text(r.at_ms(), now_ms, &TimeZone::system())
                )
            })
            .collect();
        let todos: Vec<&str> = self
            .planner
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
            line =
                line.chars().take(180).collect::<String>() + "\u{2026} (the rest is under Plans)";
        }
        format!("You have: {line}.")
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
                    repeat: r.repeat,
                    ringing: r.is_ringing(),
                })
                .collect(),
            todos: self.planner.todos.clone(),
            saved: memory.is_saved() && !memory.is_locked(),
            problem,
        }
    }
}
