import { describe, expect, it } from "vitest";
import { SEATS, SEAT_CHANGE_S, SEAT_HOLD_S, sitting, type Seat } from "./sitting";

const angles = ({ legs, arms }: Seat): number[] =>
  [legs.left, legs.right].flatMap((l) => [...l.thigh, l.knee, ...l.foot]).concat([arms.left, arms.right].flatMap((a) => [...a.upper, ...a.lower, ...a.hand]));
const settled = (turn: number): Seat => sitting(turn * SEAT_HOLD_S + SEAT_CHANGE_S + 1);
const close = (a: Seat, b: Seat): boolean => angles(a).every((x, i) => Math.abs(x - angles(b)[i]!) < 1e-9);

describe("sitting", () => {
  it("starts knees together, goes through every way of sitting, and comes round again", () => {
    expect(close(sitting(0), SEATS.knees)).toBe(true);
    expect(close(sitting(SEAT_HOLD_S - 0.01), SEATS.knees)).toBe(true);
    for (const seat of Object.values(SEATS)) expect([0, 1, 2, 3].filter((n) => close(settled(n), seat))).toHaveLength(1);
    expect(close(settled(4), settled(0))).toBe(true);
  });

  it("changes without a jump", () => {
    let before = angles(sitting(0));
    for (let t = 0; t < 5 * SEAT_HOLD_S; t += 1 / 60) {
      const now = angles(sitting(t));
      now.forEach((x, i) => expect(Math.abs(x - before[i]!)).toBeLessThan(0.06));
      before = now;
    }
  });

  it("lifts a foot over when it crosses or uncrosses, and looks down at it", () => {
    for (const turn of [1, 2, 3, 4]) {
      const half = sitting(turn * SEAT_HOLD_S + SEAT_CHANGE_S * 0.45);
      const flat = (settled(turn - 1).legs.right.knee + settled(turn).legs.right.knee) / 2;
      expect(half.legs.right.knee).toBeLessThan(flat - 0.15);
      expect(half.look).toBeGreaterThan(0.1);
    }
    expect(sitting(SEAT_HOLD_S / 2).look).toBe(0);
  });
});
