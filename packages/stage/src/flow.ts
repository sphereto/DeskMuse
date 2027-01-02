// What makes her move like a body and not like a puppet. The poses say where every part should be right now, and left
// alone all parts start and stop together. Here the head leads, the chest comes after it, then the arms, and the hands
// trail and settle last. Hips, legs and feet are left out: late there, her feet would slide.
//
// Only for poses made in code; an animator has already done this in a clip. No three.js here, so it is easy to test.

/** One value on a spring: it comes a little late and, when `damping` is below 1, swings a little past. */
export class Follow {
  value: number | null = null;
  velocity = 0;

  /** `omega` is the stiffness. The delay behind a steady movement is 2 * damping / omega seconds. */
  constructor(
    private readonly omega: number,
    private readonly damping: number,
  ) {}

  /** Uses the exact solution, so it is stable for any `dt`, like the long frames of a low-power tier. */
  step(target: number, dt: number): number {
    if (this.value === null) return (this.value = target);
    const { omega, damping } = this;
    const x = this.value - target;
    const ring = omega * Math.sqrt(1 - damping * damping);
    const fade = Math.exp(-damping * omega * dt);
    const b = (this.velocity + damping * omega * x) / ring;
    const [c, s] = [Math.cos(ring * dt), Math.sin(ring * dt)];
    this.value = target + fade * (x * c + b * s);
    this.velocity = fade * (this.velocity * c - ((omega * omega * x + damping * omega * this.velocity) / ring) * s);
    return this.value;
  }
}

/** Turns about x, y and z, as in a three.js Euler. */
export interface Turn {
  x: number;
  y: number;
  z: number;
}

/** Stiffness and damping of each part, from the middle of her body outward. */
const PARTS = {
  spine: [26, 0.85],
  chest: [22, 0.8],
  leftUpperArm: [20, 0.72],
  rightUpperArm: [20, 0.72],
  leftLowerArm: [17, 0.62],
  rightLowerArm: [17, 0.62],
} as const;
type Part = keyof typeof PARTS;

/** A hand hangs back from where its arm is going: by this many seconds of the arm's turning, and never further than this. */
const TRAIL_S = 0.05;
const TRAIL_MAX = 0.3;
/** How much of a look to the side her body joins in with, and how slowly it does (stiffness). */
const JOIN = 0.16;
const JOIN_OMEGA = 5;

const soft = (value: number, most: number): number => most * Math.tanh(value / most);

export class Flow {
  private readonly parts = new Map<Part, [Follow, Follow, Follow]>();
  private readonly join = new Follow(JOIN_OMEGA, 0.95);

  /** Changes the turn of one part from what the pose asks for to where that part has got to. */
  follow(part: Part, turn: Turn, dt: number): void {
    let springs = this.parts.get(part);
    if (!springs) {
      const [omega, damping] = PARTS[part];
      const make = (): Follow => new Follow(omega, damping);
      this.parts.set(part, (springs = [make(), make(), make()]));
    }
    turn.x = springs[0].step(turn.x, dt);
    turn.y = springs[1].step(turn.y, dt);
    turn.z = springs[2].step(turn.z, dt);
  }

  /** What to add to a hand, after its arm has been through `follow`. */
  trail(side: "left" | "right"): { y: number; z: number } {
    const speed = (axis: 1 | 2): number =>
      (this.parts.get(`${side}UpperArm`)?.[axis].velocity ?? 0) + (this.parts.get(`${side}LowerArm`)?.[axis].velocity ?? 0);
    return { y: soft(-speed(1) * TRAIL_S, TRAIL_MAX), z: soft(-speed(2) * TRAIL_S, TRAIL_MAX) };
  }

  /** How far her body has turned after a head that is turned by `yaw`. The head needs that much less of a turn. */
  body(yaw: number, dt: number): number {
    return this.join.step(yaw * JOIN, dt);
  }
}
