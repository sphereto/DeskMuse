import { describe, expect, it } from "vitest";
import { gait, LEG_SWING } from "./gait";
import { walkPhase } from "./locomotion";

const TAU = Math.PI * 2;

describe("gait", () => {
  it("moves the standing leg back as fast as she walks, so her foot does not slide", () => {
    const metersPerTurn = TAU / walkPhase(1);
    const reach = (phase: number): number => 0.764 * Math.sin(-gait(phase).left.thigh);
    // Left stands from a quarter turn to three quarters: half a turn, in which she covers half the distance.
    expect(reach(TAU * 0.25) - reach(TAU * 0.75)).toBeCloseTo(metersPerTurn / 2, 1);
    const steps = [0.3, 0.4, 0.5, 0.6, 0.7].map((t) => gait(TAU * t).left.thigh);
    for (let i = 1; i < steps.length; i++) expect(steps[i]! - steps[i - 1]!).toBeCloseTo((LEG_SWING * 2) / 5, 9);
  });

  it("has both legs do the same, half a turn apart, without a jump", () => {
    let before = gait(0);
    for (let phase = 0; phase < 3 * TAU; phase += TAU / 72) {
      const now = gait(phase);
      expect(now.right.knee).toBeCloseTo(gait(phase + Math.PI).left.knee, 9);
      for (const key of ["thigh", "knee", "foot"] as const) expect(Math.abs(now.left[key] - before.left[key])).toBeLessThan(0.17);
      expect(Math.abs(now.drop - before.drop)).toBeLessThan(0.02);
      before = now;
    }
  });

  it("lands on the heel and leaves from the toes", () => {
    const sole = (turn: number): number => { const { thigh, knee, foot } = gait(TAU * turn).left; return thigh + knee + foot; };
    expect(sole(0.25)).toBeLessThan(-0.1);
    expect(sole(0.45)).toBeCloseTo(0, 2);
    expect(sole(0.74)).toBeGreaterThan(0.4);
  });
});
