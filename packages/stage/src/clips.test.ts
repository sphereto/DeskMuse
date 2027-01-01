import { describe, expect, it } from "vitest";
import { ClipBlender, FADE_S, knocksIn, ReactionTail, wantedClip, type ClipShelf, type Doing } from "./clips";

const shelf = (count: number, seconds = 2): ClipShelf => ({ count: () => count, seconds: () => seconds });

const standing: Doing = { held: false, perched: false, otherPose: false, dancing: false, react: null, gesture: null };
const all = () => true;

describe("wantedClip", () => {
  it("picks by what she is doing, the most pressing first", () => {
    expect(wantedClip(standing, all)?.slot).toBe("idle.stand");
    expect(wantedClip({ ...standing, gesture: { slot: "idle.stretch", time: 1 } }, all)).toEqual({ slot: "idle.stretch", time: 1 });
    expect(wantedClip({ ...standing, react: { kind: "huff", elapsedMs: 500 } }, all)).toEqual({ slot: "reaction.poke", time: 0.5 });
    expect(wantedClip({ ...standing, react: { kind: "happy", elapsedMs: 0 } }, all)?.slot).toBe("reaction.pat");
    expect(wantedClip({ ...standing, perched: true }, all)?.slot).toBe("sit.edge");
    expect(wantedClip({ ...standing, perched: true, held: true }, all)?.slot).toBe("held.dangle");
  });

  it("leaves the code movement showing when there is no clip for what she is doing", () => {
    const onlyStand = (slot: string) => slot === "idle.stand";
    expect(wantedClip({ ...standing, gesture: { slot: "idle.stretch", time: 1 } }, onlyStand)).toBeNull();
    expect(wantedClip({ ...standing, react: { kind: "groggy", elapsedMs: 0 } }, all)).toBeNull();
    expect(wantedClip({ ...standing, otherPose: true }, all)).toBeNull();
  });
});

describe("on the floor and filling the screen", () => {
  it("has clips of its own, which nothing but being held interrupts", () => {
    expect(wantedClip({ ...standing, settled: "sleep" }, all)?.slot).toBe("sleep.floor");
    expect(wantedClip({ ...standing, settled: "sit" }, all)?.slot).toBe("sit.floor");
    expect(wantedClip({ ...standing, settled: "sleep" }, (slot) => slot === "idle.stand")).toBeNull();
    expect(wantedClip({ ...standing, knocking: 0.4, otherPose: true }, all)).toEqual({ slot: "due.knock", time: 0.4 });
    expect(wantedClip({ ...standing, knocking: null, otherPose: true }, all)).toBeNull();
  });
});

describe("knocksIn", () => {
  const step = 1 / 60;
  const sample = (z: (t: number) => number, seconds: number) => Array.from({ length: seconds * 60 }, (_, i) => z(i * step));
  /** The fist comes up to 0.3 m, draws back, and hits at 0.35 m on every beat. */
  const knocking = (t: number) => (t < 0.5 ? 0.6 * t : 0.3 + 0.05 * Math.abs(Math.sin((t - 0.5) * Math.PI * 4)));

  it("finds each hit, and not the raising of the fist", () => {
    const times = knocksIn(sample((t) => (t < 1 ? knocking(t) : 0.3 - 0.3 * (t - 1)), 2), step);
    expect(times).toHaveLength(2);
    expect(times[0]).toBeCloseTo(0.625, 1);
    expect(times[1]).toBeCloseTo(0.875, 1);
  });

  it("finds nothing in a hand that only trembles or rests", () => {
    expect(knocksIn(sample((t) => 0.3 + 0.004 * Math.sin(t * 40), 2), step)).toEqual([]);
    expect(knocksIn(sample(() => 0.1, 1), step)).toEqual([]);
    expect(knocksIn([], step)).toEqual([]);
  });
});

describe("ClipBlender", () => {
  it("fades a clip in, and crosses over to the next", () => {
    const blender = new ClipBlender(shelf(1));
    const half = blender.update(FADE_S / 2, { slot: "idle.stand", time: 0 });
    expect(half).toEqual([{ slot: "idle.stand", variant: 0, time: FADE_S / 2, weight: 0.5 }]);
    blender.update(1, { slot: "idle.stand", time: 0 });
    const crossing = blender.update(FADE_S / 2, { slot: "reaction.poke", time: 0.1 });
    expect(crossing.map((l) => [l.slot, l.weight])).toEqual([
      ["idle.stand", 0.5],
      ["reaction.poke", 0.5],
    ]);
    expect(crossing[1]!.time).toBe(0.1); // a play-once clip follows the given time
    expect(blender.update(1, { slot: "reaction.poke", time: 2 })).toEqual([{ slot: "reaction.poke", variant: 0, time: 2, weight: 1 }]);
    expect(blender.update(1, null)).toEqual([]);
  });
});

describe("dancing", () => {
  const doing = { held: false, perched: false, otherPose: false, dancing: true, react: null, gesture: null };
  it("uses the dance clip, and never lets the standing loop cover the dance made in code", () => {
    expect(wantedClip(doing, () => true)?.slot).toBe("dance");
    expect(wantedClip(doing, (slot) => slot === "idle.stand")).toBeNull();
    expect(wantedClip({ ...doing, held: true }, () => true)?.slot).toBe("held.dangle");
  });
});

describe("several clips for one slot", () => {
  it("moves a loop on to a different one after each full pass", () => {
    const blender = new ClipBlender(shelf(3), () => 0);
    const order: number[] = [];
    for (let t = 0; t < 7; t += 0.05) {
      const layers = blender.update(0.05, { slot: "dance", time: 0 });
      expect(layers.length).toBeLessThanOrEqual(2);
      const top = layers.at(-1)!.variant;
      if (order.at(-1) !== top) order.push(top);
    }
    expect(order.slice(0, 3)).toEqual([0, 1, 2]);
  });

  it("keeps one clip through a gesture and takes another the next time", () => {
    const blender = new ClipBlender(shelf(2), () => 0);
    const first = blender.variant("idle.stretch");
    for (let t = 0; t < 1; t += 0.1) expect(blender.update(0.1, { slot: "idle.stretch", time: t })[0]!.variant).toBe(first);
    for (let i = 0; i < 5; i++) blender.update(0.1, null);
    expect(blender.variant("idle.stretch")).not.toBe(first);
  });

  it("shows the one asked for, and copes with clips disappearing", () => {
    let count = 3;
    const blender = new ClipBlender({ count: () => count, seconds: () => 2 }, () => 0);
    blender.choose("dance", 2);
    expect(blender.update(0.1, { slot: "dance", time: 0 }).at(-1)!.variant).toBe(2);
    count = 1;
    blender.forget();
    expect(blender.update(0.1, { slot: "dance", time: 0 })).toEqual([expect.objectContaining({ variant: 0 })]);
  });
});

describe("ReactionTail", () => {
  const pat = (elapsedMs: number) => ({ kind: "happy", elapsedMs });
  it("lets a long clip finish after a short reaction", () => {
    const tail = new ReactionTail();
    expect(tail.update(0.1, pat(1500), true, () => 3)).toBeNull();
    expect(tail.update(0.1, null, true, () => 3)).toEqual({ slot: "reaction.pat", time: 1.6 });
    let last = null;
    for (let i = 0; i < 20; i++) last = tail.update(0.1, null, true, () => 3);
    expect(last).toBeNull();
  });
  it("gives way at once to anything else, and does nothing without a clip", () => {
    const tail = new ReactionTail();
    tail.update(0.1, pat(1500), true, () => 3);
    expect(tail.update(0.1, null, false, () => 3)).toBeNull();
    tail.update(0.1, pat(1500), true, () => null);
    expect(tail.update(0.1, null, true, () => null)).toBeNull();
  });
});
