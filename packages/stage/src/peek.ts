// Behind a window, looking out from its side: which side, how far out she leans, and what of her is covered.

import { Smoothed } from "./motion";
import type { Side } from "./locomotion";

/** One side of a window she can look out from, as the native side reports it (`crates/brain/src/behind.rs`). */
export interface Hideout {
  id: number;
  side: Side;
  x: number;
  /** Height of the window's top edge above the floor line. */
  top: number;
  /** Heights above the floor at which there is room for her head, as `[low, high]`. */
  open: [number, number][];
  /** What covers her there, as `[left, top, right, bottom]` in Stage pixels. */
  covers: [number, number, number, number][];
}

/** Let go this close to a side (at her normal size) she goes behind it. */
const SNAP_PX = 42;
/** She has to be held there for a moment, so that she is not caught by every window on the way. */
const DWELL_S = 0.2;
/** As `HEAD_MARGIN_PX` in the engine. */
const HEAD_MARGIN_PX = 40;

export const outward = (side: Side): -1 | 1 => (side === "left" ? -1 : 1);

/** The side she would go behind if she were let go here. `head` is the height of her head above the floor. */
export function hideoutAt(hideouts: Hideout[], x: number, head: number, size: number): Hideout | null {
  let best: Hideout | null = null;
  for (const at of hideouts) {
    const distance = Math.abs(at.x - x);
    const room = at.open.some(([low, high]) => head >= low + HEAD_MARGIN_PX && head <= high - HEAD_MARGIN_PX);
    if (room && distance <= SNAP_PX * size && (!best || distance < Math.abs(best.x - x))) best = at;
  }
  return best;
}

/** While she is held: the place she has been over for long enough. */
export class Snap<Place> {
  constructor(private readonly key: (at: Place) => string) {}

  private over = "";
  private time = 0;

  /** She was there already when she was picked up. */
  hold(at: Place): void {
    this.over = this.key(at);
    this.time = DWELL_S;
  }

  update(dt: number, at: Place | null): Place | null {
    const key = at ? this.key(at) : "";
    this.time = key === this.over ? this.time + dt : 0;
    this.over = key;
    return at && this.time >= DWELL_S ? at : null;
  }
}

/** Where her feet are, outward from the window's side (negative: behind it), in pixels at her normal size, and how far
 *  she leans (radians, positive is outward). */
interface Lean {
  out: number;
  lean: number;
}

const LOOKING: Lean = { out: -24, lean: 0.36 };
const CLOSE: Lean = { out: -6, lean: 0.38 };
const SEEKING: Lean = { out: -45, lean: 0.36 };
const GONE: Lean = { out: -150, lean: 0 };
/** Every so often she ducks behind the window and looks out again. */
const DUCK_EVERY_S = [22, 50] as const;
const DUCK_S = 1.1;

export interface PeekSignals {
  /** The pointer is near, or she is speaking: she leans out further. */
  attentive: boolean;
  seek: boolean;
}

export class Peeker {
  private readonly out = new Smoothed();
  private readonly lean = new Smoothed();
  private next = 0;
  private duck = 0;

  constructor(private readonly random: () => number = Math.random) {
    this.plan();
  }

  /** She has just gone there. `out`: how far outward she was (let go there), or null to come up from behind it. */
  start(out: number | null): void {
    this.out.value = out ?? GONE.out;
    this.lean.value = 0;
    this.duck = 0;
    this.plan();
  }

  update(dt: number, { attentive, seek }: PeekSignals): Lean & { moving: boolean } {
    if (this.duck > 0) this.duck -= dt;
    else if (attentive || seek) this.plan();
    else if ((this.next -= dt) <= 0) {
      this.duck = DUCK_S;
      this.plan();
    }
    const want = seek ? SEEKING : attentive ? CLOSE : this.duck > 0 ? GONE : LOOKING;
    const out = this.out.step(want.out, dt, 7);
    const lean = this.lean.step(want.lean, dt, 7);
    return { out, lean, moving: Math.abs(out - want.out) > 1 };
  }

  private plan(): void {
    const [low, high] = DUCK_EVERY_S;
    this.next = low + (high - low) * this.random();
  }
}

export const FOLD_S = 0.3;

/** Folding up in one place and unfolding in another, for when she goes somewhere far off. */
export class Hop<Place> {
  private time = Infinity;
  private from: Place | null = null;
  private unfold = true;

  start(from: Place, unfold: boolean): void {
    this.from = from;
    this.unfold = unfold;
    this.time = 0;
  }

  stop(): void {
    this.time = Infinity;
  }

  /** Call every frame. `place`: where she still is, or null once she is at the new one. `folded`: 0 to 1. */
  update(dt: number): { place: Place | null; folded: number; active: boolean } {
    this.time += dt;
    if (this.time < FOLD_S) return { place: this.from, folded: this.time / FOLD_S, active: true };
    if (this.unfold && this.time < 2 * FOLD_S) return { place: null, folded: 2 - this.time / FOLD_S, active: true };
    return { place: null, folded: 0, active: false };
  }
}
