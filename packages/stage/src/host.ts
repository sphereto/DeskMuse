// The bridge between the renderer and whatever hosts it: the Tauri shell (real use) or a plain browser tab
// (development and tests). The rest of the code only talks to this interface.

import { CLIP_SLOTS, type ClipSlot } from "./clips";
import type { Presence } from "./around";
import type { MusicState } from "./dance";
import type { Due } from "./loom";
import type { Shape } from "./hitmap";
import type { Hideout } from "./peek";
import type { SqueezeDone, SqueezeOffer } from "./squeeze";
import type { BodyEvent, BodyView, Directive, EngineEvent, Floor, Perch } from "./locomotion";

export interface CursorPoint {
  x: number;
  y: number;
}

export interface RendererOptions {
  /** How far above the bottom of the screen her feet rest. Optional: the engine and renderer share this number. */
  floorMarginPx?: number;
  debug: boolean;
  quality: string | null;
  /** How big to draw her, as a share of the normal size. */
  size: number;
  /** `?idle=stretch` in a browser tab holds that gesture. */
  idlePreview?: string | null;
  logLoad?: boolean;
}

export interface ClipFile {
  slot: ClipSlot;
  /** The file name without its ending: the slot, or the slot and a name of its own ("dance.salsa"). */
  name: string;
}

/** What the windows on the desktop offer her. */
export interface Places {
  perches: Perch[];
  hideouts: Hideout[];
}

export interface Host {
  readonly kind: "tauri" | "browser";
  /** Cursor position in CSS pixels from the window's top-left, even while clicks fall through. */
  onCursor(callback: (point: CursorPoint) => void): void;
  /** Called with false when a full-screen app is in front, true when she may draw again. */
  onVisibility(callback: (visible: boolean) => void): void;
  /** Tells the native side where she is, so it knows when to accept mouse input. */
  publishHitShapes(shapes: Shape[]): void;
  /** The first frame is on screen; the native side may show the window. */
  ready(): void;
  /** Start-up options: from environment variables in the app, from the query string in a browser tab. */
  options(): Promise<RendererOptions>;
  /** Sends a line to the terminal that started the app (the Stage window has no visible console). */
  log(message: string): void;
  /** Raw bytes of the model she wears, or with `builtIn` of the one she came with. */
  loadModel(builtIn: boolean): Promise<ArrayBuffer>;
  /** She cannot be shown at all: tell the user why, outside this window. */
  cannotShow(why: "model" | "graphics"): void;
  /** The user gave her another model: load it again. */
  onCharacter(callback: () => void): void;
  /** That model cannot be shown. Resolves to true when there is another one to load instead. */
  characterFailed(reason: string): Promise<boolean>;
  /** Music started, stopped, or its beat moved. */
  onMusic(callback: (music: MusicState) => void): void;
  /** Another graphics preset is wanted (a new choice, or the power cable). */
  onGraphics(callback: (quality: string) => void): void;
  /** The animation clips there are. */
  listClips(): Promise<ClipFile[]>;
  /** The bytes of one of those clips. */
  loadClip(name: string): Promise<ArrayBuffer>;
  /** Clips were added. `name` is the one to show now. */
  onClips(callback: (name: string) => void): void;
  /** The clip just added cannot be used. */
  clipFailed(name: string, reason: string): void;
  /** Tells the engine how much floor there is and learns where she is. Null when there is no engine to ask. */
  engineAttach(floor: Floor): Promise<BodyView | null>;
  /** Called whenever the engine starts a new activity. */
  onEngineEvent(callback: (event: EngineEvent) => void): void;
  /** The window edges she can sit on or hide at right now (none when the host cannot see windows). */
  getSurfaces(): Promise<Places>;
  /** Called whenever the window edges change. */
  onSurfaces(callback: (places: Places) => void): void;
  /** Tells the engine what the user did to her (picked her up, let go, poked her, came near). */
  bodyEvent(event: BodyEvent): void;
  /** Called when the user changes her size in the settings. */
  onSize(callback: (size: number) => void): void;
  /** She started or stopped speaking: the mouth timeline. */
  onMouth(callback: (frameMs: number, levels: number[]) => void): void;
  /** Words for her bubble that she does not say aloud, like "Listening…". A duration of 0 removes the bubble. */
  onCaption(callback: (text: string, durationMs: number) => void): void;
  /** Something is due, or (null) has been dealt with. */
  onDue(callback: (due: Due | null) => void): void;
  /** The user's answer: null for done, or how many minutes to put it off. */
  answerDue(snooze: number | null): void;
  /** What the user is doing changed. */
  onPresence(callback: (presence: Presence) => void): void;
  /** Her voice was turned off or on. */
  onMuted(callback: (muted: boolean) => void): void;
  /** Opens the chat window (she was double-clicked). */
  openChat(): void;
  onDragOver(callback: (over: boolean) => void): void;
  onSqueezeOffer(callback: (offer: SqueezeOffer | null) => void): void;
  squeeze(id: number, level: number): Promise<SqueezeDone>;
  showCopy(id: number): Promise<void>;
}

interface TauriWindow {
  __TAURI_INTERNALS__?: unknown;
}

export async function createHost(): Promise<Host> {
  const native = (window as unknown as TauriWindow).__TAURI_INTERNALS__ !== undefined;
  return native ? createTauriHost() : createBrowserHost();
}

async function createTauriHost(): Promise<Host> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  return {
    kind: "tauri",
    onCursor(callback) {
      void listen<CursorPoint>("cursor", (event) => callback(event.payload));
    },
    onVisibility(callback) {
      void listen<{ visible: boolean }>("visibility", (event) => callback(event.payload.visible));
    },
    publishHitShapes(shapes) {
      void invoke("set_hit_shapes", { shapes });
    },
    ready() {
      void invoke("stage_ready");
    },
    log(message) {
      void invoke("renderer_log", { message });
    },
    async options() {
      return invoke<RendererOptions>("renderer_options");
    },
    async loadModel(builtIn) {
      return invoke<ArrayBuffer>("read_model", { builtIn });
    },
    cannotShow(why) {
      void invoke("cannot_show", { why });
    },
    onCharacter(callback) {
      void listen("character-changed", () => callback());
    },
    async characterFailed(reason) {
      return invoke<boolean>("character_failed", { reason });
    },
    onMusic(callback) {
      void listen<MusicState>("music", (event) => callback(event.payload));
    },
    onGraphics(callback) {
      void listen<string>("graphics", (event) => callback(event.payload));
    },
    async listClips() {
      try {
        return await invoke<ClipFile[]>("list_animations");
      } catch {
        return [];
      }
    },
    async loadClip(name) {
      return invoke<ArrayBuffer>("read_animation", { name });
    },
    onClips(callback) {
      void listen<string>("clips-changed", (event) => callback(event.payload));
    },
    clipFailed(name, reason) {
      void invoke("clip_failed", { name, reason });
    },
    async engineAttach(floor) {
      try {
        return await invoke<BodyView>("engine_attach", {
          minX: floor.minX,
          maxX: floor.maxX,
          hideInset: floor.hideInset,
          peekInset: floor.peekInset,
        });
      } catch (error) {
        void invoke("renderer_log", { message: `engine attach failed: ${String(error)}` });
        return null;
      }
    },
    onEngineEvent(callback) {
      void listen<EngineEvent>("engine-event", (event) => callback(event.payload));
    },
    bodyEvent(event) {
      void invoke("engine_body_event", { event });
    },
    onMouth(callback) {
      void listen<{ frameMs: number; levels: number[] }>("mouth", (event) =>
        callback(event.payload.frameMs, event.payload.levels),
      );
    },
    onCaption(callback) {
      void listen<{ text: string; durationMs: number }>("caption", (event) =>
        callback(event.payload.text, event.payload.durationMs),
      );
    },
    onSize(callback) {
      void listen<number>("size", (event) => callback(event.payload));
    },
    onDue(callback) {
      void listen<Due | null>("due", (event) => callback(event.payload));
    },
    answerDue(snooze) {
      void invoke("due_answer", { snooze });
    },
    onPresence(callback) {
      void listen<Presence>("presence", (event) => callback(event.payload));
    },
    onMuted(callback) {
      void listen<boolean>("muted", (event) => callback(event.payload));
    },
    openChat() {
      void invoke("open_chat");
    },
    onDragOver(callback) {
      void listen<boolean>("drag-over", (event) => callback(event.payload));
    },
    onSqueezeOffer(callback) {
      void listen<SqueezeOffer | null>("squeeze-offer", (event) => callback(event.payload));
    },
    squeeze(id, level) {
      return invoke<SqueezeDone>("squeeze_run", { id, level });
    },
    showCopy(id) {
      return invoke("squeeze_show", { id });
    },
    async getSurfaces() {
      try {
        return await invoke<Places>("get_surfaces");
      } catch {
        return { perches: [], hideouts: [] };
      }
    },
    onSurfaces(callback) {
      void listen<Places>("surfaces", (event) => callback(event.payload));
    },
  };
}

/** A made-up window for `?demo=perch` in a browser tab: its top edge is 300 px above the floor. */
const demoPerch: Perch = { id: 1, left: 300, right: 900, y: 300, visible: [[300, 900]] };

const demoBox = { left: 320, top: 140, right: 820, bottom: 560 };
const demoHideouts: Hideout[] = (["left", "right"] as const).map((side) => {
  const top = window.innerHeight - 48 - demoBox.top;
  return {
    id: 1,
    side,
    x: demoBox[side],
    top,
    open: [[top - (demoBox.bottom - demoBox.top), top]],
    covers: [[demoBox.left, demoBox.top, demoBox.right, demoBox.bottom]],
  };
});

/** Something to hide behind or sit on, under the page's own drawing. */
function demoWindow({ left, top, right, bottom }: typeof demoBox): void {
  const box = document.createElement("div");
  box.style.cssText = `position:fixed;left:${left}px;top:${top}px;width:${right - left}px;height:${bottom - top}px;background:#e8ecf4;z-index:-1`;
  document.body.append(box);
}

function createBrowserHost(): Host {
  const params = new URLSearchParams(window.location.search);
  let tellDue: (due: Due | null) => void = () => {};
  return {
    kind: "browser",
    onCursor(callback) {
      window.addEventListener("pointermove", (e) => callback({ x: e.clientX, y: e.clientY }));
    },
    onVisibility(callback) {
      document.addEventListener("visibilitychange", () => callback(!document.hidden));
    },
    onSize() {},
    onMouth() {},
    onCaption() {},
    // `?due=tea&kind=timer&times=1` has something come due after three seconds.
    onDue(callback) {
      tellDue = callback;
      const title = params.get("due");
      if (title === null) return;
      const kind = (params.get("kind") ?? "timer") as Due["kind"];
      const times = Number(params.get("times") ?? 1);
      window.setTimeout(() => callback({ kind, title, more: Number(params.get("more") ?? 0), times }), 3000);
    },
    answerDue(snooze) {
      console.log(`due answered: ${snooze}`);
      tellDue(null);
    },
    // `?doing=video` or `?late=1` (add `&away=1` to see her asleep).
    onPresence(callback) {
      const doing = (params.get("doing") ?? "other") as Presence["doing"];
      callback({ doing, late: params.get("late") === "1", away: params.get("away") === "1" });
    },
    onMuted(callback) {
      if (params.get("muted") === "1") window.setTimeout(() => callback(true), 3000);
    },
    openChat() {
      console.log("open chat");
    },
    onDragOver() {},
    onSqueezeOffer() {},
    squeeze: async () => ({ line: "Only the desktop app can do that.", saved: false }),
    showCopy: async () => {},
    publishHitShapes() {},
    ready() {},
    log(message) {
      console.log(message);
    },
    async options() {
      return { debug: params.get("debug") === "1", quality: params.get("quality"), size: Number(params.get("size") ?? 1), idlePreview: params.get("idle") };
    },
    // Koharu herself, from the development server (vite.config.ts), or `?model=<address>`.
    async loadModel(builtIn) {
      const response = await fetch((!builtIn && params.get("model")) || "koharu.vrm");
      if (!response.ok) throw new Error(`no model: ${response.status}`);
      return response.arrayBuffer();
    },
    cannotShow(why) {
      document.body.append(`She cannot be shown (${why}).`);
    },
    onCharacter() {},
    characterFailed: async () => false,
    // `?music=120` pretends music at 120 beats a minute is playing; `?music=none` music without a beat.
    onMusic(callback) {
      const music = params.get("music");
      if (!music) return;
      const bpm = Number(music) || null;
      const report = (): void => callback({ playing: true, bpm, sinceBeatMs: bpm ? performance.now() % (60_000 / bpm) : 0 });
      report();
      window.setInterval(report, 1000);
    },
    onGraphics() {},
    // `?clips=idle.stand,dance.salsa` loads `<name>.vrma` files from beside the page.
    async listClips() {
      const names = (params.get("clips") ?? "").split(",");
      return names.flatMap((name) => {
        const slot = CLIP_SLOTS.find((s) => name === s || name.startsWith(`${s}.`));
        return slot ? [{ slot, name }] : [];
      });
    },
    async loadClip(name) {
      const response = await fetch(`${name}.vrma`);
      if (!response.ok) throw new Error(`no file for ${name}`);
      return response.arrayBuffer();
    },
    onClips() {},
    clipFailed() {},
    // A browser tab has no engine. `?walk=1` plays a back-and-forth walk so the animation can be looked at;
    // `?demo=rest|sleep|react-<kind>` shows her resting or reacting (the reaction is frozen part-way through);
    // `?demo=behind|behindRight|seek|seekRight` puts her behind a window (drawn by the page).
    // `?demo=hide|peek` (left edge) or `?demo=hideRight|peekRight` shows her hiding; without any of these she just
    // stands at the right-hand end of the floor.
    async engineAttach(floor) {
      const startMs = 0;
      const demo = params.get("demo");
      let directive: Directive = { type: "stand", x: floor.maxX };
      if (params.get("walk") === "1") {
        directive = { type: "goTo", fromX: floor.minX, toX: floor.maxX, speedPxPerS: 100, startMs };
      } else if (demo === "rest" || demo === "sleep") {
        directive = { type: "settle", x: floor.maxX, pose: demo === "rest" ? "sit" : "sleep" };
      } else if (demo?.startsWith("react-")) {
        // Plays one reaction on a loop's worth of time: a long duration, started at engine time zero.
        directive = { type: "react", x: floor.maxX, kind: demo.slice(6), startMs: 0, durationMs: 1_000_000 };
      } else if (demo === "perch") {
        directive = { type: "perch", windowId: demoPerch.id, relX: 300, x: demoPerch.left + 300, y: demoPerch.y };
      } else if (demo?.startsWith("behind") || demo?.startsWith("seek")) {
        const at = demoHideouts[demo.endsWith("Right") ? 1 : 0]!;
        directive = { type: "behind", windowId: at.id, side: at.side, x: at.x, y: 60, belowTop: at.top - 60, head: 280, seek: demo.startsWith("seek") };
      } else if (demo && demo !== "say") {
        const side = demo.endsWith("Right") ? "right" : "left";
        const sign = side === "left" ? -1 : 1;
        const edge = side === "left" ? floor.minX : floor.maxX;
        directive = {
          type: "hide",
          side,
          hiddenX: edge + sign * floor.hideInset,
          peekX: edge + sign * floor.peekInset,
          peeking: demo.startsWith("peek"),
        };
      }
      return { nowMs: startMs, activity: "browser", floor, directive };
    },
    onEngineEvent(callback) {
      // `?demo=say` has her speak a line a moment after the page opens (a long one, so it can be looked at).
      if (params.get("demo") === "say") {
        const wait = params.has("due") ? 4100 : 600;
        window.setTimeout(() => {
          callback({
            // Older than the starting directive, so the body ignores it and only the words are used.
            atMs: -1,
            activity: "browser",
            directive: { type: "stand", x: 0 },
            say: { text: params.get("text") ?? "Welcome back! I missed you.", durationMs: 600_000 },
          });
        }, wait);
      }
    },
    bodyEvent() {},
    async getSurfaces() {
      const demo = params.get("demo") ?? "";
      if (demo.startsWith("behind") || demo.startsWith("seek")) demoWindow(demoBox);
      if (demo === "perch") {
        const top = window.innerHeight - 48 - demoPerch.y;
        demoWindow({ left: demoPerch.left, top, right: demoPerch.right, bottom: top + 260 });
      }
      return { perches: demo === "perch" ? [demoPerch] : [], hideouts: demoHideouts };
    },
    onSurfaces() {},
  };
}
