import { describe, expect, it } from "vitest";
import { IDLE_SECONDS, IdleDirector, MOVE_SECONDS, STILL, gesturePose, type IdlePose, type IdleSlot, type Move } from "./idle";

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
    for (const slot of Object.keys(MOVE_SECONDS) as Move[]) {
      const total = MOVE_SECONDS[slot];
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

describe("on a window and behind one", () => {
  const seen = (signals: object, seconds = 400) => {
    let n = 0;
    const d = new IdleDirector(() => (n = (n * 7 + 3) % 10) / 10);
    for (const slot of slots) d.setClipSeconds(slot, 1);
    const all = new Set<Move>();
    for (let t = 0; t < seconds; t += 0.1) {
      d.update(0.1, { free: true, engaged: false, ...signals });
      if (d.current) all.add(d.current);
      expect(d.gesture).toBeNull();
    }
    return all;
  };

  it("does what fits the place, never what needs her feet", () => {
    const seat = seen({ place: "seat" });
    for (const move of ["look_down", "hum", "kick", "idle.stretch"] as const) expect(seat).toContain(move);
    expect(seat).not.toContain("idle.shift_weight");
    const behind = seen({ place: "behind" });
    expect(behind).toContain("look_in");
    for (const move of ["hum", "kick", "idle.stretch", "idle.shift_weight"] as const) expect(behind).not.toContain(move);
  });

  it("does not hum over music or work, looks at a near pointer, and yawns at night", () => {
    expect(seen({ place: "seat", quiet: true })).not.toContain("hum");
    const near = seen({ place: "seat", engaged: true });
    expect(near).not.toContain("look_down");
    expect(near).not.toContain("idle.look_around");
    expect(seen({ place: "seat", sleepy: true })).toContain("idle.yawn");
  });

  it("keeps going with the pointer near, wherever she is", () => {
    for (const place of ["stand", "seat", "behind"] as const) {
      const d = new IdleDirector(() => 0.3);
      let moves = 0;
      for (let t = 0, before: Move | null = null; t < 200; t += 0.05) {
        const pose = d.update(0.05, { free: true, engaged: true, quiet: true, place });
        expect(Object.values(pose).every(Number.isFinite)).toBe(true);
        if (d.current && !before) moves++;
        before = d.current;
      }
      expect(moves).toBeGreaterThan(8);
    }
  });

  it("stops when she gets up, and looks toward the window she is behind", () => {
    const d = new IdleDirector(() => 0);
    const go = (seconds: number, place: "seat" | "stand" | "behind") => {
      let pose = STILL;
      for (let t = 0; t < seconds; t += 0.05) pose = d.update(0.05, { free: true, engaged: false, place, inward: -1 });
      return pose;
    };
    go(5, "seat");
    expect(d.current).toBe("look_down");
    go(0.5, "stand");
    expect(d.current).toBeNull();
    const b = new IdleDirector(() => 0);
    let yaw = 0;
    for (let t = 0; t < 6; t += 0.05) yaw = b.update(0.05, { free: true, engaged: false, place: "behind", inward: -1 }).headYaw;
    expect(b.current).toBe("look_in");
    expect(yaw).toBeLessThan(-0.3);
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
    run(d, MOVE_SECONDS[first!] + 8.5);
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
