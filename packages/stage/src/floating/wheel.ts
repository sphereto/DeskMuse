// The wheel around the character: what is on each ring, and where things go. No DOM here, so it can be tested.

import type { IconName } from "./ui/icons";

/** What the wheel needs from the app around it. */
export interface Host {
  /** Tells the app the wheel is open or closed. Answers whether the voice is muted. */
  setOpen(open: boolean): Promise<boolean>;
  run(action: string): void;
  on(event: "ui-state" | "visibility", handler: (payload: { state?: string; visible?: boolean }) => void): void;
}

export type Ring = "first" | "more";

export interface Item {
  /** "more" switches rings; anything else is sent to the app. */
  id: string;
  name: string;
  /** What fits on the ring's slice, where the name is too long. */
  short?: string;
  icon: IconName;
  /** Present for on/off items. */
  on?: boolean;
}

export const STYLES = { ring: "Frosted ring", arc: "Side arc", halo: "Halo", card: "Compact card" } as const;
export type Style = keyof typeof STYLES;
const STYLE_KEY = "deskmuse.menuStyle";

/** The chosen look. The pages share one origin, so Settings saves it and the Stage reads it here. */
export function loadStyle(): Style {
  try {
    const saved = localStorage.getItem(STYLE_KEY);
    return saved !== null && Object.hasOwn(STYLES, saved) ? (saved as Style) : "ring";
  } catch {
    return "ring";
  }
}

export function saveStyle(style: Style): void {
  try {
    localStorage.setItem(STYLE_KEY, style);
  } catch {
    // Storage can be unavailable; the menu then stays as it was.
  }
}

/** The frosted ring's outer and inner edge. */
export const OUTER = 128;
export const INNER = 62;
/** From the centre to the halo's buttons. */
export const HALO = 96;
/** A press that travels this far is a flick towards something, not a click. */
export const FLICK_PX = 30;

function ringItems(ring: Ring, state: { listening: boolean; muted: boolean; quitArmed: boolean }): Item[] {
  if (ring === "more") {
    return [
      { id: "settings", name: "Settings", icon: "settings" },
      { id: "toggle", name: "Hide", icon: "hide" },
      { id: "quit", name: state.quitArmed ? "Confirm quit" : "Quit", icon: "quit" },
    ];
  }
  return [
    { id: "chat", name: "Chat", icon: "chat" },
    { id: "mic", name: state.listening ? "Stop mic" : "Mic", icon: "mic", on: state.listening },
    { id: "history", name: "History", icon: "history" },
    { id: "plans", name: "Plans", icon: "plans" },
    { id: "mute", name: state.muted ? "Unmute voice" : "Mute voice", short: state.muted ? "Unmute" : "Mute", icon: state.muted ? "muted" : "speaker", on: state.muted },
    { id: "more", name: "More", icon: "more" },
  ];
}

/** The card shows everything at once, so it has no More button. */
export function items(style: Style, ring: Ring, state: { listening: boolean; muted: boolean; quitArmed: boolean }): Item[] {
  if (style !== "card") return ringItems(ring, state);
  return [
    ...ringItems("first", state).filter((item) => item.id !== "more"),
    ...ringItems("more", state),
  ];
}

/** Where button `index` of `count` goes, from the centre. `side` is 1 to open rightwards, -1 leftwards. */
export function offset(style: Style, index: number, count: number, side: 1 | -1): { x: number; y: number } {
  if (style === "arc") {
    const bulge = Math.sin((Math.PI * (index + 0.5)) / count);
    return { x: side * Math.round(70 + 42 * bulge), y: Math.round((index - (count - 1) / 2) * 48) };
  }
  if (style === "halo") {
    const angle = Math.PI + (index / Math.max(count - 1, 1)) * Math.PI;
    return { x: Math.round(Math.cos(angle) * HALO), y: Math.round(Math.sin(angle) * HALO) };
  }
  const angle = (index / count) * 2 * Math.PI - Math.PI / 2;
  const radius = (OUTER + INNER) / 2;
  return { x: Math.round(Math.cos(angle) * radius), y: Math.round(Math.sin(angle) * radius) };
}

/** One slice of the ring as a CSS path, in a box whose middle is the ring's centre. */
export function wedge(index: number, count: number): string {
  const half = Math.PI / count - 0.015;
  const middle = (index / count) * 2 * Math.PI - Math.PI / 2;
  const at = (radius: number, angle: number): string =>
    `${(OUTER + radius * Math.cos(angle)).toFixed(1)} ${(OUTER + radius * Math.sin(angle)).toFixed(1)}`;
  const [from, to] = [middle - half, middle + half];
  return `M${at(OUTER, from)} A${OUTER} ${OUTER} 0 0 1 ${at(OUTER, to)} L${at(INNER, to)} A${INNER} ${INNER} 0 0 0 ${at(INNER, from)}Z`;
}

/** The button a flick by (dx, dy) points at, or -1. Lists (arc, card) are chosen by releasing over an item. */
export function flicked(style: Style, dx: number, dy: number, count: number): number {
  if (style === "arc" || style === "card" || Math.hypot(dx, dy) < FLICK_PX) return -1;
  if (style === "halo") {
    if (dy > 0) return -1;
    return Math.round((1 - Math.acos(dx / Math.hypot(dx, dy)) / Math.PI) * (count - 1));
  }
  const turn = (Math.atan2(dy, dx) + Math.PI / 2) / (2 * Math.PI);
  return ((Math.round(turn * count) % count) + count) % count;
}

/** How far each look reaches from its centre, when it opens rightwards. */
const REACH: Record<Style, { left: number; right: number; up: number; down: number }> = {
  ring: { left: 134, right: 134, up: 134, down: 134 },
  arc: { left: 24, right: 246, up: 170, down: 170 },
  halo: { left: 130, right: 130, up: 160, down: 28 },
  card: { left: 8, right: 260, up: 110, down: 110 },
};

/** The centre: at the pointer, moved in from the edges. Lists open leftwards when there is no room on the right. */
export function place(style: Style, x: number, y: number, width: number, height: number): { x: number; y: number; side: 1 | -1 } {
  const reach = REACH[style];
  const list = style === "arc" || style === "card";
  const side = list && x + reach.right > width ? -1 : 1;
  const left = side === 1 ? reach.left : reach.right;
  const right = side === 1 ? reach.right : reach.left;
  const clamp = (v: number, low: number, high: number, size: number): number =>
    size < low + high ? size / 2 : Math.min(Math.max(v, low), size - high);
  return { x: clamp(x, left, right, width), y: clamp(y, reach.up, reach.down, height), side };
}
