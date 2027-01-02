// Dancing to music. The native side says that music is playing and where the beat is; this decides how she moves.
//
// Made in code, like the idle movement. A `dance.vrma` clip replaces it. No three.js here, so it is easy to test.

import { STILL, type IdlePose } from "./idle";

export interface MusicState {
  playing: boolean;
  /** Null while no steady beat is heard (talking, or very soft music). */
  bpm: number | null;
  /** How long ago the latest beat was. */
  sinceBeatMs: number;
}

/** Offsets on top of her standing pose, beyond what an idle gesture can do. Angles in radians. */
export interface DanceLimbs {
  /** Both knees bent this much, feet staying on the floor. */
  knees: number;
  /** Turn of the whole body. */
  turn: number;
  /** Each arm lifted out from her side, and its elbow bent forward. */
  leftArm: number;
  rightArm: number;
  leftElbow: number;
  rightElbow: number;
  /** Each hand held up by her shoulder, palm out, 0 to 1. */
  leftPaw: number;
  rightPaw: number;
  /** Each heel lifted behind her, 0 to 1. */
  leftHeel: number;
  rightHeel: number;
}

export interface Dance {
  body: IdlePose;
  limbs: DanceLimbs;
}

const NO_LIMBS: DanceLimbs = { knees: 0, turn: 0, leftArm: 0, rightArm: 0, leftElbow: 0, rightElbow: 0, leftPaw: 0, rightPaw: 0, leftHeel: 0, rightHeel: 0 };

export type Move = "sway" | "bounce" | "twist" | "swing";
const MOVES: readonly Move[] = ["bounce", "swing", "twist", "sway"];
/** She changes to another move after this many beats. */
const BEATS_PER_MOVE = 16;
/** With music but no clear beat she only sways, at this calm speed. */
const CALM_BPM = 72;

const TAU = Math.PI * 2;

/** The pose of a move `beats` into the music. Everything repeats every 4 beats, and lands on the beat. */
export function movePose(move: Move, beats: number): Dance {
  // Lowest exactly on the beat, up between beats.
  const dip = 0.5 + 0.5 * Math.cos(beats * TAU);
  // Left on one beat, right on the next.
  const side = Math.cos(beats * Math.PI);
  // One slow turn over four beats.
  // The heel on the side she moves away from comes up.
  const heels = { leftHeel: Math.max(0, -side), rightHeel: Math.max(0, side) };
  const slow = Math.sin((beats * TAU) / 4);
  switch (move) {
    case "sway":
      return {
        body: { ...STILL, hipsShift: 0.045 * side, spineRoll: 0.1 * side, headRoll: -0.15 * side, headYaw: 0.1 * slow, smile: 0.4 },
        limbs: { ...NO_LIMBS, knees: 0.09 * dip, turn: 0.07 * side, leftArm: 0.14 + 0.1 * side, rightArm: 0.14 - 0.1 * side, leftElbow: 0.35 + 0.15 * side, rightElbow: 0.35 - 0.15 * side, leftHeel: 0.35 * heels.leftHeel, rightHeel: 0.35 * heels.rightHeel },
      };
    case "bounce":
      return {
        body: { ...STILL, headPitch: 0.08 * dip, headRoll: -0.12 * side, hipsShift: 0.025 * side, spineRoll: 0.07 * side, chestPitch: 0.03 * dip, smile: 0.7 },
        limbs: { ...NO_LIMBS, knees: 0.22 * dip, turn: 0.06 * side, leftPaw: 0.8 + 0.2 * side, rightPaw: 0.8 - 0.2 * side, ...heels },
      };
    case "twist":
      return {
        body: { ...STILL, hipsShift: 0.03 * side, headYaw: -0.15 * side, headRoll: 0.06 * side, smile: 0.6 },
        limbs: { ...NO_LIMBS, knees: 0.16 * dip, turn: 0.25 * side, leftHeel: 0.6 * heels.leftHeel, rightHeel: 0.6 * heels.rightHeel, leftArm: 0.35, rightArm: 0.35, leftElbow: 0.9 + 0.4 * side, rightElbow: 0.9 - 0.4 * side },
      };
    case "swing":
      return {
        body: { ...STILL, hipsShift: 0.035 * side, spineRoll: 0.07 * side, headRoll: -0.08 * side, headPitch: 0.05 * dip, smile: 0.7 },
        limbs: { ...NO_LIMBS, knees: 0.14 * dip, turn: 0.12 * slow, leftHeel: 0.8 * heels.leftHeel, rightHeel: 0.8 * heels.rightHeel, leftArm: 0.45 + 0.35 * side, rightArm: 0.45 - 0.35 * side, leftElbow: 0.75, rightElbow: 0.75 },
      };
  }
}

function blend<T extends object>(a: T, b: T, amount: number): T {
  const out = { ...a } as Record<string, number>;
  const [from, to] = [a as Record<string, number>, b as Record<string, number>];
  for (const key of Object.keys(out)) out[key] = from[key]! + (to[key]! - from[key]!) * amount;
  return out as T;
}

const mix = (a: Dance, b: Dance, amount: number): Dance => ({
  body: blend(a.body, b.body, amount),
  limbs: blend(a.limbs, b.limbs, amount),
});

const REST: Dance = { body: STILL, limbs: NO_LIMBS };
/** Seconds to get into dancing, out of it, and from one move to the next. */
const IN_S = 1.2;
const OUT_S = 0.6;
const CHANGE_S = 0.8;
/** The native side reports every second. Silence from it this long means the music is gone. */
const STALE_MS = 5000;

export class Dancer {
  private music: MusicState = { playing: false, bpm: null, sinceBeatMs: 0 };
  private heardMs = -Infinity;
  private bpm = CALM_BPM;
  private beats = 0;
  /** Beats still to be made up (or waited for) to land on the music. Paid back smoothly. */
  private owed = 0;
  private weight = 0;
  private move: Move = "sway";
  private before: Move = "sway";
  private change = 1;
  private turnAt = BEATS_PER_MOVE;
  private next = 0;

  hear(music: MusicState, nowMs: number): void {
    this.music = music;
    this.heardMs = nowMs;
    if (!music.playing || music.bpm === null || !(music.bpm > 0)) return;
    this.bpm = music.bpm;
    const actual = (music.sinceBeatMs / 60_000) * music.bpm;
    const off = actual - this.beats;
    // The nearest beat, forward or back.
    this.owed = off - Math.round(off);
  }

  /** Music she would dance to is playing. */
  wants(nowMs: number): boolean {
    return this.music.playing && nowMs - this.heardMs < STALE_MS;
  }

  /** The dance for this frame, already eased, or null when she is not dancing at all. */
  update(dt: number, nowMs: number, free: boolean): Dance | null {
    const on = free && this.wants(nowMs);
    this.weight = Math.min(1, Math.max(0, this.weight + (on ? dt / IN_S : -dt / OUT_S)));
    if (this.weight === 0) {
      this.owed = 0;
      return null;
    }
    const steady = this.music.bpm !== null;
    const catchUp = this.owed * Math.min(1, dt * 3);
    this.owed -= catchUp;
    this.beats += ((steady ? this.bpm : CALM_BPM) / 60) * dt + catchUp;

    if (!steady) this.switchTo("sway");
    else if (this.beats >= this.turnAt || this.move === "sway") {
      if (this.change === 1) this.switchTo(MOVES[this.next++ % (MOVES.length - 1)]!);
      if (this.beats >= this.turnAt) this.turnAt = this.beats + BEATS_PER_MOVE;
    }
    this.change = Math.min(1, this.change + dt / CHANGE_S);
    const ease = (t: number): number => t * t * (3 - 2 * t);
    const pose = mix(movePose(this.before, this.beats), movePose(this.move, this.beats), ease(this.change));
    return mix(REST, pose, ease(this.weight));
  }

  private switchTo(move: Move): void {
    if (move === this.move || this.change < 1) return;
    this.before = this.move;
    this.move = move;
    this.change = 0;
  }
}

/** Sitting on a window she keeps her seat and only moves her upper body. */
export function seated(dance: Dance): Dance {
  const { headPitch, headRoll, smile, spineRoll } = dance.body;
  return { body: { ...STILL, headPitch, headRoll, smile, spineRoll: spineRoll * 0.6 }, limbs: NO_LIMBS };
}

/** Adds a dance to the idle movement. */
export function withDance(idle: IdlePose, dance: Dance | null): IdlePose {
  if (!dance) return idle;
  const out = { ...idle };
  for (const key of Object.keys(out) as (keyof IdlePose)[]) out[key] += dance.body[key];
  return out;
}
