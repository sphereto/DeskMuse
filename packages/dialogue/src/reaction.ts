// What the character herself might do about her words: glance at them as they drop, and jolt at a sharp line.
// The host decides how to show it.

export interface Reaction {
  /** A world point to look toward and how strongly (0 to 1), or null. */
  glance: { x: number; y: number; z: number; weight: number } | null;
  /** 0 to 1: a sudden start, for angry and surprised lines. */
  jolt: number;
}

const GLANCE_SECONDS = 1.7;
/** She does not keep staring: at most one glance in this long. */
const GLANCE_EVERY = 6;
const JOLT_SECONDS = 0.55;

const ease = (x: number) => {
  const c = Math.max(0, Math.min(1, x));
  return c * c * (3 - 2 * c);
};

export class Reactor {
  private clock = 0;
  private glanceAt = -Infinity;
  private joltAt = -Infinity;
  private target = { x: 0, y: 0, z: 0 };

  tick(dt: number): void {
    this.clock += dt;
  }

  /** A word dropped, landing around `target`. */
  dropped(target: { x: number; y: number; z: number }): void {
    if (this.clock - this.glanceAt < GLANCE_EVERY) return;
    this.glanceAt = this.clock;
    this.target = { ...target };
  }

  startled(): void {
    this.joltAt = this.clock;
  }

  get state(): Reaction {
    const g = this.clock - this.glanceAt;
    const weight = ease(g / 0.35) * ease((GLANCE_SECONDS - g) / 0.6);
    const j = (this.clock - this.joltAt) / JOLT_SECONDS;
    return {
      glance: weight > 0 ? { ...this.target, weight } : null,
      jolt: j >= 0 && j < 1 ? Math.sin(Math.PI * Math.sqrt(j)) : 0,
    };
  }
}
