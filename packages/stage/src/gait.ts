// The walk, apart from the arms. Her hips lead: they turn with the leg that goes forward and dip on the side of the leg
// in the air, and her shoulders turn the other way. Her heel comes down first and she leaves the floor from her toes.
// No three.js here, so it is easy to test.

/** How far a leg swings each way (radians). */
export const LEG_SWING = 0.37;
/** The standing knee is never quite straight; it gives as she pushes off, and bends most as the leg comes through. */
const KNEE_SOFT = 0.07;
const KNEE_PUSH = 0.3;
const KNEE_LIFT = 0.65;
/** The foot against the floor (radians): toes up as the heel lands, heel up as the toes leave. */
const TOES_UP = 0.2;
const HEEL_UP = 0.55;
/** Thigh, shin, and the ankle above the sole, in front of the heel and behind the toes, at standard height (m). */
const THIGH_M = 0.351;
const SHIN_M = 0.413;
const ANKLE_M = 0.089;
const HEEL_M = 0.04;
const TOES_M = 0.12;
const HIP_TURN = 0.11;
const HIP_DIP = 0.055;
/** Feet land close to one line. */
const NARROW = 0.06;

const smooth = (t: number): number => {
  const c = Math.min(1, Math.max(0, t));
  return c * c * (3 - 2 * c);
};

export interface Leg {
  /** Forward is negative, as on the bone. */
  thigh: number;
  knee: number;
  foot: number;
  /** Toward the middle. */
  inward: number;
}
export interface Gait {
  left: Leg;
  right: Leg;
  /** Hips turned about the vertical, and tilted (positive: her left hip is up). */
  turn: number;
  tilt: number;
  /** How far her hips sink between steps (m). */
  drop: number;
}

/** One leg. It stands from a quarter turn to three quarters, and is in the air for the rest. */
function leg(angle: number): Leg {
  const turn = angle / (Math.PI * 2) - 0.25;
  const at = (turn - Math.floor(turn)) * 2;
  let swing: number;
  let knee = KNEE_SOFT;
  /** The foot against the floor, toes down positive. */
  let pitch: number;
  if (at < 1) {
    // Standing, the leg goes back at one steady speed, the speed she walks at, so the foot stays where it landed.
    swing = 1 - 2 * at;
    knee += KNEE_PUSH * smooth((at - 0.65) / 0.35);
    pitch = -TOES_UP * (1 - smooth(at / 0.2)) + HEEL_UP * smooth((at - 0.55) / 0.45);
  } else {
    // Through the air: it leaves and lands at the speed it has on the floor.
    const t = at - 1;
    swing = -8 * t ** 3 + 12 * t ** 2 - 2 * t - 1;
    knee += KNEE_PUSH * (1 - smooth(t)) + KNEE_LIFT * Math.sin(Math.PI * t) ** 1.3;
    pitch = HEEL_UP - (HEEL_UP + TOES_UP) * smooth(t / 0.7);
  }
  const thigh = -swing * LEG_SWING - KNEE_SOFT / 2;
  return { thigh, knee, foot: pitch - thigh - knee, inward: NARROW };
}

/** From the hip down to the lowest point of the foot (m). */
function reach({ thigh, knee, foot }: Leg): number {
  const pitch = thigh + knee + foot;
  const sole = ANKLE_M * Math.cos(pitch) + Math.max(TOES_M * Math.sin(pitch), -HEEL_M * Math.sin(pitch));
  return THIGH_M * Math.cos(thigh) + SHIN_M * Math.cos(thigh + knee) + sole;
}

/** `phase` is where in the walk she is: one full turn is a step with each leg. */
export function gait(phase: number): Gait {
  const [left, right] = [leg(phase), leg(phase + Math.PI)];
  return {
    left,
    right,
    turn: -HIP_TURN * Math.sin(phase),
    tilt: -HIP_DIP * Math.cos(phase),
    drop: THIGH_M + SHIN_M + ANKLE_M - Math.max(reach(left), reach(right)),
  };
}
