// What she does with herself while she just stands. Arms hanging at her sides all day look like a shop dummy's, so she
// changes what her hands do every now and then. Her weight shifts separately (see `stance.ts`).
// No three.js here, so it is easy to test.

import type { ArmPoseName } from "./arms";

interface Stand {
  /** What her hands do; null lets them hang. `right` only: just that hand. */
  arms: ArmPoseName | null;
  only?: "right";
  /** Chest forward, head tilted, shoulders lifted (radians). */
  lean: number;
  tilt: number;
  shrug: number;
}

export const STANDS: readonly Stand[] = [
  { arms: "front", lean: 0.02, tilt: 0.05, shrug: 0.02 },
  { arms: null, lean: 0, tilt: 0, shrug: 0 },
  // Leaning in a little with her hands behind her, as if about to ask something.
  { arms: "back", lean: 0.07, tilt: -0.1, shrug: 0 },
  { arms: null, lean: 0, tilt: 0.03, shrug: 0 },
  { arms: "hips", only: "right", lean: -0.02, tilt: 0.07, shrug: 0 },
];
/** How far her arms swing out to get round her hips (radians). */
const ROUND_HIPS = 0.45;
/** How long she stands one way, and how long changing takes (seconds). */
export const STAND_HOLD_S = 15;
export const STAND_CHANGE_S = 1.5;

export interface Standing {
  hands: { arms: ArmPoseName; left: number; right: number }[];
  /** Elbows out, on the way round to her back or from it (radians). */
  clear: number;
  lean: number;
  tilt: number;
  shrug: number;
}

const smooth = (t: number): number => {
  const c = Math.min(1, Math.max(0, t));
  return c * c * (3 - 2 * c);
};

/** How she stands, `time` seconds into standing around. */
export function standing(time: number): Standing {
  const turn = Math.max(0, Math.floor(time / STAND_HOLD_S));
  const to = STANDS[turn % STANDS.length]!;
  const from = turn === 0 ? to : STANDS[(turn - 1) % STANDS.length]!;
  const t = turn === 0 ? 1 : (time - turn * STAND_HOLD_S) / STAND_CHANGE_S;
  // Her hands let go of one place before they get to the next, so they do not cut through her.
  const parts = [[from, 1 - smooth(t / 0.65)], [to, smooth((t - 0.35) / 0.65)]] as const;
  const over = smooth(t);
  const mix = (key: "lean" | "tilt" | "shrug"): number => from[key] + (to[key] - from[key]) * over;
  return {
    hands: (from === to ? [[to, 1] as const] : parts).flatMap(([stand, weight]) =>
      stand.arms && weight > 0 ? [{ arms: stand.arms, left: stand.only ? 0 : weight, right: weight }] : [],
    ),
    clear: from !== to && (from.arms === "back" || to.arms === "back") ? ROUND_HIPS * Math.sin(Math.PI * over) ** 2 : 0,
    lean: mix("lean"),
    tilt: mix("tilt"),
    shrug: mix("shrug"),
  };
}
