// Page elements beside her: the card with the answers when something is due, and the sign she holds up when muted.

import type { Due } from "./loom";
import type { Shape } from "./hitmap";

const HEADINGS: Record<Due["kind"], string> = { timer: "Time’s up", reminder: "Reminder", alarm: "Wake up" };
const SNOOZE_MINUTES = 5;

/** The answers under her while she fills the screen. `answer(null)` is done, a number is minutes more. */
export class DueCard {
  private readonly card = document.createElement("div");
  private shown = "";

  constructor(private readonly answer: (snooze: number | null) => void) {
    this.card.className = "due-card";
    this.card.hidden = true;
    document.body.append(this.card);
  }

  show(due: Due | null): void {
    const key = due ? JSON.stringify([due.kind, due.title, due.more]) : "";
    if (key === this.shown) return;
    this.shown = key;
    this.card.hidden = !due;
    if (!due) return;
    const heading = document.createElement("small");
    heading.textContent = HEADINGS[due.kind];
    const title = document.createElement("b");
    title.textContent = due.title; // the user's own words are text, never markup
    title.hidden = due.title === "";
    const more = document.createElement("small");
    more.textContent = `and ${due.more} more`;
    more.hidden = due.more === 0;
    const row = document.createElement("div");
    row.className = "row";
    const button = (label: string, style: string, snooze: number | null): HTMLButtonElement => {
      const made = document.createElement("button");
      made.textContent = label;
      made.className = style;
      made.onclick = () => {
        // One answer is enough; the card goes when the engine agrees.
        for (const b of row.querySelectorAll("button")) b.disabled = true;
        this.answer(snooze);
      };
      return made;
    };
    row.append(
      button(`${SNOOZE_MINUTES} more minutes`, "quiet", SNOOZE_MINUTES),
      button(due.kind === "alarm" ? "I’m up" : "Done", "go", null),
    );
    this.card.replaceChildren(heading, title, more, row);
  }

  rect(): Shape | null {
    return this.card.hidden ? null : rectOf(this.card);
  }
}

export function rectOf(element: HTMLElement): Shape {
  const r = element.getBoundingClientRect();
  return { kind: "rect", x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) };
}

const SIGN_S = 5;

/** "My voice is off": she holds the sign up for a few seconds. */
export class MuteSign {
  private readonly sign = document.createElement("div");
  private left = 0;
  private weight = 0;

  constructor() {
    this.sign.className = "mute-sign";
    this.sign.textContent = "shh… muted";
    this.sign.hidden = true;
    document.body.append(this.sign);
  }

  set(muted: boolean): void {
    this.left = muted ? SIGN_S : 0;
  }

  /** The arm pose for holding it. `free` is false when her hands are needed. */
  update(dt: number, free: boolean, head: { x: number; y: number }, pxPerMeter: number): { weight: number; gap: number } | null {
    this.left = free ? Math.max(0, this.left - dt) : 0;
    this.weight += ((this.left > 0 ? 1 : 0) - this.weight) * Math.min(1, dt * 8);
    if (this.weight < 0.01) this.weight = 0;
    this.sign.hidden = this.weight < 0.35 || !free;
    if (this.weight === 0) return null;
    Object.assign(this.sign.style, {
      width: `${0.36 * pxPerMeter}px`,
      height: `${0.2 * pxPerMeter}px`,
      fontSize: `${0.055 * pxPerMeter}px`,
      left: `${head.x}px`,
      top: `${head.y + 0.44 * pxPerMeter}px`,
      opacity: `${Math.min(1, (this.weight - 0.35) * 2.5)}`,
    });
    return { weight: this.weight, gap: -0.5 };
  }
}
