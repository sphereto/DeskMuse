// How she shows a reaction: a facial expression, a head movement and a little bounce, shaped over time.
//
// The engine only says which kind of reaction ("huff", "happy"...) and for how long. Everything about how it looks
// lives here, as a pure function of the kind and the time, so it can be tested without drawing anything. Real
// animation clips replace the head and body movement later (Slice 4); the kinds stay the same.

import type { ArmPoseName } from "./arms";

/** The expressions every VRM model has (VRM 1.0 preset names). */
export type Expression = "happy" | "angry" | "surprised" | "relaxed" | "sad";

export const EXPRESSIONS: readonly Expression[] = ["happy", "angry", "surprised", "relaxed", "sad"];

export interface Emote {
  /** Which expression to show, or null for a plain face. */
  expression: Expression | null;
  /** How strongly, 0 to 1. */
  weight: number;
  /** Extra head turn and nod, in radians (pitch positive = chin down). */
  headYaw: number;
  headPitch: number;
  /** A small hop, in meters. */
  bob: number;
  /** How far one hand is raised to wave, 0 to 1, and where the hand is in its swing (-1 to 1). */
  wave: number;
  swing: number;
  /** What her hands do about it, and how much, 0 to 1. */
  arms: ArmPoseName | null;
  armsWeight: number;
  /** Chest forward (radians), and shoulders lifted. */
  lean: number;
  shrug: number;
  /** Faces on top of `expression`: what her words feel like (see `MoodFace`), 0 to 1 each. */
  faces?: Partial<Record<Expression, number>>;
}

export const NEUTRAL: Emote = { expression: null, weight: 0, headYaw: 0, headPitch: 0, bob: 0, wave: 0, swing: 0, arms: null, armsWeight: 0, lean: 0, shrug: 0 };

/** 0 to 1 and back to 0: eases in over `attack`, holds, eases out over `release` (all in seconds). */
export function envelope(elapsedS: number, durationS: number, attack: number, release: number): number {
  if (elapsedS <= 0 || elapsedS >= durationS) return 0;
  const inn = Math.min(1, elapsedS / attack);
  const out = Math.min(1, (durationS - elapsedS) / release);
  const t = Math.min(inn, out);
  return t * t * (3 - 2 * t); // smoothstep, so the start and the end are gentle
}

interface Recipe {
  expression: Expression;
  weight: number;
  /** Head shake: amplitude (radians) and speed (radians per second). */
  shake?: [number, number];
  /** Head droop or lift, held for the whole reaction (radians, chin down positive). */
  pitch?: number;
  /** A nod: amplitude and speed. */
  nod?: [number, number];
  /** A hop: height in meters and speed. */
  hop?: [number, number];
  /** Slow side-to-side sway (radians). */
  sway?: number;
  /** What her hands do. With more than one, how long the reaction lasts picks, so she is not always the same. */
  arms?: readonly (ArmPoseName | null)[];
  /** Chest forward, and shoulders lifted (radians). */
  lean?: number;
  shrug?: number;
  /** Raises a hand and waves it. */
  wave?: boolean;
}

const RECIPES: Record<string, Recipe> = {
  notice: { expression: "surprised", weight: 0.6, pitch: -0.12, lean: -0.05, shrug: 0.06 },
  huff: { expression: "angry", weight: 0.55, shake: [0.28, 16], arms: ["hips"], lean: 0.05 },
  annoyed: { expression: "angry", weight: 0.95, shake: [0.2, 12], pitch: 0.16, arms: ["hips"], lean: 0.1, shrug: 0.05 },
  upset: { expression: "sad", weight: 0.9, pitch: 0.2, arms: ["front"], lean: 0.08, shrug: 0.08 },
  happy: { expression: "happy", weight: 1, nod: [0.07, 7], hop: [0.012, 9], arms: ["chest"], shrug: 0.1 },
  groggy: { expression: "relaxed", weight: 0.6, pitch: 0.28, sway: 0.12, lean: 0.08 },
  // She turns to you while she answers: a soft smile and a small attentive nod.
  talk: { expression: "relaxed", weight: 0.45, nod: [0.05, 5], pitch: -0.03, arms: ["tell", null, "chest"], lean: 0.03 },
  // After a fall: a start and a little hop, or woozy and swaying.
  // Something is due: she waves to catch your eye.
  alert: { expression: "happy", weight: 0.8, hop: [0.015, 8], wave: true },
  startled: { expression: "surprised", weight: 0.9, pitch: -0.1, hop: [0.02, 10], arms: ["palms"], lean: -0.1, shrug: 0.14 },
  dizzy: { expression: "sad", weight: 0.5, pitch: 0.2, sway: 0.25, shake: [0.1, 5], lean: 0.06 },
};

/** The look at `elapsedMs` into a reaction of `kind` that lasts `durationMs`. Unknown kinds are a plain face. */
export function emoteFor(kind: string, elapsedMs: number, durationMs: number): Emote {
  const recipe = RECIPES[kind];
  if (!recipe) return NEUTRAL;
  const t = elapsedMs / 1000;
  const total = durationMs / 1000;
  const e = envelope(t, total, 0.15, Math.min(0.5, total / 2));
  const shake = recipe.shake ? Math.sin(t * recipe.shake[1]) * recipe.shake[0] : 0;
  const nod = recipe.nod ? Math.sin(t * recipe.nod[1]) * recipe.nod[0] : 0;
  const sway = recipe.sway ? Math.sin(t * 2.2) * recipe.sway : 0;
  const hop = recipe.hop ? Math.abs(Math.sin(t * recipe.hop[1])) * recipe.hop[0] : 0;
  const arms = recipe.arms?.[Math.floor(durationMs / 10) % recipe.arms.length] ?? null;
  return {
    expression: recipe.expression,
    weight: recipe.weight * e,
    headYaw: (shake + sway) * e,
    headPitch: ((recipe.pitch ?? 0) + nod) * e,
    bob: hop * e,
    wave: recipe.wave ? envelope(t, total, 0.4, Math.min(0.6, total / 2)) : 0,
    swing: recipe.wave ? Math.sin(t * 9) : 0,
    arms,
    // Arms are heavier than a face. In a very short reaction they would only twitch.
    armsWeight: arms && total >= 0.9 ? envelope(t, total, 0.35, Math.min(0.55, total / 2)) * (arms === "tell" ? 0.9 + 0.1 * Math.sin(t * 4) : 1) : 0,
    lean: (recipe.lean ?? 0) * e,
    shrug: (recipe.shrug ?? 0) * e,
  };
}

/** Every kind the renderer knows how to show (the tests check the shipped profile uses only these). */
export const KNOWN_KINDS: readonly string[] = Object.keys(RECIPES);

/** What each mood of her words does to her face and head (pitch positive = chin down, yaw = turned aside). */
const MOOD_LOOKS: Record<string, { faces: Partial<Record<Expression, number>>; pitch?: number; yaw?: number }> = {
  happy: { faces: { happy: 0.7 }, pitch: -0.03 },
  excited: { faces: { happy: 0.95 }, pitch: -0.08 },
  sad: { faces: { sad: 0.8 }, pitch: 0.14 },
  angry: { faces: { angry: 0.65 }, pitch: 0.05, yaw: 0.1 },
  // There is no standard blush: a small smile and eyes that would rather look elsewhere.
  shy: { faces: { relaxed: 0.45, sad: 0.2 }, pitch: 0.13, yaw: 0.2 },
  surprised: { faces: { surprised: 0.75 }, pitch: -0.1 },
};
/** How fast a feeling comes to her face, and how much slower it leaves (per second). */
const MOOD_IN = 9;
const MOOD_OUT = 2.2;

/** Lets her face follow the mood of the words she is saying, and linger a little after them. */
export class MoodFace {
  private readonly faces = new Map<Expression, number>();
  private pitch = 0;
  private yaw = 0;

  /** `mood` is null while she says nothing; `free` is false when something else has her face. */
  step(mood: string | null, free: boolean, dt: number): Pick<Emote, "headPitch" | "headYaw"> & { faces: Partial<Record<Expression, number>> } {
    const look = free && mood ? MOOD_LOOKS[mood] : undefined;
    const ease = (from: number, to: number) =>
      from + (to - from) * (1 - Math.exp(-dt * (Math.abs(to) > Math.abs(from) || !free ? MOOD_IN : MOOD_OUT)));
    const faces: Partial<Record<Expression, number>> = {};
    for (const name of EXPRESSIONS) {
      const now = ease(this.faces.get(name) ?? 0, look?.faces[name] ?? 0);
      this.faces.set(name, now);
      if (now > 0.005) faces[name] = now;
    }
    this.pitch = ease(this.pitch, look?.pitch ?? 0);
    this.yaw = ease(this.yaw, look?.yaw ?? 0);
    return { faces, headPitch: this.pitch, headYaw: this.yaw };
  }
}
