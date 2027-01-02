import { describe, expect, it } from "vitest";
import { STANDS, STAND_CHANGE_S, STAND_HOLD_S, standing } from "./standing";

describe("standing", () => {
  it("goes through every way of standing and comes round again", () => {
    for (const [i, stand] of STANDS.entries()) {
      for (const round of [0, STANDS.length]) {
        const now = standing((i + round) * STAND_HOLD_S + STAND_CHANGE_S + 1);
        expect(now.hands.map((h) => h.arms)).toEqual(stand.arms ? [stand.arms] : []);
        expect(now.tilt).toBeCloseTo(stand.tilt, 9);
      }
    }
  });

  it("changes without a jump", () => {
    const flat = (t: number): Record<string, number> => {
      const { hands, lean, tilt, shrug } = standing(t);
      return Object.assign({ lean, tilt, shrug }, ...hands.map((h) => ({ [`${h.arms}L`]: h.left, [`${h.arms}R`]: h.right })));
    };
    let before = flat(0);
    for (let t = 0; t < (STANDS.length + 1) * STAND_HOLD_S; t += 1 / 60) {
      const now = flat(t);
      for (const key of new Set([...Object.keys(before), ...Object.keys(now)])) expect(Math.abs((now[key] ?? 0) - (before[key] ?? 0))).toBeLessThan(0.05);
      before = now;
    }
  });
});
