import { describe, expect, it } from "vitest";
import type { Perch } from "./locomotion";
import { seatAt } from "./seat";

const edge = (id: number, y: number, visible: [number, number][] = [[300, 900]]): Perch => ({ id, left: 300, right: 900, y, visible });

describe("seatAt", () => {
  it("takes an edge anywhere across her legs", () => {
    for (const feet of [265, 340, 430]) expect(seatAt([edge(1, 400)], 600, feet, 160, 1)?.id).toBe(1);
    expect(seatAt([edge(1, 400)], 600, 190, 160, 1)).toBeNull();
    expect(seatAt([edge(1, 400)], 600, 450, 160, 1)).toBeNull();
  });

  it("needs room either side of her, where nothing covers the edge", () => {
    expect(seatAt([edge(1, 400)], 320, 300, 160, 1)).toBeNull();
    expect(seatAt([edge(1, 400, [[300, 500], [700, 900]])], 600, 300, 160, 1)).toBeNull();
    expect(seatAt([edge(1, 400, [[300, 500], [700, 900]])], 750, 300, 160, 1)?.id).toBe(1);
  });

  it("prefers the edge nearest to her hips", () => {
    expect(seatAt([edge(1, 310), edge(2, 450)], 600, 300, 160, 1)?.id).toBe(2);
  });
});
