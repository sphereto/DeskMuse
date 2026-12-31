// How the Plans / Memory / Settings panel talks to the app. Replace this to use the panel elsewhere.

import type { SettingsView } from "../aisettings";
import type { MemoryView } from "../memoryview";
import type { PlansView } from "../plansview";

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
  notices: boolean;
  ownCharacter: boolean;
  speech: "ready" | "missing" | "downloading" | "unavailable";
  startWithWindows: boolean | null;
  canSave: boolean;
  clipsFolder: string | null;
  clips: string[];
}

export type Tab = "plans" | "memory" | "settings";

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
    problem: null,
    reminders: [
      { id: 1, text: "Stretch", atMs: Date.now() - 60_000, repeat: "once", ringing: true },
      { id: 2, text: "Call Mom", atMs: Date.now() + 3 * hour, repeat: "once", ringing: false },
      { id: 3, text: "Drink water", atMs: Date.now() + 20 * hour, repeat: "daily", ringing: false },
    ],
    todos: [
      { id: 4, text: "Milk", done: false },
      { id: 5, text: "Send the report", done: true },
    ],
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
