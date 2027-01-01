import { describe, expect, it } from "vitest";
import { IDLE_SECONDS, IdleDirector, STILL, gesturePose, type IdlePose, type IdleSlot } from "./idle";

const slots = Object.keys(IDLE_SECONDS) as IdleSlot[];
const size = (p: IdlePose) => Math.max(...Object.values(p).map(Math.abs));

/** Runs the director for `seconds`, returning the last pose. */
const run = (d: IdleDirector, seconds: number, free = true, engaged = false, sleepy = false) => {
  let pose = STILL;
  for (let t = 0; t < seconds; t += 0.05) pose = d.update(0.05, { free, engaged, sleepy });
  return pose;
};

describe("gestures", () => {
  it("start and end at rest and never jump", () => {
    for (const slot of slots) {
      const total = IDLE_SECONDS[slot];
      expect(gesturePose(slot, 0, 1)).toEqual(STILL);
      expect(gesturePose(slot, total, 1)).toEqual(STILL);
      let before = STILL;
      for (let t = 0; t <= total; t += 1 / 60) {
        const now = gesturePose(slot, t, 1);
        for (const key of Object.keys(now) as (keyof IdlePose)[]) expect(Math.abs(now[key] - before[key])).toBeLessThan(0.1);
        before = now;
      }
      expect(size(gesturePose(slot, total / 2, 1))).toBeGreaterThan(0);
    }
  });
});

describe("IdleDirector", () => {
  it("makes a gesture after a few quiet seconds, then a different one", () => {
    const d = new IdleDirector(() => 0);
    run(d, 3);
    expect(d.current).toBeNull();
    run(d, 1.5);
    const first = d.current;
    expect(first).not.toBeNull();
    run(d, IDLE_SECONDS[first!] + 8.5);
    expect(d.current).not.toBeNull();
    expect(d.current).not.toBe(first);
  });

  it("drops the gesture and goes still when she is needed for something else", () => {
    const d = new IdleDirector(() => 0);
    run(d, 5);
    const pose = run(d, 0.5, false);
    expect(d.current).toBeNull();
    expect(size(pose)).toBe(0);
  });

  it("lets a clip set a gesture's length and do its moving", () => {
    const d = new IdleDirector(() => 0);
    for (const slot of slots) d.setClipSeconds(slot, 1);
    run(d, 4.5);
    expect(d.gesture?.time).toBeLessThan(1);
    expect(run(d, 0.1).armRaise).toBe(0);
    run(d, 1.2);
    expect(d.current).toBeNull();
  });

  it("yawns at night only, and not every time", () => {
    const seen = (sleepy: boolean) => {
      const d = new IdleDirector(() => 0.3);
      const all: string[] = [];
      for (let t = 0; t < 200; t += 0.5) {
        run(d, 0.5, true, false, sleepy);
        if (d.current && d.gesture!.time < 0.5) all.push(d.current);
      }
      return all;
    };
    expect(seen(false)).not.toContain("idle.yawn");
    const night = seen(true);
    expect(night.slice(0, 3).map((slot) => slot === "idle.yawn")).toEqual([true, false, true]);
  });

  it("opens her mouth for a yawn that a clip does, for as long as the clip", () => {
    const d = new IdleDirector(() => 0);
    d.setClipSeconds("idle.yawn", 8);
    run(d, 4.1, true, false, true);
    const pose = run(d, 4, true, false, true);
    expect(d.current).toBe("idle.yawn");
    expect(pose.mouth).toBeGreaterThan(0.9);
    expect(pose.eyesClosed).toBeGreaterThan(0.9);
    expect(pose.armRaise).toBe(0);
  });

  it("does not look around while the pointer is near", () => {
    const d = new IdleDirector(() => 0);
    for (let i = 0; i < 12; i++) {
      run(d, 6, true, true);
      expect(d.current).not.toBe("idle.look_around");
    }
  });
});
