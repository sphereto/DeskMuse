import { describe, expect, it } from "vitest";
import { flicked, items, offset, place, wedge, type Style } from "./wheel";

const state = { listening: false, muted: false, quitArmed: false };
const ids = (style: Style, ring: "first" | "more") => items(style, ring, state).map((i) => i.id);

describe("wheel", () => {
  it("has six on the first ring and three on the More ring", () => {
    expect(ids("ring", "first")).toEqual(["chat", "mic", "history", "plans", "mute", "more"]);
    expect(ids("ring", "more")).toEqual(["settings", "toggle", "quit"]);
  });

  it("shows everything at once on the card", () => {
    expect(ids("card", "first")).toEqual(["chat", "mic", "history", "plans", "mute", "settings", "toggle", "quit"]);
  });

  it("names Quit again before it quits", () => {
    expect(items("ring", "more", { ...state, quitArmed: true })[2]?.name).toBe("Confirm quit");
  });

  it("points a flick at the button in that direction", () => {
    for (const style of ["ring", "halo"] as const) {
      for (let i = 0; i < 6; i++) {
        const at = offset(style, i, 6, 1);
        expect(flicked(style, at.x, at.y, 6)).toBe(i);
      }
      expect(flicked(style, 5, 5, 6)).toBe(-1);
    }
    expect(flicked("halo", 0, 60, 6)).toBe(-1);
    expect(flicked("arc", 80, 0, 6)).toBe(-1);
  });

  it("stays inside the screen, and lists turn around at the right edge", () => {
    expect(place("ring", 0, 0, 1000, 800)).toEqual({ x: 134, y: 134, side: 1 });
    expect(place("ring", 500, 400, 1000, 800)).toEqual({ x: 500, y: 400, side: 1 });
    expect(place("arc", 990, 400, 1000, 800)).toMatchObject({ x: 976, side: -1 });
    expect(offset("arc", 0, 6, -1).x).toBeLessThan(0);
  });

  it("draws a closed slice", () => {
    expect(wedge(0, 6)).toMatch(/^M.+A128.+A62.+Z$/);
  });
});
