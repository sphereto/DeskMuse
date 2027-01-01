import { describe, expect, it } from "vitest";
import { closeUp, Loom, STAY_S, vanishScale, type Due, type LoomPhase } from "./loom";

const tea: Due = { kind: "timer", title: "tea", more: 0, times: 1 };

function run(loom: Loom, seconds: number, ready = true): { phases: LoomPhase[]; hits: number } {
  const phases: LoomPhase[] = [];
  let hits = 0;
  for (let t = 0; t < seconds; t += 1 / 60) {
    const frame = loom.update(1 / 60, ready);
    if (phases.at(-1) !== frame.phase) phases.push(frame.phase);
    if (frame.hit) hits++;
  }
  return { phases, hits };
}

describe("Loom", () => {
  it("vanishes, comes up huge, knocks twice and goes back when answered", () => {
    const loom = new Loom();
    loom.call(tea);
    const { phases, hits } = run(loom, 4);
    expect(phases).toEqual(["vanish", "gone", "rise", "here"]);
    expect(hits).toBe(2);
    expect(loom.due).toEqual(tea);
    loom.over();
    expect(loom.due).toBeNull();
    expect(run(loom, 2).phases).toEqual(["sink", "back", "away"]);
  });

  it("goes back by herself after a while, and comes again when called again", () => {
    const loom = new Loom();
    loom.call(tea);
    run(loom, STAY_S + 5);
    expect(loom.active).toBe(false);
    loom.call({ ...tea, times: 2 });
    run(loom, 3);
    expect(loom.due?.times).toBe(2);
  });

  it("stays for as long as an alarm keeps calling, and knocks more each time", () => {
    const loom = new Loom();
    const counts = [1, 2, 3].map((times) => {
      loom.call({ kind: "alarm", title: "", more: 0, times });
      const { phases, hits } = run(loom, 60);
      expect(phases.at(-1)).toBe("here");
      return hits;
    });
    expect(counts[0]).toBeLessThan(counts[1]!);
    expect(counts[1]).toBeLessThan(counts[2]!);
  });

  it("follows her own knocking clip: its length, its hits, and a rest before the next round", () => {
    const loom = new Loom();
    loom.call(tea);
    const clip = { seconds: 20, hits: [1, 1.5, 2] };
    let [hits, last, rounds] = [0, 0, 0];
    for (let t = 0; t < 30; t += 1 / 60) {
      const frame = loom.update(1 / 60, true, clip);
      expect(frame.knock).toBe(0);
      if (frame.hit) hits++;
      if (frame.clip !== null && last === 0) rounds++;
      last = frame.clip ?? 0;
      expect(last).toBeLessThan(clip.seconds);
    }
    // One whole clip, a rest, and the start of the second.
    expect([hits, rounds]).toEqual([6, 2]);
  });

  it("keeps a round's clip to its end when another is up next", () => {
    const loom = new Loom();
    loom.call(tea);
    for (let t = 0; t < 4; t += 1 / 60) loom.update(1 / 60, true, { seconds: 1, hits: [0.5] });
    expect(loom.update(1 / 60, true, { seconds: 30, hits: [] }).clip).toBeNull();
  });

  it("waits until the user lets go of her", () => {
    const loom = new Loom();
    loom.call(tea);
    expect(run(loom, 2, false).phases).toEqual(["away"]);
    expect(run(loom, 0.1).phases).toEqual(["vanish"]);
  });

  it("answered before she is up, does not come up at all", () => {
    const loom = new Loom();
    loom.call(tea);
    run(loom, 0.2);
    loom.over();
    expect(run(loom, 3).phases).toEqual(["vanish", "gone", "back", "away"]);
    // Answered while still waiting to start: nothing happens.
    loom.call(tea);
    loom.over();
    expect(run(loom, 1).phases).toEqual(["away"]);
  });

  it("something new while she is leaving brings her straight back", () => {
    const loom = new Loom();
    loom.call(tea);
    run(loom, 3);
    loom.over();
    run(loom, 0.1);
    loom.call({ ...tea, title: "eggs" });
    run(loom, 4);
    expect(loom.due?.title).toBe("eggs");
  });
});

it("she folds up to nothing", () => {
  expect(vanishScale(0)).toEqual({ x: 1, y: 1 });
  expect(vanishScale(1).x).toBeCloseTo(0);
});

it("the close-up keeps her head on any screen", () => {
  for (const [w, h] of [[1920, 1080], [3440, 1440], [1080, 1920], [1280, 800]] as const) {
    const { pxPerMeter, feetPx } = closeUp(w, h, 1.6);
    expect(feetPx + 1.6 * pxPerMeter).toBeLessThan(h);
    expect(feetPx).toBeLessThan(0);
    expect(0.6 * pxPerMeter).toBeLessThan(w);
  }
});
