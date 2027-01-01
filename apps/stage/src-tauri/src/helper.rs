//! Her work as an assistant, joined to the app: what is waiting for a yes, what the AI is working on, her routines and
//! the log. The rules are in the `desk` crate; the engine thread owns this and carries out what it returns.
//!
//! Two promises are kept here. No text of yours goes to a service on the internet, and no file is moved, before you
//! said yes to that very thing. And only your own words lead to anything being done, never what an AI wrote.

use crate::engine::EngineHandle;
use crate::quick::LastPicture;
use desk::log::Saved;
use desk::read;
use desk::steps::{self, Ask, Routine};
use desk::task::{amount, capital};
use desk::tidy::{self, Done, Plan};
use desk::wants::{Place, Source, Task, Want, parse, yes_or_no};
use memory::Memory;
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Manager};

/// Sealed with the same key as her memory: names of files say a lot about someone.
const FILE: &str = "helper.enc";
/// How long a typed or spoken "yes" still means her last question.
const ANSWER_WINDOW_MS: u64 = 2 * 60_000;
/// How long "explain that" can still mean the file you gave her.
const HANDED_LATELY: Duration = Duration::from_secs(10 * 60);
/// A folder with fewer loose files than this is not worth offering to tidy.
const UNTIDY: usize = 5;

/// Which AI answers, as far as handing it a document goes.
#[derive(Clone)]
pub struct Service {
    /// "Anthropic", or the address of another service.
    pub name: String,
    /// It runs on this computer, so nothing leaves it.
    pub local: bool,
}

/// A text on its way to the AI.
pub struct Material {
    pub task: Task,
    /// "notes.pdf", or "the text you copied".
    name: String,
    text: String,
    /// Only the beginning of it.
    cut: bool,
}

impl Material {
    /// The instructions and the message for the AI.
    pub fn request(&self) -> (String, String) {
        (
            self.task.instructions(),
            self.task.message(&self.text, self.cut),
        )
    }
}

/// Something that needs a yes first.
pub enum Deed {
    Send(Material),
    Tidy(Plan),
}

struct Pending {
    id: u64,
    since_ms: u64,
    deed: Deed,
    title: String,
    detail: String,
    yes: &'static str,
}

/// What the AI is working on.
pub struct Job {
    pub task: Task,
    name: String,
}

/// Results of slow work, sent back to the engine thread.
pub enum News {
    /// A file was dropped on her: what she says, and what she could do with it.
    Dropped {
        line: String,
        offer: Option<Want>,
    },
    Read {
        task: Task,
        name: String,
        text: Result<String, String>,
    },
    Planned(Result<Plan, String>),
    Tidied {
        folder: String,
        done: Done,
    },
    PutBack {
        back: usize,
        left: usize,
    },
    /// Something she did, for the log.
    Note(String),
}

/// What the engine does next.
pub enum Next {
    Say(String),
    /// Carry out these commands, one after the other.
    Run(Vec<String>),
    /// Hand this to the AI.
    Send(Material),
}

/// What the panel can ask for.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum HelperOp {
    View,
    Answer { id: u64, yes: bool },
    PutBack,
    AddRoutine { name: String, steps: String },
    RunRoutine { name: String },
    ForgetRoutine { name: String },
    ClearLog,
}

#[derive(Serialize)]
pub struct AskView {
    id: u64,
    title: String,
    detail: String,
    yes: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperView {
    ask: Option<AskView>,
    routines: Vec<Routine>,
    /// Newest first.
    log: Vec<desk::log::Entry>,
    can_put_back: bool,
    problem: Option<String>,
}

impl HelperView {
    pub fn asked(&self) -> Option<u64> {
        self.ask.as_ref().map(|ask| ask.id)
    }
}

#[derive(Default)]
pub struct Helper {
    saved: Saved,
    pending: Option<Pending>,
    /// "Want me to summarize it?", and since when.
    offer: Option<(Want, u64)>,
    pub job: Option<Job>,
    /// The text last allowed to go out, so that a second question about it does not ask again.
    allowed: Option<String>,
    ids: u64,
}

/// Tells whether an app is installed. The Start menu is only read if a sentence needs it.
fn app_finder() -> impl Fn(&str) -> bool {
    let installed = OnceCell::new();
    move |name: &str| {
        let apps = installed.get_or_init(platform_win::apps::installed);
        planner::quick::find_app(name, apps.iter().map(|app| app.name.as_str())).is_some()
    }
}

fn tell(app: &AppHandle, news: News) {
    app.state::<EngineHandle>().news(news);
}

/// What she could do with something that was dropped on her, if anything. Slow for a big folder.
pub fn offer_for(paths: &[PathBuf]) -> Option<Want> {
    let [only] = paths else {
        return None;
    };
    if only.is_dir() {
        let plan = tidy::plan(only, SystemTime::now()).ok()?;
        return (plan.moves.len() >= UNTIDY).then_some(Want::Tidy(Place::Dropped));
    }
    read::suits(only).then_some(Want::Read {
        task: Task::Summarize,
        from: Source::Dropped { sure: true },
    })
}

impl Helper {
    pub fn open(memory: &Memory) -> Self {
        let mut helper = Self::default();
        helper.reload(memory);
        helper
    }

    /// Reads the saved file, if it can be read now.
    pub fn reload(&mut self, memory: &Memory) {
        if self.saved == Saved::default()
            && let Some(saved) = memory
                .load_beside(FILE)
                .and_then(|bytes| Saved::from_json(&bytes))
        {
            self.saved = saved;
        }
    }

    fn save(&self, memory: &Memory) {
        if let Err(e) = memory.save_beside(FILE, &self.saved.to_json()) {
            eprintln!("warning: could not save her log: {e}");
        }
    }

    pub fn note(&mut self, memory: &Memory, now_ms: u64, what: impl Into<String>) {
        self.saved.note(now_ms, what);
        self.save(memory);
    }

    /// What was said, if it is for this. `None` means it is something else.
    pub fn hear(
        &mut self,
        app: &AppHandle,
        memory: &Memory,
        text: &str,
        now_ms: u64,
        service: Option<&Service>,
    ) -> Option<Next> {
        // Only the very next thing said can answer an offer.
        let offer = self.offer.take();
        if let Some(yes) = yes_or_no(text) {
            let lately = |since: u64| now_ms.saturating_sub(since) < ANSWER_WINDOW_MS;
            if let Some(id) = self
                .pending
                .as_ref()
                .filter(|p| lately(p.since_ms))
                .map(|p| p.id)
            {
                return self.answer(app, id, yes);
            }
            if let Some((want, _)) = offer.filter(|(_, since)| lately(*since)) {
                return if yes {
                    self.start(app, want, service)
                } else {
                    Some(Next::Say("Okay.".into()))
                };
            }
            return None;
        }
        let has_app = app_finder();
        if let Some(ask) = steps::parse(text, now_ms, &has_app) {
            return Some(Next::Say(self.about_routines(memory, ask, now_ms)));
        }
        if let Some(routine) = steps::called(text, &self.saved.routines) {
            let (name, steps) = (routine.name.clone(), routine.steps.clone());
            self.note(
                memory,
                now_ms,
                format!("Ran your routine \u{201c}{name}\u{201d}"),
            );
            return Some(Next::Run(steps));
        }
        if let Some(want) = parse(text) {
            return self.start(app, want, service);
        }
        steps::several(text, now_ms, &has_app).map(Next::Run)
    }

    fn about_routines(&mut self, memory: &Memory, ask: Ask, now_ms: u64) -> String {
        match ask {
            Ask::Make(routine) => {
                let (name, count) = (routine.name.clone(), routine.steps.len());
                if !self.saved.learn(routine) {
                    return "I can\u{2019}t keep any more routines. Tell me one to forget.".into();
                }
                self.note(
                    memory,
                    now_ms,
                    format!("Learned the routine \u{201c}{name}\u{201d}"),
                );
                let things = if count == 1 { "thing" } else { "things" };
                format!("Got it! Say \u{201c}{name}\u{201d} and I\u{2019}ll do {count} {things}.")
            }
            Ask::Unknown(part) => {
                format!("I don\u{2019}t know how to do this part: \u{201c}{part}\u{201d}.")
            }
            Ask::BadName(name) => {
                format!("I can\u{2019}t use \u{201c}{name}\u{201d} as a name. Pick another one?")
            }
            Ask::Forget(name) => {
                if self.saved.forget(&name) {
                    self.save(memory);
                    format!("Okay, I forgot \u{201c}{name}\u{201d}.")
                } else {
                    format!("I have no routine called \u{201c}{name}\u{201d}.")
                }
            }
            Ask::List if self.saved.routines.is_empty() => {
                "None yet. Try: when I say study time, open Notepad and set a timer for 25 minutes."
                    .into()
            }
            Ask::List => {
                let names: Vec<&str> = self
                    .saved
                    .routines
                    .iter()
                    .map(|r| r.name.as_str())
                    .collect();
                format!("You have: {}.", names.join(", "))
            }
        }
    }

    /// Gets the text, or works out what would move. The slow part happens on another thread.
    fn start(&mut self, app: &AppHandle, want: Want, service: Option<&Service>) -> Option<Next> {
        let handle = app.clone();
        let say = |line: &str| Some(Next::Say(line.into()));
        match want {
            Want::Read { task, from } => {
                let handed = app.state::<LastPicture>().handed();
                let file = match (from, handed) {
                    (Source::Copied, _) => None,
                    // "Explain that", with nothing in her hands, is about something else.
                    (Source::Dropped { sure: false }, None) => return None,
                    (Source::Dropped { sure: false }, Some((path, since)))
                        if since.elapsed() > HANDED_LATELY || !read::suits(&path) =>
                    {
                        return None;
                    }
                    (Source::Dropped { .. }, None) => {
                        return say(
                            "Drop one file on me first, or copy some text and say \u{201c}summarize what I copied\u{201d}.",
                        );
                    }
                    (Source::Dropped { .. }, Some((path, _))) => Some(path),
                };
                if service.is_none() {
                    return say(
                        "I need an AI for that. You can connect one in Settings, under AI.",
                    );
                }
                if self.job.is_some() {
                    return say("I\u{2019}m still reading the last one. Give me a moment.");
                }
                std::thread::spawn(move || {
                    let (name, text) = match file {
                        Some(path) => (
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                            read::text_of(&path),
                        ),
                        None => (
                            "the text you copied".into(),
                            platform_win::clipboard::text()
                                .map(|text| read::clean(&text))
                                .filter(|text| !text.is_empty())
                                .ok_or_else(|| "There\u{2019}s no text on your clipboard.".into()),
                        ),
                    };
                    tell(&handle, News::Read { task, name, text });
                });
                say("Let me have a look.")
            }
            Want::Tidy(place) => {
                let folder = match place {
                    Place::Downloads => app.path().download_dir().ok(),
                    Place::Desktop => app.path().desktop_dir().ok(),
                    Place::Dropped => app
                        .state::<LastPicture>()
                        .handed()
                        .map(|(path, _)| path)
                        .filter(|path| path.is_dir()),
                };
                let Some(folder) = folder else {
                    return if place == Place::Dropped {
                        say("Drop the folder on me first.")
                    } else {
                        say("I couldn\u{2019}t find that folder.")
                    };
                };
                std::thread::spawn(move || {
                    tell(
                        &handle,
                        News::Planned(tidy::plan(&folder, SystemTime::now())),
                    );
                });
                say("Let me have a look.")
            }
            Want::PutBack => {
                let Some(done) = self.saved.tidied.take() else {
                    return say("There\u{2019}s nothing for me to put back.");
                };
                std::thread::spawn(move || {
                    let (back, left) = tidy::put_back(&done);
                    tell(&handle, News::PutBack { back, left });
                });
                say("Putting them back.")
            }
        }
    }

    fn ask(&mut self, now_ms: u64, deed: Deed, title: String, detail: String, yes: &'static str) {
        self.ids += 1;
        self.pending = Some(Pending {
            id: self.ids,
            since_ms: now_ms,
            deed,
            title,
            detail,
            yes,
        });
    }

    pub fn is_asking(&self) -> bool {
        self.pending.is_some()
    }

    /// The user said yes or no to a question. `None` if it is no longer the question.
    fn answer(&mut self, app: &AppHandle, id: u64, yes: bool) -> Option<Next> {
        let pending = self.pending.take_if(|p| p.id == id)?;
        if !yes {
            return Some(Next::Say(match pending.deed {
                Deed::Send(_) => "Okay, it stays here.".into(),
                Deed::Tidy(_) => "Okay, I\u{2019}ll leave everything where it is.".into(),
            }));
        }
        match pending.deed {
            Deed::Send(material) => Some(Next::Send(material)),
            Deed::Tidy(plan) => {
                let handle = app.clone();
                std::thread::spawn(move || {
                    let done = plan.carry_out();
                    let folder = plan
                        .folder
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    tell(&handle, News::Tidied { folder, done });
                });
                Some(Next::Say("On it!".into()))
            }
        }
    }

    /// Slow work came back.
    pub fn news(
        &mut self,
        memory: &Memory,
        news: News,
        now_ms: u64,
        service: Option<&Service>,
        ask_before_sending: bool,
    ) -> Option<Next> {
        let files = |n: usize| format!("{n} file{}", if n == 1 { "" } else { "s" });
        let line = match news {
            News::Note(what) => {
                self.note(memory, now_ms, what);
                return None;
            }
            News::Dropped { line, offer } => {
                // Reading takes an AI; without one there is nothing to offer.
                let possible =
                    offer.filter(|want| service.is_some() || matches!(want, Want::Tidy(_)));
                match possible {
                    Some(want) => {
                        let question = match want {
                            Want::Tidy(_) => "Want me to tidy it?",
                            _ => "Want me to summarize it?",
                        };
                        self.offer = Some((want, now_ms));
                        format!("{line} {question}")
                    }
                    None => line,
                }
            }
            News::Read { text: Err(why), .. } | News::Planned(Err(why)) => why,
            News::Read {
                task,
                name,
                text: Ok(text),
            } => {
                // The AI may have been switched off meanwhile.
                let service = service?;
                let (part, cut) = read::beginning(&text, task.most_bytes(service.local));
                let material = Material {
                    task,
                    name,
                    text: part.to_string(),
                    cut,
                };
                let known = self.allowed.as_deref() == Some(part);
                if service.local || !ask_before_sending || known {
                    return Some(Next::Send(material));
                }
                let first: String = part.chars().take(160).collect();
                let detail = format!(
                    "{}{}. It begins: \u{201c}{}\u{2026}\u{201d}",
                    capital(&amount(part)),
                    if cut { ", only the first part" } else { "" },
                    first.split_whitespace().collect::<Vec<_>>().join(" ")
                );
                let title = format!("Send {} to {}?", material.name, service.name);
                let line = format!("May I send {} to {}?", material.name, service.name);
                self.ask(now_ms, Deed::Send(material), title, detail, "Send it");
                line
            }
            News::Planned(Ok(plan)) if plan.moves.is_empty() => "It\u{2019}s tidy already!".into(),
            News::Planned(Ok(plan)) => {
                let folder = plan
                    .folder
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let count = files(plan.moves.len());
                let detail = format!(
                    "{}. Folders, shortcuts and files of other kinds stay where they are. Nothing is deleted, and you can undo it.",
                    plan.describe()
                );
                let title = format!("Sort {count} in {folder}?");
                self.ask(now_ms, Deed::Tidy(plan), title, detail, "Sort them");
                format!("I\u{2019}d sort {count} into folders. Shall I?")
            }
            News::Tidied { folder, done } => {
                let (moved, failed) = (done.moved.len(), done.failed);
                if moved > 0 {
                    self.saved.tidied = Some(done);
                    self.note(
                        memory,
                        now_ms,
                        format!("Sorted {} in {folder}", files(moved)),
                    );
                }
                let mut line = if moved > 0 {
                    format!("All tidy! I sorted {}.", files(moved))
                } else {
                    "I couldn\u{2019}t move any of them.".to_string()
                };
                if moved > 0 && failed > 0 {
                    line.push_str(&format!(
                        " {} wouldn\u{2019}t move.",
                        capital(&files(failed))
                    ));
                }
                line
            }
            News::PutBack { back, left } => {
                self.note(memory, now_ms, format!("Put {} back", files(back)));
                if left == 0 {
                    "Everything is back where it was.".into()
                } else {
                    format!(
                        "I put {} back. {} had been moved or replaced since, so I left those.",
                        files(back),
                        capital(&files(left))
                    )
                }
            }
        };
        Some(Next::Say(line))
    }

    /// The AI has been given the text.
    pub fn sent(&mut self, memory: &Memory, now_ms: u64, material: Material, service: &Service) {
        let how_much = amount(&material.text);
        self.note(
            memory,
            now_ms,
            if service.local {
                format!("Read {} ({how_much}) on this PC", material.name)
            } else {
                format!("Sent {} ({how_much}) to {}", material.name, service.name)
            },
        );
        self.allowed = Some(material.text);
        self.job = Some(Job {
            task: material.task,
            name: material.name,
        });
    }

    pub fn edit(
        &mut self,
        app: &AppHandle,
        memory: &Memory,
        op: HelperOp,
        now_ms: u64,
    ) -> (HelperView, Option<Next>) {
        let mut problem = None;
        let mut next = None;
        match op {
            HelperOp::View => {}
            HelperOp::Answer { id, yes } => next = self.answer(app, id, yes),
            HelperOp::PutBack => next = self.start(app, Want::PutBack, None),
            HelperOp::AddRoutine { name, steps } => {
                match steps::make(&name, &steps, now_ms, &app_finder()) {
                    made @ Ask::Make(_) => {
                        next = Some(Next::Say(self.about_routines(memory, made, now_ms)));
                    }
                    wrong => problem = Some(self.about_routines(memory, wrong, now_ms)),
                }
            }
            HelperOp::RunRoutine { name } => {
                if let Some(routine) = self.saved.routines.iter().find(|r| r.name == name) {
                    next = Some(Next::Run(routine.steps.clone()));
                    self.note(
                        memory,
                        now_ms,
                        format!("Ran your routine \u{201c}{name}\u{201d}"),
                    );
                }
            }
            HelperOp::ForgetRoutine { name } => {
                self.saved.forget(&name);
                self.save(memory);
            }
            HelperOp::ClearLog => {
                self.saved.entries.clear();
                self.save(memory);
            }
        }
        let view = HelperView {
            ask: self.pending.as_ref().map(|p| AskView {
                id: p.id,
                title: p.title.clone(),
                detail: p.detail.clone(),
                yes: p.yes,
            }),
            routines: self.saved.routines.clone(),
            log: self.saved.entries.iter().rev().cloned().collect(),
            can_put_back: self.saved.tidied.is_some(),
            problem,
        };
        (view, next)
    }
}

/// A finished piece of reading, for the history window.
#[derive(Serialize, Clone)]
pub struct Written {
    title: String,
    text: String,
}

impl Job {
    /// What she says about the AI's answer, and what there is to read.
    pub fn result(&self, answer: Option<&str>) -> (String, Option<Written>) {
        match answer.and_then(|text| self.task.answer(text)) {
            None => (
                "I couldn\u{2019}t get an answer about it. Try again in a bit?".into(),
                None,
            ),
            Some((line, rest)) => {
                let written = (!rest.is_empty()).then(|| Written {
                    title: format!("{}: {}", self.task.title(), self.name),
                    text: rest,
                });
                (line, written)
            }
        }
    }
}
