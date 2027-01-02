// The only file that talks to the app. To put these pages in another app, replace `tauriBridge`.
//
// Events (all broadcast to every window, so the spatial dialogue can listen too):
//   in:  "said" {text}       an answer from the assistant (already sent by the engine)
//   in:  "written" {title,text}  a summary or another longer text she made
//   in:  "you-said" {text}   what was said with the talk key (already sent by the app)
//   out: "ui-sent" {id,text} a message typed or spoken at the input bar
//   out: "ui-failed" {id}    that message could not be sent
//   out: "ui-state" {state}  idle | listening | thinking | error
//   in:  "history-cleared"   the saved conversation was deleted
//   in:  "history-changed"   some of it may have been
//   in:  "ui-mic"            start or stop listening (the wheel around the character)

import type { AiView } from "../chatlog";
import type { HistoryOp, HistoryPage } from "./messages";

export type InputState = "idle" | "listening" | "thinking" | "error";

export interface Events {
  said: { text: string };
  "you-said": { text: string };
  "ui-sent": { id: string; text: string };
  "ui-failed": { id: string };
  "ui-state": { state: InputState };
  "ai-changed": unknown;
  written: { title: string; text: string };
  "ui-mic": unknown;
  "history-cleared": unknown;
  "history-changed": unknown;
}

export interface Bridge {
  on<K extends keyof Events>(name: K, handler: (payload: Events[K]) => void): Promise<void>;
  emit<K extends keyof Events>(name: K, payload: Events[K]): void;
  send(text: string): Promise<void>;
  listenStart(): Promise<void>;
  listenStop(): Promise<string>;
  /** Reads the saved conversation, or deletes from it. */
  history(op: HistoryOp): Promise<HistoryPage>;
  aiStatus(): Promise<AiView | null>;
  toggleHistory(): void;
  hideHistory(): void;
  /** Lets the bar be dragged, and puts it back where it was left. */
  setUpWindow(): Promise<void>;
  startDrag(): void;
}

const PLACE = "floating-bar-position";

async function tauriBridge(): Promise<Bridge> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen, emit } = await import("@tauri-apps/api/event");
  const { getCurrentWindow, availableMonitors, PhysicalPosition } = await import("@tauri-apps/api/window");
  return {
    on: async (name, handler) => {
      await listen(name, (event) => handler(event.payload as never));
    },
    emit: (name, payload) => void emit(name, payload),
    send: (text) => invoke("chat_send", { text }),
    listenStart: () => invoke("listen_start"),
    listenStop: () => invoke<string>("listen_stop"),
    history: (op) => invoke<HistoryPage>("history", { op }),
    aiStatus: () => invoke<AiView>("ai_status").catch(() => null),
    toggleHistory: () => void invoke("ui_history_toggle"),
    hideHistory: () => void invoke("ui_history_hide"),
    setUpWindow: async () => {
      const window_ = getCurrentWindow();
      try {
        const saved = JSON.parse(localStorage.getItem(PLACE) ?? "null") as { x: number; y: number } | null;
        const monitors = await availableMonitors();
        // Only go back to a place that is still on a screen.
        const visible =
          saved &&
          monitors.some(
            (m) =>
              saved.x >= m.position.x - 100 &&
              saved.y >= m.position.y &&
              saved.x < m.position.x + m.size.width - 100 &&
              saved.y < m.position.y + m.size.height - 40,
          );
        if (saved && visible) await window_.setPosition(new PhysicalPosition(saved.x, saved.y));
      } catch {
        // A remembered position is a convenience only.
      }
      await window_.onMoved(({ payload }) => {
        try {
          localStorage.setItem(PLACE, JSON.stringify({ x: payload.x, y: payload.y }));
        } catch {
          // As above.
        }
      });
    },
    startDrag: () => void getCurrentWindow().startDragging(),
  };
}

/** For a plain browser (`pnpm dev`, then /floating-demo.html): canned answers, no engine. */
function demoBridge(): Bridge {
  const channel = new BroadcastChannel("floating-demo");
  const handlers = new Map<string, ((payload: never) => void)[]>();
  const fire = (name: string, payload: unknown): void => {
    for (const handler of handlers.get(name) ?? []) handler(payload as never);
  };
  channel.onmessage = (event: MessageEvent<{ name: string; payload: unknown }>) =>
    fire(event.data.name, event.data.payload);
  const broadcast = (name: string, payload: unknown): void => {
    channel.postMessage({ name, payload });
    fire(name, payload);
  };
  const toParent = (what: string): void => window.parent.postMessage({ floating: what }, location.origin);
  return {
    on: async (name, handler) => {
      handlers.set(name, [...(handlers.get(name) ?? []), handler as (payload: never) => void]);
    },
    emit: broadcast,
    send: async () => {
      window.setTimeout(() => broadcast("said", { text: "This is a demo answer. Your AI replies here." }), 900);
    },
    listenStart: async () => {},
    listenStop: async () => "This is what I said out loud",
    history: async () => ({ turns: [], more: false }),
    aiStatus: async () => null,
    toggleHistory: () => toParent("toggle"),
    hideHistory: () => toParent("hide"),
    setUpWindow: async () => {},
    startDrag: () => {},
  };
}

export async function connect(): Promise<Bridge> {
  return "__TAURI_INTERNALS__" in window ? tauriBridge() : demoBridge();
}
