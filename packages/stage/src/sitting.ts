// How she sits on an edge. Nobody sits dead straight with both feet hanging side by side for long, so she has a few ways
// of sitting, none of them quite symmetrical, and changes from one to the next every now and then.
// No three.js here, so it is easy to test.

type Turn = readonly [number, number, number];

interface Leg {
  thigh: Turn;
  knee: number;
  foot: Turn;
  /** How much of the slow swing this leg takes part in. */
  swing: number;
}
interface Arm {
  upper: Turn;
  lower: Turn;
  hand: Turn;
}
/** Angles in radians on the model's normalized bones, as worked out on Koharu. */
export interface Seat {
  legs: { left: Leg; right: Leg };
  arms: { left: Arm; right: Arm };
  /** Her upper body: leaning forward, leaning to a side, turning, tilting her head, and lifting her shoulders. */
  body: { lean: number; roll: number; turn: number; tilt: number; shrug: number };
  /** How far the right leg's swing is behind the left's. */
  lag: number;
  /** How far her right foot goes up and over on the way in and out, so her legs do not pass through each other. */
  lift: number;
}

export const SEATS = {
  /** Knees together, feet a little apart with the toes turned in, hands in her lap. */
  knees: {
    legs: {
      left: { thigh: [-1.455, -0.11, -0.06], knee: 1.427, foot: [0.28, -0.4, -0.06], swing: 1 },
      right: { thigh: [-1.454, 0.111, 0.062], knee: 1.426, foot: [0.28, 0.4, 0.06], swing: 1 },
    },
    arms: {
      left: { upper: [0.131, -0.764, -1.028], lower: [0.237, -1.162, 0], hand: [0, 0.4, 0.5] },
      right: { upper: [0.16, -0.625, -1.012], lower: [0.377, -1.283, 0], hand: [0, 0.398, 0.5] },
    },
    body: { lean: 0.03, roll: 0.02, turn: 0, tilt: -0.05, shrug: 0 },
    lag: Math.PI,
    lift: 0,
  },
  /** One foot over the other and her hands on the edge beside her, shoulders up. */
  ankles: {
    legs: {
      left: { thigh: [-1.434, 0.174, -0.021], knee: 1.502, foot: [0.3, -0.12, 0], swing: 0.8 },
      right: { thigh: [-1.437, -0.18, 0.028], knee: 1.241, foot: [0.5, 0.12, 0], swing: 0.8 },
    },
    arms: {
      left: { upper: [0.127, -0.551, -1.292], lower: [0.366, -0.173, 0], hand: [0, 0.002, 1.104] },
      right: { upper: [0.151, -0.65, -1.331], lower: [0.176, -0.114, 0], hand: [0, -0.054, 1.023] },
    },
    body: { lean: -0.05, roll: -0.03, turn: 0.05, tilt: 0.1, shrug: 0.16 },
    lag: 0.35,
    lift: 0.25,
  },
  /** One leg over the other, hands on her knee. Only the upper foot bobs. */
  crossed: {
    legs: {
      left: { thigh: [-1.336, -0.235, -0.21], knee: 1.287, foot: [0.2, 0, 0], swing: 0 },
      right: { thigh: [-1.76, -0.343, 0.283], knee: 1.433, foot: [0.5, 0, 0], swing: 0.5 },
    },
    arms: {
      left: { upper: [0.15, -1.235, -0.809], lower: [-0.094, -1.094, 0], hand: [0, 0.319, 0.5] },
      right: { upper: [0.287, -0.666, -0.859], lower: [0.269, -1.567, 0], hand: [0, 0.4, 0.498] },
    },
    body: { lean: 0.05, roll: 0.04, turn: -0.07, tilt: -0.07, shrug: 0.03 },
    lag: 0,
    lift: 0.5,
  },
  /** Both legs to one side, feet together, leaning on one hand. */
  slant: {
    legs: {
      left: { thigh: [-1.432, -0.186, 0.15], knee: 1.423, foot: [0.45, 0, 0], swing: 0.35 },
      right: { thigh: [-1.401, -0.191, 0.27], knee: 1.242, foot: [0.5, 0, 0], swing: 0.35 },
    },
    arms: {
      left: { upper: [0.318, -0.534, -0.901], lower: [0.179, -1.36, 0], hand: [0, 0.397, 0.499] },
      right: { upper: [0.102, -0.677, -1.347], lower: [0.182, -0.069, 0], hand: [0, -0.091, 0.93] },
    },
    body: { lean: 0, roll: -0.06, turn: -0.1, tilt: 0.09, shrug: 0.05 },
    lag: 0,
    lift: 0,
  },
} satisfies Record<string, Seat>;
export type SeatName = keyof typeof SEATS;

/** Where she starts, and what comes after that. */
const ORDER: readonly SeatName[] = ["knees", "ankles", "slant", "crossed"];
/** How long she sits one way, and how long changing takes (seconds). */
export const SEAT_HOLD_S = 16;
export const SEAT_CHANGE_S = 1.7;
/** Changing, she leans forward a little and looks down at her legs. */
const CHANGE_LEAN = 0.07;
const CHANGE_LOOK = 0.16;

const lerp = (a: number, b: number, t: number): number => a + (b - a) * t;
const turn = (a: Turn, b: Turn, t: number): Turn => [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)];
const smooth = (t: number): number => t * t * t * (t * (6 * t - 15) + 10);

/** Everything about how she sits at one moment, ready to be put on her bones. */
export interface Sitting extends Seat {
  /** Looking down at her legs while she changes them over (radians). */
  look: number;
}

function between(a: Seat, b: Seat, t: number): Sitting {
  // Her legs go first and her hands come after them, or they would hang in the air with nothing under them.
  const legs = smooth(Math.min(1, t / 0.85));
  const arms = smooth(Math.min(1, Math.max(0, (t - 0.12) / 0.88)));
  const over = 4 * legs * (1 - legs);
  const busy = Math.sin(Math.PI * t) ** 2;
  const leg = (side: "left" | "right"): Leg => {
    const [from, to] = [a.legs[side], b.legs[side]];
    return { thigh: turn(from.thigh, to.thigh, legs), knee: lerp(from.knee, to.knee, legs), foot: turn(from.foot, to.foot, legs), swing: lerp(from.swing, to.swing, legs) * (1 - busy) };
  };
  const arm = (side: "left" | "right"): Arm => {
    const [from, to] = [a.arms[side], b.arms[side]];
    return { upper: turn(from.upper, to.upper, arms), lower: turn(from.lower, to.lower, arms), hand: turn(from.hand, to.hand, arms) };
  };
  const right = leg("right");
  const lift = Math.max(a.lift, b.lift) * over;
  const mix = (key: keyof Seat["body"]): number => lerp(a.body[key], b.body[key], smooth(t));
  return {
    legs: { left: leg("left"), right: { ...right, thigh: [right.thigh[0] - lift * 0.9, right.thigh[1], right.thigh[2]], knee: right.knee - lift } },
    arms: { left: arm("left"), right: arm("right") },
    body: { lean: mix("lean") + CHANGE_LEAN * busy, roll: mix("roll"), turn: mix("turn"), tilt: mix("tilt"), shrug: mix("shrug") },
    lag: lerp(a.lag, b.lag, legs),
    lift,
    look: CHANGE_LOOK * busy,
  };
}

/** How she sits, `time` seconds after sitting down. */
export function sitting(time: number): Sitting {
  const turnNo = Math.floor(time / SEAT_HOLD_S);
  const at = (n: number): Seat => SEATS[ORDER[((n % ORDER.length) + ORDER.length) % ORDER.length]!];
  // The first way is simply there; every later one begins with a change.
  if (turnNo <= 0) return between(at(0), at(0), 0);
  return between(at(turnNo - 1), at(turnNo), Math.min(1, (time - turnNo * SEAT_HOLD_S) / SEAT_CHANGE_S));
}
