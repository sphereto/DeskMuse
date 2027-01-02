// How the Plans / Memory / Settings panel talks to the app. Replace this to use the panel elsewhere.

import type { SettingsView } from "../aisettings";
import type { MemoryView } from "../memoryview";
import type { PlansView } from "../plansview";

/** The Assistant page: what needs a yes, her routines and what she did. */
export interface HelperView {
  ask: { id: number; title: string; detail: string; yes: string } | null;
  routines: { name: string; steps: string[] }[];
  log: { atMs: number; what: string }[];
  canPutBack: boolean;
  problem: string | null;
}

export interface HerView {
  gravity: boolean;
  lifeSimulation: boolean;
  size: number;
  alwaysOnTop: boolean;
  voiceMuted: boolean;
  weatherCity: string;
  talkKey: string;
  dance: boolean;
  graphics: string;
  temperament: string;
  talksFirst: boolean;
  bigReminders: boolean;
  askBeforeSending: boolean;
  notices: boolean;
  ownCharacter: boolean;
  speech: "ready" | "missing" | "downloading" | "unavailable";
  startWithWindows: boolean | null;
  canSave: boolean;
  clipsFolder: string | null;
  clips: string[];
}

/** Which version this is. `licences` is false for a build that was not installed. */
export interface AboutView {
  version: string;
  licences: boolean;
}

export type Tab = "plans" | "memory" | "assistant" | "settings";

export interface PanelBridge {
  invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  on(name: string, handler: (payload: unknown) => void): Promise<void>;
  hide(): void;
}

async function tauriBridge(): Promise<PanelBridge> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  return {
    invoke: (command, args) => invoke(command, args),
    on: async (name, handler) => {
      await listen(name, (event) => handler(event.payload));
    },
    hide: () => void invoke("ui_panel_hide"),
  };
}

/** Sample data for a plain browser. Nothing is saved. */
function demoBridge(): PanelBridge {
  const hour = 3_600_000;
  const plans: PlansView = {
    saved: true,
    removed: null,
    problem: null,
    reminders: [
      { id: 7, kind: "timer", text: "Tea", atMs: Date.now() + 245_000, repeat: "once", every: "", ringing: false, lengthMs: 300_000, pausedMs: null },
      { id: 1, kind: "reminder", text: "Stretch", atMs: Date.now() - 60_000, repeat: "once", every: "", ringing: true, lengthMs: 0, pausedMs: null },
      { id: 2, kind: "reminder", text: "Call Mom", atMs: Date.now() + 3 * hour, repeat: "once", every: "", ringing: false, lengthMs: 0, pausedMs: null },
      { id: 3, kind: "reminder", text: "Drink water", atMs: Date.now() + 20 * hour, repeat: "daily", every: "every day", ringing: false, lengthMs: 0, pausedMs: null },
    ],
    todos: [
      { id: 4, text: "Milk", done: false },
      { id: 5, text: "Send the report", done: true },
    ],
    notes: [{ id: 6, text: "My passport is in the blue drawer" }],
  };
  const fact = (id: number, sentence: string, archived = false) => ({
    id,
    kind: "like",
    sentence,
    archived,
    superseded: false,
    firstMs: 0,
  });
  const memory: MemoryView = {
    enabled: true,
    saved: true,
    facts: [fact(1, "Your name is Alex."), fact(2, "You live in Manila."), fact(3, "You dislike mondays.", true)],
    recent: [],
    turnCount: 12,
    coming: [{ id: 1, sentence: "Your math exam, tomorrow." }],
    daysTogether: 23,
    locked: false,
    protected: true,
    recoveryKey: null,
    problem: null,
  };
  const settings: SettingsView = {
    settings: {
      provider: "anthropic",
      model: "",
      baseUrl: "",
      monthlyCapUsd: 5,
      priceIn: null,
      priceOut: null,
      remember: true,
    },
    hasKey: true,
    keyStorage: "secure",
    envOverride: false,
    canSave: true,
  };
  const helper: HelperView = {
    ask: {
      id: 1,
      title: "Send lease.pdf to Anthropic?",
      detail: "About 2,400 words. It begins: “This lease is made between the landlord and the tenant named below…”",
      yes: "Send it",
    },
    routines: [{ name: "study time", steps: ["open Notepad", "set a timer for 25 minutes", "mute yourself"] }],
    log: [
      { atMs: Date.now() - 60_000, what: "Sorted 34 files in Downloads" },
      { atMs: Date.now() - 3_600_000, what: "Opened Notepad" },
    ],
    canPutBack: true,
    problem: null,
  };
  const her: HerView = {
    gravity: false,
    lifeSimulation: false,
    size: 1,
    alwaysOnTop: true,
    voiceMuted: false,
    weatherCity: "Manila, Philippines",
    talkKey: "ctrl+alt+space",
    dance: true,
    graphics: "auto",
    temperament: "sweet",
    talksFirst: true,
    bigReminders: true,
    askBeforeSending: true,
    notices: true,
    ownCharacter: true,
    speech: "missing",
    startWithWindows: false,
    canSave: true,
    clipsFolder: "(your data folder)\\animations",
    clips: [],
  };
  return {
    invoke: async <T,>(command: string) => {
      const views: Record<string, unknown> = {
        plans_get: plans,
        plans_edit: plans,
        memory_get: memory,
        memory_edit: memory,
        memory_set_enabled: memory,
        ai_settings_get: settings,
        her_get: her,
        helper_edit: helper,
        about_get: { version: "0.1.0", licences: true },
      };
      return structuredClone(views[command]) as T;
    },
    on: async () => {},
    hide: () => {},
  };
}

export async function connectPanel(): Promise<PanelBridge> {
  return "__TAURI_INTERNALS__" in window ? tauriBridge() : demoBridge();
}
