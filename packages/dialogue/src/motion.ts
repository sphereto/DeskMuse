// Small pure curves for letters.

/** A seeded generator, so a conversation can be replayed exactly. */
export function makeRandom(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** A letter popping in: 0 to 1 with a jelly overshoot whose size is `strength`. */
export function popScale(t: number, strength: number): number {
  if (t <= 0) return 0;
  const rise = 1 - Math.exp(-t * 22);
  return rise + Math.sin(t * 19) * Math.exp(-t * 9) * 0.45 * strength;
}

/** The exits that do not use physics: offset in em, size and opacity at `t` seconds; `done` when gone. */
export function airExit(style: "float" | "pop" | "fade", t: number, phase: number) {
  if (style === "pop") {
    const p = Math.min(1, t / 0.32);
    // A quick swell, then gone; letters burst a little apart.
    return { x: 0, y: 0, scale: 1 + 0.45 * p * p, burst: 1 + 0.35 * p, alpha: 1 - p * p * p, done: p >= 1 };
  }
  if (style === "float") {
    const p = Math.min(1, t / 2.4);
    return {
      x: Math.sin(t * 2.6 + phase) * 0.3 * p, y: t * t * 0.75 + t * 0.5, scale: 1 - 0.15 * p, burst: 1,
      alpha: 1 - Math.max(0, (p - 0.4) / 0.6), done: p >= 1,
    };
  }
  const p = Math.min(1, t / 1.1);
  return { x: 0, y: -0.8 * p * p, scale: 1 - 0.06 * p, burst: 1, alpha: 1 - p * p * (3 - 2 * p), done: p >= 1 };
}

/** Comfortable reading time for a finished line. */
export function readingSeconds(words: number, base: number, perWord: number, max: number): number {
  return Math.min(max, base + words * perWord);
}

/**
 * Where a line sits on the gentle arc around her. `row` of `rows` picks the line; lines level with the middle are
 * pushed out furthest, the first and last curl back in. Returns em, positive away from her.
 */
export function arcOut(row: number, rows: number, curve: number): number {
  if (rows < 2) return 0;
  const u = (row / (rows - 1)) * 2 - 1;
  return (1 - u * u) * curve;
}
