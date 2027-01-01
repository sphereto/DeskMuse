import { describe, expect, it } from "vitest";
import { FOLD_S, hideoutAt, Hop, Peeker, Snap, type Hideout } from "./peek";

const side = (id: number, x: number, open: [number, number][] = [[50, 650]]): Hideout => ({ id, side: "left", x, top: 650, open, covers: [] });

describe("where she can be let go", () => {
  const all = [side(1, 500), side(2, 530)];
  it("takes the nearest side with room for her head", () => {
    expect(hideoutAt(all, 520, 300, 1)?.id).toBe(2);
    expect(hideoutAt(all, 490, 300, 1)?.id).toBe(1);
    expect(hideoutAt(all, 400, 300, 1)).toBeNull();
    expect(hideoutAt(all, 500, 640, 1)).toBeNull();
    expect(hideoutAt([side(1, 500, [[50, 200], [400, 650]])], 500, 300, 1)).toBeNull();
  });

  it("does not catch her in passing", () => {
    const snap = new Snap<Hideout>((at) => `${at.id}`);
    expect(snap.update(0.1, all[0]!)).toBeNull();
    expect(snap.update(0.15, all[1]!)).toBeNull();
    expect(snap.update(0.15, all[1]!)).toBeNull();
    expect(snap.update(0.1, all[1]!)?.id).toBe(2);
    expect(snap.update(0.1, null)).toBeNull();
  });
});

describe("Peeker", () => {
  const run = (peeker: Peeker, seconds: number, attentive = false, seek = false) => {
    const outs: number[] = [];
    for (let t = 0; t < seconds; t += 1 / 30) outs.push(peeker.update(1 / 30, { attentive, seek }).out);
    return outs;
  };

  it("comes up from behind the window, and leans out further for the pointer", () => {
    const peeker = new Peeker(() => 0);
    peeker.start(null);
    const outs = run(peeker, 2);
    expect(outs[0]).toBeLessThan(-140);
    const looking = outs.at(-1)!;
    expect(run(peeker, 2, true).at(-1)).toBeGreaterThan(looking + 10);
    expect(run(peeker, 2, false, true).at(-1)).toBeLessThan(looking - 10);
  });

  it("ducks now and then, but not while the pointer is near or while being looked for", () => {
    const lowest = (attentive: boolean, seek: boolean) => {
      const peeker = new Peeker(() => 0);
      peeker.start(0);
      run(peeker, 2, attentive, seek);
      return Math.min(...run(peeker, 30, attentive, seek));
    };
    expect(lowest(false, false)).toBeLessThan(-130);
    expect(lowest(true, false)).toBeGreaterThan(-60);
    expect(lowest(false, true)).toBeGreaterThan(-60);
  });
});

it("Hop folds her up where she was and unfolds her where she is", () => {
  const hop = new Hop<string>();
  expect(hop.update(0.1)).toEqual({ place: null, folded: 0, active: false });
  hop.start("here", true);
  expect(hop.update(FOLD_S / 2)).toEqual({ place: "here", folded: 0.5, active: true });
  const there = hop.update(FOLD_S);
  expect(there.place).toBeNull();
  expect(there.folded).toBeCloseTo(0.5);
  expect(hop.update(FOLD_S).active).toBe(false);
  hop.start("here", false);
  hop.update(FOLD_S / 2);
  expect(hop.update(FOLD_S).folded).toBe(0);
});
