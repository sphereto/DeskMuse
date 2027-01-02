import { describe, expect, it } from "vitest";
import { Flow, Follow } from "./flow";

const FRAME = 1 / 60;
/** When a value that was asked to go from 0 to 1 at once is half way, and the furthest it gets. */
function arrival(step: (target: number) => number): { half: number; most: number; end: number } {
  step(0);
  let [half, most, end] = [Infinity, 0, 0];
  for (let t = FRAME; t < 2; t += FRAME) {
    end = step(1);
    if (end >= 0.5) half = Math.min(half, t);
    most = Math.max(most, end);
  }
  return { half, most, end };
}

describe("Follow", () => {
  it("starts where it is asked to be, comes late, and ends up there", () => {
    const f = new Follow(18, 0.6);
    expect(f.step(0.7, FRAME)).toBe(0.7);
    const g = new Follow(18, 0.6);
    const { half, most, end } = arrival((to) => g.step(to, FRAME));
    expect(half).toBeGreaterThan(0.04);
    expect(half).toBeLessThan(0.2);
    expect(most).toBeGreaterThan(1.03); // swings a little past
    expect(most).toBeLessThan(1.12);
    expect(end).toBeCloseTo(1, 3);
  });

  it("gets to the same place whatever the frame rate, and never runs away on a long frame", () => {
    const at = (dt: number): number => {
      const f = new Follow(18, 0.6);
      f.step(0, dt);
      for (let t = 0; t < 0.2 - 1e-9; t += dt) f.step(1, dt);
      return f.value!;
    };
    expect(at(0.1)).toBeCloseTo(at(0.01), 6);
    const slow = new Follow(18, 0.6);
    slow.step(0, 1);
    for (let i = 0; i < 20; i++) expect(Math.abs(slow.step(i % 2, 1))).toBeLessThan(1.2);
  });
});

describe("Flow", () => {
  it("lets her chest arrive before her upper arms, and those before her forearms", () => {
    const flow = new Flow();
    const half = (part: "chest" | "leftUpperArm" | "leftLowerArm") =>
      arrival((to) => {
        const turn = { x: 0, y: 0, z: to };
        flow.follow(part, turn, FRAME / 4);
        return turn.z;
      }).half;
    expect(half("chest")).toBeLessThanOrEqual(half("leftUpperArm"));
    expect(half("leftUpperArm")).toBeLessThan(half("leftLowerArm"));
  });

  it("trails a hand behind its arm, within limits, and lets it settle", () => {
    const flow = new Flow();
    const swing = (z: number) => {
      flow.follow("rightUpperArm", { x: 0, y: 0, z }, FRAME);
      return flow.trail("right").z;
    };
    swing(0);
    let furthest = 0;
    for (let i = 0; i < 12; i++) furthest = Math.min(furthest, swing(2.5));
    expect(furthest).toBeLessThan(-0.1);
    expect(furthest).toBeGreaterThanOrEqual(-0.3);
    for (let i = 0; i < 120; i++) swing(2.5);
    expect(Math.abs(swing(2.5))).toBeLessThan(0.01);
    expect(Math.hypot(flow.trail("left").y, flow.trail("left").z)).toBe(0);
  });

  it("turns her body a little after her head", () => {
    const flow = new Flow();
    flow.body(0, FRAME);
    expect(flow.body(0.6, FRAME)).toBeLessThan(0.005);
    for (let i = 0; i < 180; i++) flow.body(0.6, FRAME);
    expect(flow.body(0.6, FRAME)).toBeCloseTo(0.096, 2);
  });
});
