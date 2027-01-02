//! The engine thread: owns the brain, sleeps until she next needs to decide something, and tells the Stage
//! what she is doing. It keeps running when the Stage window is closed (ADR-0003: the engine is authoritative,
//! the Stage is only her body).
//!
//! There is no polling. The thread waits on a channel with a timeout equal to "time until the brain's next
//! deadline", so it wakes up exactly when something changes or when the Stage asks for something.

use crate::helper::{Helper, HelperOp, HelperView, News, Next, Service};
use crate::perception::Places;
use crate::plans::{self, PlanOp, PlansView};
use brain::life::{self, Loaded};
use brain::{ActivitiesProfile, BodyView, Brain, Event, Floor, Side};
use heart::{Doing, Heart, Lines};
use memory::Memory;
use memory::vault::KeyKeeper;
use planner::loose::{INSTRUCTIONS, Reading, needs_help, read_answer};
use planner::quick::{Hide, Sit};
use planner::{Kind, TimeZone};
use provider::ai::{Ai, Begin, Skip};
use provider::budget::{Budget, BudgetConfig, Status};
use provider::http::HttpProvider;
use provider::mock::MockProvider;
use provider::prompt::{Moment, Persona};
use provider::settings::Settings;
use provider::setup::{self, Setup};
use provider::{Provider, ProviderError, Reply, Request};
use serde::{Deserialize, Serialize};
use sim::SimProfile;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

// The default character's data is baked into the program for now. Loading characters from disk comes with the
// character pack work (ADR-0032).
const SIM_JSON: &str = include_str!("../../../../characters/koharu/profile/simulation.json");
const ACTIVITIES_JSON: &str = include_str!("../../../../characters/koharu/profile/activities.json");

/// What the Stage reports about the user's hands on her. Positions are Stage pixels; `y` is height above the floor.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BodyEvent {
    /// The user picked her up (pressed on her and moved far enough to count as a drag).
    Grab { x: f64 },
    /// The user let go, maybe at the side of a window, or on the top edge of the window `on`.
    Drop {
        x: f64,
        y: f64,
        #[serde(default)]
        behind: Option<Behind>,
        #[serde(default)]
        on: Option<u64>,
    },
    /// A press on her that did not turn into a drag.
    Poke,
    /// The user stroked her head (detected by the Stage).
    Pat,
    /// The pointer came within peeking distance of her (or left it again).
    PointerNear { near: bool },
}

/// The side of a window she was let go at, and how far her head is above her feet.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Behind {
    window_id: u64,
    side: Side,
    head: f64,
}

/// Her words for something that is due, and how hard she knocks.
struct Call {
    line: String,
    times: u32,
    alarm: bool,
}

/// What the Stage shows when something is due. `None` in its place means it has been dealt with.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct DueView {
    kind: Kind,
    title: String,
    more: usize,
    times: u32,
}

/// What the Stage is told about the user, so that she can fit in.
#[derive(Debug, Serialize, Clone, Copy, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Presence {
    doing: Doing,
    /// It is the middle of the night.
    late: bool,
    /// Nobody has touched the PC for a little while.
    away: bool,
}

/// From when she fills the screen until she speaks: she has to vanish and come up first.
const ENTRANCE: Duration = Duration::from_millis(1100);
/// Without input for this long, late at night, she may nod off.
const DOZE_AFTER_MS: u64 = 2 * 60_000;

/// Nobody at the PC for this long: she goes behind a window, to look out when they are back.
const HIDE_AFTER_MS: u64 = 10 * 60_000;
/// Then she looks out for this long before she goes back to her place.
const PEEK_FOR: Duration = Duration::from_secs(7);
/// How long the user gets to read that she is off to hide.
const COUNT_DOWN: Duration = Duration::from_millis(3200);
/// How long she waits to be found before she gives a hint, and another.
const HINT_EVERY: Duration = Duration::from_secs(30);

/// Her hiding behind windows, as far as it is not her body's business.
#[derive(Default)]
struct Hiding {
    /// Where to go back to, when she went by herself.
    home: Option<(f64, f64)>,
    /// Somebody is back: until when she looks out.
    until: Option<Instant>,
    /// She tried to since the user left.
    tried: bool,
    hint_at: Option<Instant>,
    /// Hide and seek: she has said so, and goes at this moment. Her words would give her away.
    seek_at: Option<Instant>,
}

/// What the rest of the app can ask the engine to do.
enum Command {
    Body(BodyEvent),
    /// The window edges she could sit on changed.
    Surfaces(Places),
    /// The program is quitting: save her life now, then answer.
    Shutdown {
        reply: Sender<()>,
    },
    /// The user typed something to her in the chat window. The answer arrives as a `said` event.
    Chat {
        text: String,
    },
    /// Something to say that arrived late, such as the weather.
    Say {
        line: String,
    },
    /// The user answered what is due: ticked off, or put off for some minutes.
    Due {
        snooze: Option<u32>,
    },
    /// She has filled the screen and now says what is due.
    Call(Call),
    /// The AI worker finished a question (successfully or not).
    ChatReply {
        user: String,
        result: Result<Reply, ProviderError>,
    },
    /// The memory browser: look at what she remembers, or change it.
    Memory {
        op: MemoryOp,
        reply: Sender<MemoryView>,
    },
    /// The history window: read the transcript, or delete from it.
    History {
        op: HistoryOp,
        reply: Sender<HistoryView>,
    },
    /// Reminders and the to-do list: look, or change something.
    Plans {
        op: PlanOp,
        reply: Sender<PlansView>,
    },
    /// Slow work of hers as an assistant came back.
    News(News),
    /// The panel's Assistant page.
    Helper {
        op: HelperOp,
        reply: Sender<HelperView>,
    },
    /// Her behaviour switches changed (see `Mode`).
    Mode(Mode),
    /// The AI settings changed: build the provider again.
    Reconfigure,
    /// The chat window wants to show the AI state and the budget meter.
    AiStatus {
        reply: Sender<AiView>,
    },
    /// A Stage came up (or was resized) and reports how much floor it has. Answer with where she is.
    Attach {
        floor: Floor,
        reply: Sender<BodyView>,
    },
}

/// A handle for talking to the engine thread. Cheap to share between threads.
pub struct EngineHandle {
    commands: Sender<Command>,
    /// Set by the engine thread while the windows matter (she is held, falling or sitting on one). The window
    /// watcher looks often while this is set and rarely otherwise.
    fast_surfaces: Arc<AtomicBool>,
}

impl EngineHandle {
    /// Passes on the current window edges. Does not wait.
    pub fn set_surfaces(&self, places: Places) {
        let _ = self.commands.send(Command::Surfaces(places));
    }

    pub fn wants_fast_surfaces(&self) -> bool {
        self.fast_surfaces.load(Ordering::Relaxed)
    }

    /// Passes on something the user did to her. Does not wait: the answer arrives as an `engine-event`.
    pub fn body_event(&self, event: BodyEvent) -> Result<(), String> {
        self.commands
            .send(Command::Body(event))
            .map_err(|_| "the engine has stopped".to_string())
    }

    /// Passes on something the user said to her. Does not wait: her answer arrives as a `said` event
    /// (and, when she has a body, as an `engine-event` with the same text as a subtitle).
    pub fn say(&self, line: String) -> Result<(), String> {
        self.commands
            .send(Command::Say { line })
            .map_err(|_| "the engine has stopped".to_string())
    }

    pub fn answer_due(&self, snooze: Option<u32>) -> Result<(), String> {
        self.commands
            .send(Command::Due { snooze })
            .map_err(|_| "the engine has stopped".to_string())
    }

    pub fn chat(&self, text: String) -> Result<(), String> {
        self.commands
            .send(Command::Chat { text })
            .map_err(|_| "the engine has stopped".to_string())
    }

    /// Looks at or edits reminders and to-dos. Blocks for a moment.
    pub fn plans(&self, op: PlanOp) -> Result<PlansView, String> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .send(Command::Plans { op, reply })
            .map_err(|_| "the engine has stopped".to_string())?;
        answer
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "the engine did not answer".to_string())
    }

    /// Passes on finished work. Does not wait.
    pub fn news(&self, news: News) {
        let _ = self.commands.send(Command::News(news));
    }

    pub fn helper(&self, op: HelperOp) -> Result<HelperView, String> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .send(Command::Helper { op, reply })
            .map_err(|_| "the engine has stopped".to_string())?;
        answer
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "the engine did not answer".to_string())
    }

    /// Presses the button for whatever she is asking (for the test script).
    pub fn allow(&self) -> Result<(), String> {
        let id = self
            .helper(HelperOp::View)?
            .asked()
            .ok_or("she is not asking anything")?;
        self.helper(HelperOp::Answer { id, yes: true }).map(drop)
    }

    /// Applies the behaviour switches. Does not wait.
    pub fn set_mode(&self, mode: Mode) -> Result<(), String> {
        self.commands
            .send(Command::Mode(mode))
            .map_err(|_| "the engine has stopped".to_string())
    }

    /// Tells the engine to rebuild its AI from the current settings. Does not wait.
    pub fn reconfigure(&self) -> Result<(), String> {
        self.commands
            .send(Command::Reconfigure)
            .map_err(|_| "the engine has stopped".to_string())
    }

    /// Looks at or edits her memory and returns how it looks afterwards. Blocks for a moment.
    pub fn memory(&self, op: MemoryOp) -> Result<MemoryView, String> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .send(Command::Memory { op, reply })
            .map_err(|_| "the engine has stopped".to_string())?;
        answer
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "the engine did not answer".to_string())
    }

    pub fn history(&self, op: HistoryOp) -> Result<HistoryView, String> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .send(Command::History { op, reply })
            .map_err(|_| "the engine has stopped".to_string())?;
        answer
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "the engine did not answer".to_string())
    }

    /// What the budget meter shows. Blocks for a moment while the engine thread answers.
    pub fn ai_status(&self) -> Result<AiView, String> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .send(Command::AiStatus { reply })
            .map_err(|_| "the engine has stopped".to_string())?;
        answer
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "the engine did not answer".to_string())
    }

    /// Saves her life and waits (briefly) until that is done. Called when the program quits.
    pub fn shutdown(&self) {
        let (reply, answer) = mpsc::channel();
        if self.commands.send(Command::Shutdown { reply }).is_ok() {
            let _ = answer.recv_timeout(Duration::from_secs(2));
        }
    }

    /// Reports the floor and returns the body's current state. Blocks for a moment while the engine thread answers.
    pub fn attach(&self, floor: Floor) -> Result<BodyView, String> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .send(Command::Attach { floor, reply })
            .map_err(|_| "the engine has stopped".to_string())?;
        answer
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "the engine did not answer".to_string())
    }
}

/// Starts the engine thread. Fails (with a readable message) if the character data does not validate.
pub fn spawn(app: AppHandle) -> Result<EngineHandle, String> {
    let sim_profile = SimProfile::from_json(SIM_JSON).map_err(|e| e.to_string())?;
    let activities =
        ActivitiesProfile::from_json(ACTIVITIES_JSON, &sim_profile).map_err(|e| e.to_string())?;
    let fixed_seed: Option<u64> = std::env::var("COMPANION_SEED")
        .ok()
        .and_then(|s| s.parse().ok());
    let seed = fixed_seed.unwrap_or_else(clock_seed);
    // A fixed seed means a development or test run: those never read or write her saved life.
    let life_path = if fixed_seed.is_some() {
        None
    } else {
        life_path(&app)
    };
    // The spend ledger sits next to her life and follows the same rule.
    let budget_path = life_path.as_ref().map(|p| p.with_file_name("budget.json"));
    let settings_file = settings_path(&app, fixed_seed.is_some());
    // Until a Stage reports the real screen, assume a common one. The first attach replaces it.
    let floor = Floor::new(0.0, 1600.0);
    let mode = Mode::from_vars(&current_settings(settings_file.as_deref()));
    let (mut brain, base_ms) = start_brain(
        &sim_profile,
        &activities,
        seed,
        floor,
        life_path.as_deref(),
        mode,
    );
    let persist = life_path.map(|path| Persist { path, activities });
    let (commands, inbox) = mpsc::channel();
    // Building the AI again (after the settings changed) must give the same result as the first time, so the
    // engine thread is handed this recipe instead of a finished AI only.
    let rebuild: Rebuild = {
        let commands = commands.clone();
        let settings_file = settings_file.clone();
        Box::new(move || {
            let vars = current_settings(settings_file.as_deref());
            build_ai(&commands, budget_path.as_deref(), &vars)
        })
    };
    // Her memory sits beside the settings and follows the same rule: a development run with a fixed seed keeps it only
    // in memory unless `COMPANION_DATA_DIR` says where to put it.
    let memory = match settings_file.as_ref().and_then(|path| path.parent()) {
        Some(dir) => Memory::open(dir, Box::new(WindowsKeeper)),
        None => Memory::in_memory(),
    };
    if memory.is_locked() {
        eprintln!("warning: her saved memory could not be opened; it is left as it is");
    }
    let plans = plans::Plans::open(&memory);
    let helper = Helper::open(&memory);
    let mut services = Services {
        rebuild,
        plans,
        helper,
        memory,
        heart: None,
        big_reminders: true,
        notices: true,
        ask_before_sending: true,
        settings_file: settings_file.clone(),
    };
    app.manage(SettingsFile(settings_file));
    let fast_surfaces = Arc::new(AtomicBool::new(false));
    let fast_for_thread = fast_surfaces.clone();

    thread::Builder::new()
        .name("engine".into())
        .spawn(move || {
            run(
                &mut brain,
                &inbox,
                &app,
                &fast_for_thread,
                base_ms,
                persist,
                &mut services,
            )
        })
        .map_err(|e| e.to_string())?;
    if crate::logging() {
        eprintln!("[engine] started (seed {seed})");
    }
    Ok(EngineHandle {
        commands,
        fast_surfaces,
    })
}

const PERSONA_JSON: &str = include_str!("../../../../characters/koharu/profile/persona.json");

/// Everything the engine thread needs to use an AI provider: the decision logic, the worker's mailbox and where the
/// ledger is saved.
struct AiState {
    ai: Ai,
    jobs: Sender<Request>,
    budget_path: Option<PathBuf>,
    service: Service,
}

/// What the chat window's footer shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiView {
    /// False when no provider is configured: she answers from her own lines only.
    enabled: bool,
    provider: String,
    status: Option<Status>,
}

type Rebuild = Box<dyn Fn() -> Option<AiState> + Send>;

/// Where `settings.json` lives (if anywhere), for the settings commands.
pub struct SettingsFile(pub Option<PathBuf>);

/// Every `COMPANION_*` setting in force: the saved settings (with the key from the secret store), overridden by
/// environment variables of the same names (handy for development; they win so a test run is predictable).
pub fn current_settings(path: Option<&std::path::Path>) -> HashMap<String, String> {
    let settings = path.map(Settings::load).unwrap_or_default();
    let key = platform_win::credential::read(provider::settings::KEY_NAME)
        .ok()
        .flatten();
    let mut vars = settings.to_vars(key.as_deref());
    for (name, value) in std::env::vars() {
        if name.starts_with("COMPANION_") {
            vars.insert(name, value);
        }
    }
    vars
}

/// How she behaves on the desktop. Both are off unless switched on (ADR-0036).
#[derive(Debug, Clone, Copy)]
pub struct Mode {
    /// The discontinued life simulation: she wanders, rests and sleeps on her own.
    pub life: bool,
    /// Letting go of her drops her to the taskbar or a window.
    pub gravity: bool,
}

impl Mode {
    fn from_vars(vars: &HashMap<String, String>) -> Self {
        let on = |name: &str| {
            matches!(
                vars.get(name).map(String::as_str),
                Some("on" | "1" | "true" | "yes")
            )
        };
        Self {
            life: on("COMPANION_LIFE"),
            gravity: on("COMPANION_GRAVITY"),
        }
    }
}

/// What the memory browser can ask for.
pub enum MemoryOp {
    View,
    Forget(u64),
    /// Something coming up in the user's life.
    ForgetComing(u64),
    Restore(u64),
    ForgetAll,
    /// Show the key to write down.
    RecoveryKey,
    /// Open a locked memory with that key.
    Unlock(String),
}

/// What the history window can ask for.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum HistoryOp {
    /// A page of exchanges from before a moment, all of them or the ones with these words.
    Read { before_ms: u64, words: String },
    /// Delete the exchange that began with these words, said between two moments.
    Forget {
        from_ms: u64,
        until_ms: u64,
        user: String,
    },
    /// Delete every exchange. What she learned from them stays.
    Clear,
}

#[derive(Serialize)]
pub struct HistoryView {
    turns: Vec<TurnView>,
    /// There are older ones.
    more: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FactView {
    id: u64,
    kind: String,
    sentence: String,
    archived: bool,
    superseded: bool,
    first_ms: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnView {
    at_ms: u64,
    user: String,
    her: String,
}

#[derive(Serialize)]
pub struct ComingView {
    id: u64,
    sentence: String,
}

/// What the memory browser shows. Facts come strongest first, then the faded (archived) ones.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryView {
    enabled: bool,
    /// False when this run has nowhere to keep memory (a development run): what she learns lasts until she quits.
    saved: bool,
    facts: Vec<FactView>,
    recent: Vec<TurnView>,
    coming: Vec<ComingView>,
    /// Different days on which the user was here.
    days_together: u32,
    turn_count: usize,
    /// There is a saved memory that could not be opened.
    locked: bool,
    /// Whether the key on disk is actually protected (only on Windows).
    protected: bool,
    /// Filled only when it was asked for.
    recovery_key: Option<String>,
    /// Why the last action did not work.
    problem: Option<String>,
}

/// How many exchanges the history window reads at a time.
const HISTORY_PAGE: usize = 40;
/// How many recent exchanges the chat window may show when it opens.
const RECENT_TURNS: usize = 12;
/// How many remembered facts go into an AI prompt.
const PROMPT_FACTS: usize = 6;

/// Everything the engine thread owns besides the brain: how to build the AI again, and her memory.
struct Services {
    rebuild: Rebuild,
    memory: Memory,
    plans: plans::Plans,
    helper: Helper,
    /// `None` while her memory is locked: she cannot tell whether she knows the user.
    heart: Option<Heart>,
    /// The settings of those names.
    big_reminders: bool,
    notices: bool,
    ask_before_sending: bool,
    settings_file: Option<PathBuf>,
}

impl Services {
    fn words(&mut self, key: &str) -> Option<String> {
        self.heart.as_mut()?.words_for(key, unix_ms(), "")
    }

    /// `event`, with her words for `key`.
    fn saying(&mut self, brain: &mut Brain, event: Event, key: &str) -> Event {
        match self.words(key) {
            Some(line) => brain.saying(event, &line),
            None => event,
        }
    }

    /// Reads her side of the friendship, if that has not been done and can be now.
    fn open_heart(&mut self) {
        if self.heart.is_some() || self.memory.is_locked() {
            return;
        }
        match Lines::from_json(TEMPERAMENTS_JSON) {
            Ok(lines) => {
                self.heart = Some(Heart::new(
                    self.memory.load_beside(HEART_FILE).as_deref(),
                    self.memory.known_since(),
                    unix_ms(),
                    TimeZone::system(),
                    lines,
                ));
            }
            Err(e) => eprintln!("warning: {e}"),
        }
    }

    fn save_heart(&self) {
        if let Some(heart) = &self.heart
            && let Err(e) = self.memory.save_beside(HEART_FILE, &heart.to_json())
        {
            eprintln!("warning: could not save what is coming up: {e}");
        }
    }

    /// Applies the choices about her character.
    fn apply_character(&mut self, brain: &mut Brain) {
        self.open_heart();
        let settings = self
            .settings_file
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        self.big_reminders = settings.big_reminders;
        self.notices = settings.notices;
        self.ask_before_sending = settings.ask_before_sending;
        if let Some(heart) = &mut self.heart {
            let temperament = temperament(&settings);
            heart.set_character(temperament, settings.talks_first);
            brain.set_own_lines(heart.lines().reactions(temperament));
        }
    }

    /// Whether the settings (or the environment) say she may keep what you talk about.
    fn remember_setting(&self) -> bool {
        let vars = current_settings(self.settings_file.as_deref());
        !matches!(
            vars.get("COMPANION_REMEMBER").map(String::as_str),
            Some("off" | "0" | "false" | "no")
        )
    }
}

const TEMPERAMENTS_JSON: &str =
    include_str!("../../../../characters/koharu/profile/temperaments.json");
const HEART_FILE: &str = "heart.enc";
/// How often she looks whether there is something to say. A look costs next to nothing.
const HEART_EVERY: Duration = Duration::from_secs(30);

/// The saved temperament, or the default if the file holds something else.
pub fn temperament(settings: &Settings) -> &'static str {
    heart::TEMPERAMENTS
        .into_iter()
        .find(|t| *t == settings.temperament)
        .unwrap_or(heart::TEMPERAMENTS[0])
}

/// How far her head is above her feet, in Stage pixels (`PX_PER_METER` in stage.ts).
fn head_px(app: &AppHandle) -> f64 {
    1.4 * 200.0 * crate::saved_settings(app).size()
}

/// How far below a window's edge her feet are when she gets up from it without moving her hips.
fn stand_px(app: &AppHandle) -> f64 {
    0.8 * 200.0 * crate::saved_settings(app).size()
}

fn is_fullscreen(app: &AppHandle) -> bool {
    app.try_state::<crate::Fullscreen>()
        .is_some_and(|f| f.0.load(Ordering::SeqCst))
}

/// Protects the memory key with the Windows data protection service (a pass-through elsewhere).
struct WindowsKeeper;

impl KeyKeeper for WindowsKeeper {
    fn wrap(&self, key: &[u8]) -> Result<Vec<u8>, String> {
        platform_win::protect::protect(key)
    }

    fn unwrap(&self, wrapped: &[u8]) -> Result<Vec<u8>, String> {
        platform_win::protect::unprotect(wrapped)
    }
}

fn memory_view(memory: &Memory, heart: Option<&Heart>, now: u64) -> MemoryView {
    MemoryView {
        enabled: memory.enabled(),
        saved: memory.is_saved(),
        locked: memory.is_locked(),
        protected: platform_win::protect::is_protected(),
        recovery_key: None,
        problem: None,
        facts: memory
            .all(now)
            .into_iter()
            .map(|f| FactView {
                id: f.id,
                kind: f.kind.clone(),
                sentence: f.sentence(),
                archived: f.archived,
                superseded: f.superseded,
                first_ms: f.first_ms,
            })
            .collect(),
        recent: memory
            .recent_turns(RECENT_TURNS)
            .iter()
            .map(|t| TurnView {
                at_ms: t.at_ms,
                user: t.user.clone(),
                her: t.her.clone(),
            })
            .collect(),
        turn_count: memory.turn_count(),
        coming: heart.map_or_else(Vec::new, |h| {
            h.coming()
                .iter()
                .map(|c| ComingView {
                    id: c.id,
                    sentence: h.describe(c, now),
                })
                .collect()
        }),
        days_together: heart.map_or(0, Heart::days),
    }
}

/// Gives the brain the latest facts for her `{name}`-style lines, and saves the memory file.
fn after_memory_change(brain: &mut Brain, memory: &Memory, now: u64) {
    brain.set_user_facts(memory.user_facts(now));
    if let Err(e) = memory.save() {
        eprintln!("warning: could not save her memory: {e}");
    }
}

/// Sets up the provider from the settings (see `provider::setup`: `COMPANION_PROVIDER` and friends). A mistake in the
/// settings is reported and she carries on with her own words, never a crash.
fn build_ai(
    commands: &Sender<Command>,
    budget_path: Option<&std::path::Path>,
    vars: &HashMap<String, String>,
) -> Option<AiState> {
    let setup = match setup::from_lookup(&|name| vars.get(name).cloned()) {
        Ok(Setup::Off) => return None,
        Ok(setup) => setup,
        Err(e) => {
            eprintln!("warning: AI settings: {e}; she will use her own words only");
            return None;
        }
    };
    let service = service_of(&setup);
    let mut provider: Box<dyn Provider> = match setup {
        Setup::Off => return None,
        Setup::Mock(mode) => Box::new(MockProvider::from_mode(&mode)?),
        Setup::Http(config) => match HttpProvider::new(config, egress::net::UreqTransport::new()) {
            Ok(p) => Box::new(p),
            Err(e) => {
                eprintln!("warning: AI settings: {e}; she will use her own words only");
                return None;
            }
        },
    };
    let mode = provider.name().to_string();
    let persona = match Persona::from_json(PERSONA_JSON) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("warning: {e}; she will use her own words only");
            return None;
        }
    };
    let mut config = BudgetConfig::default();
    if let Some(cap) = vars
        .get("COMPANION_BUDGET_USD")
        .and_then(|s| s.parse::<f64>().ok())
    {
        config.monthly_cap_usd = cap;
    }
    let budget = match budget_path {
        Some(path) => Budget::load(path, config),
        None => Budget::new(config),
    };
    let ai = Ai::new(provider.name(), provider.prices(), persona, budget);
    // The worker: provider calls block (a network call would take seconds), so they happen here, never on the
    // engine thread. It answers by sending a command back.
    let (jobs, requests) = mpsc::channel::<Request>();
    let reply_to = commands.clone();
    let worker = thread::Builder::new()
        .name("ai-worker".into())
        .spawn(move || {
            while let Ok(request) = requests.recv() {
                let result = provider.complete(&request);
                let user = request.user;
                if reply_to.send(Command::ChatReply { user, result }).is_err() {
                    return; // the engine has stopped
                }
            }
        });
    if let Err(e) = worker {
        eprintln!("warning: could not start the AI worker ({e}); she will use her own words only");
        return None;
    }
    if crate::logging() {
        eprintln!("[engine] AI provider: {mode}");
    }
    Some(AiState {
        ai,
        jobs,
        budget_path: budget_path.map(PathBuf::from),
        service,
    })
}

/// Where something handed to this AI ends up.
fn service_of(setup: &Setup) -> Service {
    let Setup::Http(config) = setup else {
        return Service {
            name: "the pretend AI".into(),
            local: false,
        };
    };
    let hosts = egress::Policy::for_url(&config.base_url)
        .map(|policy| policy.allowed_hosts)
        .unwrap_or_default();
    let host = hosts.into_iter().next().unwrap_or_default();
    Service {
        local: matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]"),
        name: if host == "api.anthropic.com" {
            "Anthropic".into()
        } else {
            host
        },
    }
}

/// Where a loosely worded request stands.
#[derive(Default)]
struct Loose {
    /// With the AI now: the whole request, and the latest thing you said.
    asked: Option<(String, String)>,
    /// Waiting for you to say when: the request so far, and since when.
    waiting: Option<(String, u64)>,
    /// To be handled as typed, without asking the AI to reword it again.
    pass: Option<String>,
}

/// How long "When should I remind you?" waits for an answer.
const ANSWER_WINDOW_MS: u64 = 2 * 60_000;

impl Loose {
    /// What to ask the AI about, if this needs it. Only the next thing said can answer "when?".
    fn full_request(&mut self, text: &str, now: u64) -> Option<String> {
        let zone = TimeZone::system();
        let waiting = self
            .waiting
            .take()
            .filter(|(_, since)| now.saturating_sub(*since) < ANSWER_WINDOW_MS);
        match waiting {
            // An answer such as "in ten minutes" is not a command of its own.
            Some((request, _))
                if planner::phrase::parse(text, now, &zone).is_none()
                    && planner::quick::parse(text, now, &zone).is_none() =>
            {
                Some(format!("{request}. {text}"))
            }
            _ => needs_help(text, now, &zone).then(|| text.to_string()),
        }
    }
}

/// She answers the user: with `ai_text` if the AI gave a usable one, otherwise from her own lines.
fn answer(
    brain: &mut Brain,
    app: &AppHandle,
    ai: &mut Option<AiState>,
    memory: &mut Memory,
    user: &str,
    ai_text: Option<String>,
    now: u64,
) {
    let from_ai = ai_text.is_some();
    if let Some(turn) = brain.chat_with(now, user, ai_text) {
        if crate::logging() {
            eprintln!(
                "[engine] you said {user:?}: {} -> {:?}{}{}",
                turn.event.activity,
                turn.event.directive,
                say_for_log(&turn.event),
                if from_ai { " (AI)" } else { "" }
            );
        }
        if let Some(state) = ai.as_mut() {
            state.ai.remember(user, &turn.reply);
        }
        // The facts in what was said were learned before she answered (so the answer could use them); here the
        // exchange itself is kept.
        if memory.enabled() {
            memory.record_turn(unix_ms(), user, &turn.reply);
            after_memory_change(brain, memory, unix_ms());
        }
        let _ = announce(app, turn.event);
    }
    // The footer of the chat window shows the meter; tell it to look again.
    let _ = app.emit("ai-changed", ());
}

/// Carries out what came of a request to the assistant, and says so.
fn carry_out(
    brain: &mut Brain,
    app: &AppHandle,
    ai: &mut Option<AiState>,
    services: &mut Services,
    next: Next,
    said: Option<&str>,
    now: u64,
) {
    let line = match next {
        Next::Say(line) => line,
        Next::Run(steps) => {
            let lines: Vec<String> = steps
                .iter()
                .filter_map(|step| {
                    let done = services.plans.chat(&services.memory, step, unix_ms());
                    done.or_else(|| crate::quick::answer(app, step, unix_ms()))
                })
                .collect();
            let _ = app.emit("plans-changed", ());
            let all = lines.join(" ");
            // A problem is always said in full.
            let problem = lines.iter().find(|line| line.contains("couldn"));
            match problem {
                Some(problem) if all.chars().count() > LONG_LINE => problem.clone(),
                None if all.chars().count() > LONG_LINE => {
                    format!("Done! That was {} things.", lines.len())
                }
                _ => all,
            }
        }
        Next::Send(material) => {
            match ai.as_mut() {
                None => "I need an AI for that. You can connect one in Settings, under AI.".into(),
                Some(state) => {
                    let (instructions, message) = material.request();
                    let max = material.task.max_tokens();
                    match state
                    .ai
                    .begin_job(&instructions, &message, max, now, unix_ms())
                {
                    Begin::Ask(job) => {
                        if state.jobs.send(job).is_ok() {
                            services
                                .helper
                                .sent(&services.memory, unix_ms(), material, &state.service);
                            "Reading\u{2026}".into()
                        } else {
                            let error = ProviderError::Unavailable {
                                message: "the AI worker stopped".into(),
                            };
                            state.ai.finish(Err(error), now, unix_ms());
                            "The AI isn\u{2019}t answering just now.".into()
                        }
                    }
                    Begin::Skip(Skip::Busy) => {
                        "I\u{2019}m still thinking about something else. Ask me again in a moment.".into()
                    }
                    Begin::Skip(Skip::Paused) => {
                        "The AI isn\u{2019}t answering just now. Try again in a few minutes.".into()
                    }
                    Begin::Skip(Skip::Budget(_)) => {
                        "The AI budget is used up for now. You can raise it in Settings.".into()
                    }
                }
                }
            }
        }
    };
    if crate::logging() {
        eprintln!("[engine] assistant: {said:?} -> {line:?}");
    }
    let event = match said {
        Some(said) => match brain.chat_with(now, said, Some(line)) {
            Some(turn) => turn.event,
            None => return,
        },
        None => brain.announce(now, &line),
    };
    let _ = announce(app, event);
    let _ = app.emit("helper-changed", ());
}

/// More than this is too much to say in one go.
const LONG_LINE: usize = 160;

fn save_budget(state: &AiState) {
    if let Some(path) = &state.budget_path
        && let Err(e) = state.ai.budget().save(path)
    {
        eprintln!("warning: could not save the AI budget: {e}");
    }
}

/// ` says "..."` for the log when the event has speech, otherwise nothing.
fn say_for_log(event: &brain::Event) -> String {
    event
        .say
        .as_ref()
        .map_or(String::new(), |s| format!(" says \"{}\"", s.text))
}

fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
}

/// Where her life is saved, and what is needed to check a saved life against the character.
struct Persist {
    path: PathBuf,
    activities: ActivitiesProfile,
}

/// How often her life is saved while the program runs (it is also saved on quit). A crash loses at most this much.
const SAVE_EVERY: Duration = Duration::from_secs(30);

/// `COMPANION_DATA_DIR` if set (for tests), otherwise the program's own data folder.
pub fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    match std::env::var_os("COMPANION_DATA_DIR") {
        Some(dir) => Some(PathBuf::from(dir)),
        None => match app.path().app_data_dir() {
            Ok(dir) => Some(dir),
            Err(e) => {
                eprintln!("warning: no folder to save her life in ({e}); she will not remember");
                None
            }
        },
    }
}

fn life_path(app: &AppHandle) -> Option<PathBuf> {
    data_dir(app).map(|dir| dir.join("life.json"))
}

/// Where the AI settings are kept. A development run with a fixed seed has none unless `COMPANION_DATA_DIR` says
/// where to put it, so test runs never read or change the settings of the real installation.
fn settings_path(app: &AppHandle, seeded: bool) -> Option<PathBuf> {
    if seeded && std::env::var_os("COMPANION_DATA_DIR").is_none() {
        return None;
    }
    data_dir(app).map(|dir| dir.join("settings.json"))
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Brings her back from the saved life if there is a usable one, otherwise starts a new life. Also returns the
/// engine time she is at, which the engine clock counts on from.
fn start_brain(
    sim_profile: &SimProfile,
    activities: &ActivitiesProfile,
    seed: u64,
    floor: Floor,
    life_path: Option<&std::path::Path>,
    mode: Mode,
) -> (Brain, u64) {
    if let Some(path) = life_path {
        match life::load(path, activities) {
            Loaded::Resumed(file) => {
                let away = life::away_ms(file.saved_at_unix_ms, unix_ms());
                match Brain::restore(sim_profile.clone(), activities.clone(), file.brain) {
                    Ok(mut brain) => {
                        brain.configure(mode.life, mode.gravity);
                        brain.resume_after_absence(away);
                        if crate::logging() {
                            eprintln!("[engine] resumed her life (away {} min)", away / 60_000);
                        }
                        let now = brain.now_ms();
                        return (brain, now);
                    }
                    Err(e) => eprintln!("warning: could not resume her life ({e}); starting anew"),
                }
            }
            Loaded::Discarded { reason, moved_to } => eprintln!(
                "warning: her saved life was not used ({reason}); kept as {}",
                moved_to.display()
            ),
            Loaded::Fresh => {}
        }
    }
    let (mut brain, _first) = Brain::new(sim_profile.clone(), activities.clone(), seed, floor);
    brain.set_mode(0, mode.life, mode.gravity);
    (brain, 0)
}

fn save_life(brain: &Brain, persist: &Option<Persist>) {
    if let Some(p) = persist
        && let Err(e) = life::save(&p.path, brain, &p.activities, unix_ms())
    {
        eprintln!("warning: could not save her life: {e}");
    }
}

/// What she says, for the chat window. Sent to every window, so it works whether or not the Stage exists.
#[derive(Serialize, Clone)]
struct Said {
    text: String,
}

/// Sends an event to the Stage, and her words (if any) to the chat window.
fn announce(app: &AppHandle, event: Event) -> Result<(), tauri::Error> {
    announce_with(app, event, None)
}

fn announce_with(app: &AppHandle, event: Event, call: Option<&Call>) -> Result<(), tauri::Error> {
    if let Some(say) = &event.say {
        // Not over a full-screen app (a game, a presentation), unless you just asked her aloud.
        let fullscreen = is_fullscreen(app);
        if let Some(voice) = app.try_state::<crate::voice::Voice>() {
            let asked = voice.take_answer();
            match call {
                Some(call) if call.alarm || !fullscreen => {
                    // Softly at first.
                    let loud = (0.25 + 0.25 * call.times as f32).min(1.0);
                    let knocks = if call.times < 3 { 2 } else { 4 };
                    voice.knock(::voice::knocks(knocks, loud), &say.text, call.alarm);
                }
                None if asked || !fullscreen => voice.say(&say.text),
                _ => {}
            }
        }
        let _ = app.emit(
            "said",
            Said {
                text: say.text.clone(),
            },
        );
    }
    app.emit("engine-event", event)
}

fn run(
    brain: &mut Brain,
    inbox: &Receiver<Command>,
    app: &AppHandle,
    fast_surfaces: &AtomicBool,
    base_ms: u64,
    persist: Option<Persist>,
    services: &mut Services,
) {
    let mut ai = (services.rebuild)();
    let mut loose = Loose::default();
    // What she would say herself, should the AI not answer.
    let mut own_words: Option<String> = None;
    services.apply_character(brain);
    let mut next_heart = Instant::now() + HEART_EVERY / 4;
    // Something due is showing on the Stage; something due came up while it could not show.
    let mut due_shown = false;
    let mut due_waits = false;
    let mut doing = Doing::default();
    let mut front_seen = false;
    let mut presence = Presence::default();
    let mut hiding = Hiding::default();
    services.memory.set_enabled(services.remember_setting());
    services.memory.sweep(unix_ms());
    after_memory_change(brain, &services.memory, unix_ms());
    // She has not forgotten yesterday's conversation: the AI's short-term memory starts from the last few exchanges.
    // Not while remembering is off, when nothing from before is to reach an AI.
    if let Some(state) = ai.as_mut().filter(|_| services.memory.enabled()) {
        for turn in services.memory.recent_turns(4) {
            state.ai.remember(&turn.user, &turn.her);
        }
    }
    // Engine time is her age in milliseconds: where the saved life left off, plus time since this start.
    let started = Instant::now();
    let now_ms = || base_ms + u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX / 2);
    let mut next_save = Instant::now() + SAVE_EVERY;

    loop {
        let wait = brain.next_deadline_ms().saturating_sub(now_ms());
        let until_save = next_save.saturating_duration_since(Instant::now());
        let until_heart = next_heart.saturating_duration_since(Instant::now());
        let mut wait = Duration::from_millis(wait).min(until_save).min(until_heart);
        if let Some(until_due) = services.plans.until_next(unix_ms()) {
            // While she is still arriving, what is due waits for her.
            wait = wait.min(until_due.max(Duration::from_millis(200)));
        }
        if due_shown && !services.plans.is_ringing() {
            wait = Duration::ZERO;
        }
        if due_waits {
            wait = wait.min(Duration::from_secs(1));
        }
        for at in [hiding.until, hiding.hint_at, hiding.seek_at]
            .into_iter()
            .flatten()
        {
            wait = wait.min(at.saturating_duration_since(Instant::now()));
        }
        if hiding.home.is_some() && hiding.until.is_none() {
            wait = wait.min(Duration::from_secs(2));
        }
        let command = match inbox.recv_timeout(wait) {
            Ok(command) => Some(command),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return, // the app is shutting down
        };

        if Instant::now() >= next_save {
            save_life(brain, &persist);
            next_save = Instant::now() + SAVE_EVERY;
        }

        // Whatever woke us, first catch up to the present and tell the Stage what she started doing meanwhile.
        let sought = brain.is_seeking();
        for mut event in brain.advance_to(now_ms()) {
            if sought && !brain.is_seeking() {
                event = services.saying(brain, event, "hide.lost");
            }
            if crate::logging() {
                eprintln!(
                    "[engine] {} -> {:?}{}",
                    event.activity,
                    event.directive,
                    say_for_log(&event)
                );
            }
            // With no Stage window this goes nowhere, which is fine: the next attach reports the current state.
            let _ = announce(app, event);
        }

        if hiding.seek_at.is_some_and(|at| at <= Instant::now()) {
            hiding.seek_at = None;
            // Not out of the user's hand. The window may also be gone by now.
            if !brain.is_held()
                && let Some(event) = brain.hide_behind(now_ms(), head_px(app), true)
            {
                hiding.hint_at = Some(Instant::now() + HINT_EVERY);
                if crate::logging() {
                    eprintln!("[engine] hiding: {:?}", event.directive);
                }
                let _ = announce(app, event);
            }
        }
        if !brain.is_seeking() {
            hiding.hint_at = None;
        } else if hiding.hint_at.is_some_and(|at| at <= Instant::now()) {
            hiding.hint_at = Some(Instant::now() + HINT_EVERY);
            if let Some(line) = services.words("hide.hint") {
                let _ = announce(app, brain.announce(now_ms(), &line));
            }
        }
        if hiding.home.is_some() && !brain.is_behind() {
            // She was moved, or her window was closed.
            hiding.home = None;
            hiding.until = None;
        }
        if let Some((x, y)) = hiding.home {
            if hiding.until.is_none() && platform_win::idle::input_idle_ms() < 3000 {
                if crate::logging() {
                    eprintln!("[engine] they are back: looking out");
                }
                hiding.until = Some(Instant::now() + PEEK_FOR);
                // Her greeting, now rather than at the next look.
                next_heart = Instant::now();
            } else if hiding.until.is_some_and(|until| until <= Instant::now()) {
                hiding.home = None;
                hiding.until = None;
                let _ = announce(app, brain.return_to(now_ms(), x, y));
            }
        }

        // Reminders that have come due, or that came due during a full-screen app that is now closed. Not before she
        // has arrived.
        if due_shown && !services.plans.is_ringing() {
            due_shown = false;
            let _ = app.emit_to(crate::STAGE, "due", None::<DueView>);
        }
        due_waits &= services.plans.is_ringing();
        let covered = is_fullscreen(app);
        let due = if !crate::startup::is_finished(app) {
            None
        } else if let Some(due) = services.plans.ring(&services.memory, unix_ms()) {
            due_waits = covered;
            Some(due)
        } else if due_waits && !covered {
            due_waits = false;
            services.plans.ringing(unix_ms())
        } else {
            None
        };
        if let Some(due) = due {
            if crate::logging() {
                eprintln!("[engine] due: {}", due.line);
            }
            let big =
                services.big_reminders && !covered && app.state::<crate::StageControl>().is_open();
            let alarm = due.kind == Kind::Alarm;
            let key = if alarm {
                format!("due.alarm.{}", due.times.clamp(1, 3))
            } else {
                "due.call".into()
            };
            let hers = services
                .heart
                .as_mut()
                .and_then(|heart| heart.words_for(&key, unix_ms(), ""));
            let call = Call {
                line: match hers {
                    Some(hers) => format!("{hers} {}", due.line),
                    None => due.line,
                },
                times: due.times,
                alarm,
            };
            let _ = app.emit("plans-changed", ());
            if big {
                due_shown = true;
                let view = DueView {
                    kind: due.kind,
                    title: due.title,
                    more: due.more,
                    times: due.times,
                };
                let _ = app.emit_to(crate::STAGE, "due", Some(view));
                let handle = app.clone();
                thread::spawn(move || {
                    thread::sleep(ENTRANCE);
                    let _ = handle
                        .state::<EngineHandle>()
                        .commands
                        .send(Command::Call(call));
                });
            } else {
                let _ = announce_with(app, brain.announce(now_ms(), &call.line), Some(&call));
                let _ = app.emit("plans-due", ());
            }
        }

        // Something of her own to say: a greeting, or how something went. Not before she has arrived.
        if Instant::now() >= next_heart {
            let arrived = crate::startup::is_finished(app);
            next_heart = Instant::now()
                + if arrived {
                    HEART_EVERY
                } else {
                    HEART_EVERY / 15
                };
            let facts = services.memory.user_facts(unix_ms());
            let idle_ms = platform_win::idle::input_idle_ms();
            if !services.notices {
                doing = Doing::Other;
            } else if let Some(path) = platform_win::front::front_program() {
                if !front_seen && crate::logging() {
                    eprintln!("[engine] sees which program is in front");
                }
                front_seen = true;
                doing = Doing::of(&path);
            }
            let notices = services.notices;
            if arrived && let Some(heart) = &mut services.heart {
                let (line, changed) = heart.tick(&heart::Now {
                    ms: unix_ms(),
                    idle_ms,
                    busy: is_fullscreen(app),
                    doing,
                    name: facts.get("name").map(String::as_str),
                    birthday: facts.get("birthday").map(String::as_str),
                });
                let late = notices && (0..5).contains(&heart.hour(unix_ms()));
                let line = line.or_else(|| {
                    let peeks = hiding.until.is_some() && heart.speaks_first();
                    peeks.then(|| heart.words_for("hide.peek", unix_ms(), ""))?
                });
                if changed {
                    services.save_heart();
                }
                if let Some(line) = line {
                    if crate::logging() {
                        eprintln!("[engine] of her own accord: {line}");
                    }
                    let _ = announce(app, brain.announce(now_ms(), &line));
                }
                if idle_ms < HIDE_AFTER_MS {
                    hiding.tried = false;
                } else if notices
                    && !hiding.tried
                    && !late
                    && matches!(doing, Doing::Work | Doing::Other)
                    && brain.activity_id() == "placed"
                    && !services.plans.is_ringing()
                    && !is_fullscreen(app)
                {
                    hiding.tried = true;
                    let home = brain.spot();
                    if let Some(event) = brain.hide_behind(now_ms(), head_px(app), false) {
                        if crate::logging() {
                            eprintln!("[engine] nobody here: {:?}", event.directive);
                        }
                        hiding.home = Some(home);
                        let _ = announce(app, event);
                    }
                }
                let seen = Presence {
                    doing,
                    late,
                    away: idle_ms >= DOZE_AFTER_MS,
                };
                if seen != presence {
                    presence = seen;
                    if crate::logging() {
                        eprintln!("[engine] around her: {seen:?}");
                    }
                    let _ = app.emit_to(crate::STAGE, "presence", seen);
                }
            }
        }

        if let Some(Command::Shutdown { reply }) = command {
            save_life(brain, &persist);
            services.save_heart();
            let _ = reply.send(());
            return;
        }
        if let Some(Command::Mode(mode)) = command {
            services.apply_character(brain);
            if let Some(event) = brain.set_mode(now_ms(), mode.life, mode.gravity) {
                let _ = announce(app, event);
            }
            fast_surfaces.store(brain.wants_fast_surfaces(), Ordering::Relaxed);
            save_life(brain, &persist);
            continue;
        }
        if let Some(Command::Body(body)) = command {
            let now = now_ms();
            let sought = brain.is_seeking();
            let event = match body {
                BodyEvent::Grab { x } => Some(brain.grab(now, x)),
                BodyEvent::Drop { x, y, behind, on } => behind
                    .and_then(|b| brain.tuck(now, b.window_id, b.side, y, b.head))
                    .or_else(|| brain.sit_on(now, on?, x, stand_px(app)))
                    .or_else(|| Some(brain.drop_at(now, x, y))),
                BodyEvent::Poke => brain.poke(now),
                BodyEvent::Pat => brain.pat(now),
                BodyEvent::PointerNear { near } => brain.pointer_near(now, near),
            };
            // Where she was put is worth keeping at once, not at the next periodic save.
            if matches!(body, BodyEvent::Drop { .. }) {
                save_life(brain, &persist);
            }
            if let Some(mut event) = event {
                if sought && !brain.is_seeking() {
                    event = services.saying(brain, event, "hide.found");
                }
                if crate::logging() {
                    eprintln!(
                        "[engine] {body:?}: {} -> {:?}{}",
                        event.activity,
                        event.directive,
                        say_for_log(&event)
                    );
                }
                let _ = announce(app, event);
            }
        } else if let Some(Command::Chat { text }) = command {
            let now = now_ms();
            if let Some(heart) = &mut services.heart {
                heart.talked(unix_ms());
            }
            if let Some(what) = planner::quick::hide(&text) {
                let (event, key) = match what {
                    Hide::Out => (brain.come_out(now), "hide.out"),
                    _ if !brain.can_hide(head_px(app)) => (None, "hide.none"),
                    Hide::Behind => (brain.hide_behind(now, head_px(app), false), "hide.go"),
                    Hide::Seek => (None, "hide.seek"),
                };
                // "Come out" when she is not hiding is ordinary talk.
                if what != Hide::Out || event.is_some() || hiding.seek_at.is_some() {
                    // Asked for, so it is not her own idea to undo.
                    hiding = Hiding {
                        tried: hiding.tried,
                        seek_at: (key == "hide.seek").then(|| Instant::now() + COUNT_DOWN),
                        ..Hiding::default()
                    };
                    let line = services.words(key).unwrap_or_else(|| "Okay.".into());
                    let event = match event {
                        Some(event) => brain.saying(event, &line),
                        None => brain.announce(now, &line),
                    };
                    if crate::logging() {
                        eprintln!(
                            "[engine] {text:?}: {:?}{}",
                            event.directive,
                            say_for_log(&event)
                        );
                    }
                    let _ = announce(app, event);
                    continue;
                }
            }
            if let Some(what) = planner::quick::sit(&text) {
                let (event, key) = match what {
                    Sit::Up => (brain.get_down(now), "sit.up"),
                    Sit::Down if brain.is_sitting() || brain.can_sit() => {
                        (brain.sit_down(now, stand_px(app)), "sit.go")
                    }
                    Sit::Down => (None, "sit.none"),
                };
                // "Get down" when she is not up there is ordinary talk.
                if what != Sit::Up || event.is_some() {
                    hiding = Hiding {
                        tried: hiding.tried,
                        ..Hiding::default()
                    };
                    let line = services.words(key).unwrap_or_else(|| "Okay.".into());
                    let event = match event {
                        Some(event) => brain.saying(event, &line),
                        None => brain.announce(now, &line),
                    };
                    if crate::logging() {
                        eprintln!(
                            "[engine] {text:?}: {:?}{}",
                            event.directive,
                            say_for_log(&event)
                        );
                    }
                    let _ = announce(app, event);
                    continue;
                }
            }
            // Reading a file, tidying, a routine, or several things at once.
            let service = ai.as_ref().map(|state| state.service.clone());
            let asking = services.helper.is_asking();
            if let Some(next) =
                services
                    .helper
                    .hear(app, &services.memory, &text, unix_ms(), service.as_ref())
            {
                loose.waiting = None;
                // Answered by typing or speaking, so the question in the panel is over too.
                if asking && !services.helper.is_asking() {
                    crate::floating::hide_panel(app);
                }
                carry_out(brain, app, &mut ai, services, next, Some(&text), now);
                continue;
            }
            // A loosely worded request, or the answer to "when?", goes to the AI to be put into plain words.
            let chat_as_is = loose.pass.take().is_some_and(|passed| passed == text);
            if !chat_as_is
                && !services.plans.is_waiting(unix_ms())
                && let Some(state) = ai.as_mut()
                && let Some(request) = loose.full_request(&text, unix_ms())
                && let Begin::Ask(job) = state.ai.begin_task(INSTRUCTIONS, &request, now, unix_ms())
            {
                if state.jobs.send(job).is_ok() {
                    loose.asked = Some((request, text));
                    continue;
                }
                let error = ProviderError::Unavailable {
                    message: "the AI worker stopped".into(),
                };
                state.ai.finish(Err(error), now, unix_ms());
            }
            // A request about reminders or the list is carried out here. It is not learned from, not kept in the
            // transcript and never sent to an AI (except as above, to be reworded).
            if let Some(line) = services.plans.chat(&services.memory, &text, unix_ms()) {
                let event = brain.chat_with(now, &text, Some(line));
                if let Some(turn) = event {
                    if crate::logging() {
                        eprintln!("[engine] plans: {text:?} -> {:?}", turn.reply);
                    }
                    let _ = announce(app, turn.event);
                }
                let _ = app.emit("plans-changed", ());
                continue;
            }
            // The time, a sum or "open …": also answered here and kept out of memory and away from any AI.
            if let Some(line) = crate::quick::answer(app, &text, unix_ms()) {
                if let Some(turn) = brain.chat_with(now, &text, Some(line)) {
                    if crate::logging() {
                        eprintln!("[engine] quick: {text:?} -> {:?}", turn.reply);
                    }
                    let _ = announce(app, turn.event);
                }
                continue;
            }
            let mut asked = false;
            // Learn first, so an answer to "my name is Sam" can already use the name.
            let mut learned = services.memory.learn(unix_ms(), &text);
            let mut between = Vec::new();
            own_words = None;
            if let Some(heart) = &mut services.heart {
                let keep = services.memory.enabled();
                between = heart.context(unix_ms(), keep);
                own_words = heart.hear(&text, unix_ms(), keep);
                // "Sam", in answer to "What should I call you?".
                if let Some((name, line)) = heart.name_answer(&text, unix_ms()) {
                    learned.extend(services.memory.learn(unix_ms(), &format!("Call me {name}")));
                    own_words = Some(line);
                }
                services.save_heart();
            }
            if !learned.is_empty() {
                if crate::logging() {
                    eprintln!("[engine] learned from {text:?}: {learned:?}");
                }
                after_memory_change(brain, &services.memory, unix_ms());
            }
            if let Some(state) = ai.as_mut() {
                let (doing, feelings) = brain.chat_moment();
                let moment = Moment {
                    doing,
                    feelings,
                    remembered: services.memory.for_prompt(unix_ms(), PROMPT_FACTS),
                    between,
                };
                match state.ai.begin(&moment, &text, now, unix_ms()) {
                    Begin::Ask(request) => {
                        if state.jobs.send(request).is_ok() {
                            asked = true;
                        } else {
                            // The worker is gone; count it as a failure so she backs off.
                            let error = ProviderError::Unavailable {
                                message: "the AI worker stopped".into(),
                            };
                            state.ai.finish(Err(error), now, unix_ms());
                        }
                    }
                    Begin::Skip(why) => {
                        if crate::logging() {
                            eprintln!("[engine] not asking the AI ({why:?}); using her own words");
                        }
                    }
                }
            }
            if !asked {
                let own = own_words.take();
                answer(brain, app, &mut ai, &mut services.memory, &text, own, now);
            }
        } else if let Some(Command::Say { line }) = command {
            if crate::logging() {
                eprintln!("[engine] later: {line:?}");
            }
            let event = brain.announce(now_ms(), &line);
            let _ = announce(app, event);
        } else if let Some(Command::Call(call)) = command {
            // Answered in the meantime, there is nothing left to say.
            if services.plans.is_ringing() {
                let _ = announce_with(app, brain.announce(now_ms(), &call.line), Some(&call));
            }
        } else if let Some(Command::Due { snooze }) = command {
            let alarm = services
                .plans
                .ringing(unix_ms())
                .is_some_and(|due| due.kind == Kind::Alarm);
            if services.plans.answer(&services.memory, snooze, unix_ms()) {
                let key = match snooze {
                    Some(_) => "due.snooze",
                    None if alarm => "due.up",
                    None => "due.done",
                };
                let minutes = format!("{} more minutes", snooze.unwrap_or_default());
                let line = services
                    .heart
                    .as_mut()
                    .and_then(|heart| heart.words_for(key, unix_ms(), &minutes));
                if crate::logging() {
                    eprintln!("[engine] due answered: {snooze:?}");
                }
                let line = line.unwrap_or_else(|| "Okay.".into());
                let _ = announce(app, brain.announce(now_ms(), &line));
                let _ = app.emit("plans-changed", ());
            }
        } else if let Some(Command::News(news)) = command {
            let service = ai.as_ref().map(|state| state.service.clone());
            let asking = services.helper.is_asking();
            let next = services.helper.news(
                &services.memory,
                news,
                unix_ms(),
                service.as_ref(),
                services.ask_before_sending,
            );
            if let Some(next) = next {
                carry_out(brain, app, &mut ai, services, next, None, now_ms());
                // The question itself stands in the panel, not on the Stage (ADR-0015).
                if !asking && services.helper.is_asking() {
                    crate::floating::show_question(app);
                }
            } else {
                let _ = app.emit("helper-changed", ());
            }
        } else if let Some(Command::Helper { op, reply }) = command {
            let answered = matches!(op, HelperOp::Answer { .. });
            let (view, next) = services.helper.edit(app, &services.memory, op, unix_ms());
            let _ = reply.send(view);
            if let Some(next) = next {
                if answered {
                    crate::floating::hide_panel(app);
                }
                carry_out(brain, app, &mut ai, services, next, None, now_ms());
            }
        } else if let Some(Command::ChatReply { user, result }) = command {
            let now = now_ms();
            if let Some(job) = services.helper.job.take() {
                let mut text = None;
                if let Some(state) = ai.as_mut() {
                    let done = state.ai.finish_job(result, now, unix_ms());
                    if let Some(error) = &done.error {
                        eprintln!("warning: the AI could not read it: {error}");
                    }
                    text = done.text;
                    save_budget(state);
                }
                let (line, written) = job.result(text.as_deref());
                if crate::logging() {
                    eprintln!("[engine] assistant read it: {}", text.is_some());
                }
                let _ = announce(app, brain.announce(now, &line));
                if let Some(written) = written {
                    let _ = app.emit("written", written);
                    if !is_fullscreen(app) {
                        crate::floating::show_history(app);
                    }
                }
                let _ = app.emit("ai-changed", ());
                continue;
            }
            let mut text = None;
            if let Some(state) = ai.as_mut() {
                let done = state.ai.finish(result, now, unix_ms());
                if crate::logging() {
                    if let Some(error) = &done.error {
                        eprintln!("[engine] the AI did not answer: {error}");
                    }
                    if let Some(warning) = done.warning {
                        eprintln!("[engine] budget warning: {warning:?}");
                    }
                }
                text = done.text;
                save_budget(state);
            }
            if let Some((request, latest)) = loose.asked.take() {
                let zone = TimeZone::system();
                let reading = read_answer(text.as_deref().unwrap_or("NO"), unix_ms(), &zone);
                let line = match reading {
                    Reading::Command(command) => {
                        if crate::logging() {
                            eprintln!("[engine] reworded {request:?} -> {command:?}");
                        }
                        services.plans.chat(&services.memory, &command, unix_ms())
                    }
                    Reading::Ask => {
                        loose.waiting = Some((request, unix_ms()));
                        Some("When should I remind you?".to_string())
                    }
                    Reading::No => None,
                };
                match line {
                    Some(line) => {
                        if let Some(turn) = brain.chat_with(now, &latest, Some(line)) {
                            let _ = announce(app, turn.event);
                        }
                        let _ = app.emit("plans-changed", ());
                    }
                    // Not a request after all (or no usable answer): handle it as it was typed.
                    None => {
                        loose.pass = Some(latest.clone());
                        if let Err(e) = app.state::<EngineHandle>().chat(latest) {
                            eprintln!("warning: {e}");
                        }
                    }
                }
                let _ = app.emit("ai-changed", ());
                continue;
            }
            let text = text.or(own_words.take());
            answer(brain, app, &mut ai, &mut services.memory, &user, text, now);
        } else if let Some(Command::Plans { op, reply }) = command {
            // Only looking must not say so: the plans pages look again each time they hear it, which would never end.
            let changed = !matches!(op, crate::plans::PlanOp::View);
            let view = services.plans.edit(&services.memory, op, unix_ms());
            if changed {
                let _ = app.emit("plans-changed", ());
            }
            let _ = reply.send(view);
        } else if let Some(Command::History { op, reply }) = command {
            let (mut before, mut find) = (u64::MAX, String::new());
            let changed = match op {
                HistoryOp::Read { before_ms, words } => {
                    (before, find) = (before_ms, words);
                    false
                }
                HistoryOp::Forget {
                    from_ms,
                    until_ms,
                    user,
                } => services.memory.forget_turn(from_ms, until_ms, &user),
                HistoryOp::Clear => {
                    let _ = app.emit("history-cleared", ());
                    services.memory.forget_turns()
                }
            };
            if changed {
                after_memory_change(brain, &services.memory, unix_ms());
                // The AI's short-term conversation starts again from what is left.
                if let Some(state) = ai.as_mut() {
                    state.ai.forget_history();
                    if services.memory.enabled() {
                        for turn in services.memory.recent_turns(4) {
                            state.ai.remember(&turn.user, &turn.her);
                        }
                    }
                }
            }
            let (turns, more) = services.memory.find_turns(before, &find, HISTORY_PAGE);
            let turns = turns
                .into_iter()
                .map(|t| TurnView {
                    at_ms: t.at_ms,
                    user: t.user.clone(),
                    her: t.her.clone(),
                })
                .collect();
            let _ = reply.send(HistoryView { turns, more });
        } else if let Some(Command::Memory { op, reply }) = command {
            let now = unix_ms();
            // Something being forgotten must not ride along in the AI's short-term conversation either.
            if matches!(
                op,
                MemoryOp::Forget(_) | MemoryOp::ForgetComing(_) | MemoryOp::ForgetAll
            ) && let Some(state) = ai.as_mut()
            {
                state.ai.forget_history();
            }
            let mut recovery_key = None;
            let mut problem = None;
            let changed = match op {
                MemoryOp::View => false,
                MemoryOp::RecoveryKey => {
                    recovery_key = services.memory.recovery_key();
                    false
                }
                MemoryOp::Unlock(key) => match services.memory.unlock(&key) {
                    Ok(()) => true,
                    Err(why) => {
                        problem = Some(why);
                        false
                    }
                },
                MemoryOp::Forget(id) => services.memory.forget(id),
                MemoryOp::ForgetComing(id) => {
                    if services.heart.as_mut().is_some_and(|h| h.forget(id)) {
                        services.save_heart();
                    }
                    false
                }
                MemoryOp::Restore(id) => services.memory.restore(id, now),
                MemoryOp::ForgetAll => {
                    services.memory.forget_all();
                    let _ = app.emit("history-cleared", ());
                    if let Some(heart) = &mut services.heart {
                        heart.forget_all();
                    }
                    services.save_heart();
                    true
                }
            };
            if changed {
                // Forgetting a fact takes the lines that mention it along, and unlocking brings them all back.
                let _ = app.emit("history-changed", ());
                after_memory_change(brain, &services.memory, now);
                // Unlocking makes the saved plans readable again.
                services.plans.reload(&services.memory);
                services.helper.reload(&services.memory);
                services.apply_character(brain);
            }
            let mut view = memory_view(&services.memory, services.heart.as_ref(), now);
            view.recovery_key = recovery_key;
            view.problem = problem;
            let _ = reply.send(view);
        } else if let Some(Command::Reconfigure) = command {
            // The old worker ends by itself when its mailbox is dropped with the old state. An answer it was still
            // working on arrives as a reply to a question the new state never asked, which is harmless.
            ai = (services.rebuild)();
            let remember = services.remember_setting();
            if remember != services.memory.enabled() {
                services.memory.set_enabled(remember);
                if crate::logging() {
                    eprintln!(
                        "[engine] remembering is now {}",
                        if remember { "on" } else { "off" }
                    );
                }
            }
            if crate::logging() {
                eprintln!(
                    "[engine] AI settings changed: {}",
                    ai.as_ref()
                        .map_or("no AI", |state| state.ai.provider_name())
                );
            }
            let _ = app.emit("ai-changed", ());
        } else if let Some(Command::AiStatus { reply }) = command {
            let view = match ai.as_mut() {
                Some(state) => AiView {
                    enabled: true,
                    provider: state.ai.provider_name().to_string(),
                    status: Some(state.ai.status(unix_ms())),
                },
                None => AiView {
                    enabled: false,
                    provider: String::new(),
                    status: None,
                },
            };
            let _ = reply.send(view);
        } else if let Some(Command::Surfaces(places)) = command {
            let sought = brain.is_seeking();
            let mut events = brain.set_surfaces(now_ms(), places.perches);
            events.extend(brain.set_hideouts(now_ms(), places.hideouts));
            for mut event in events {
                // Moving her window away is a way to find her.
                if sought && !brain.is_seeking() {
                    event = services.saying(brain, event, "hide.found");
                }
                if crate::logging() {
                    eprintln!(
                        "[engine] windows changed: {} -> {:?}",
                        event.activity, event.directive
                    );
                }
                let _ = announce(app, event);
            }
        } else if let Some(Command::Attach { floor, reply }) = command {
            // A new Stage means nobody is holding her any more.
            if let Some(event) = brain.release_if_held(now_ms()) {
                let _ = announce(app, event);
            }
            if let Some(event) = brain.set_floor(floor)
                && crate::logging()
            {
                eprintln!(
                    "[engine] floor {:.0}..{:.0}; {} -> {:?}",
                    floor.min_x, floor.max_x, event.activity, event.directive
                );
            }
            let _ = reply.send(brain.view());
        }
        fast_surfaces.store(brain.wants_fast_surfaces(), Ordering::Relaxed);
    }
}
