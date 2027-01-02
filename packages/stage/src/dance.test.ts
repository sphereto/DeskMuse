import { describe, expect, it } from "vitest";
import { Dancer, movePose, seated, withDance, type Dance, type Move } from "./dance";
import { STILL } from "./idle";

const numbers = (d: Dance): number[] => [...Object.values(d.body), ...Object.values(d.limbs)];
const FRAME = 1 / 30;

/** Plays music at `bpm` the way the native side reports it: once a second. */
function play(dancer: Dancer, from: number, seconds: number, bpm: number | null, free = true) {
  const poses: (Dance | null)[] = [];
  let reported = -Infinity;
  for (let t = from; t < from + seconds; t += FRAME) {
    if (t - reported >= 1) {
      reported = t;
      const beat = bpm ? 60 / bpm : 1;
      dancer.hear({ playing: true, bpm, sinceBeatMs: (t % beat) * 1000 }, t * 1000);
    }
    poses.push(dancer.update(FRAME, t * 1000, free));
  }
  return poses;
}

describe("moves", () => {
  it("repeat every four beats and stay within what her joints can do", () => {
    for (const move of ["sway", "bounce", "twist", "swing"] as Move[]) {
      for (let b = 0; b < 4; b += 0.1) {
        const [now, later] = [numbers(movePose(move, b)), numbers(movePose(move, b + 4))];
        now.forEach((n, i) => expect(later[i]).toBeCloseTo(n, 6));
        expect(Math.max(...now.map(Math.abs))).toBeLessThan(1.7);
      }
    }
  });
});

describe("Dancer", () => {
  it("does nothing without music", () => {
    const d = new Dancer();
    expect(d.update(FRAME, 0, true)).toBeNull();
  });

  it("never jumps, whatever the music does", () => {
    const d = new Dancer();
    const poses = [
      ...play(d, 0, 20, 128),
      ...play(d, 20, 5, null),
      ...play(d, 25, 10, 90),
      ...play(d, 35, 3, 90, false),
      ...play(d, 38, 10, 150),
    ];
    let before = numbers({ body: STILL, limbs: { knees: 0, turn: 0, leftArm: 0, rightArm: 0, leftElbow: 0, rightElbow: 0, leftPaw: 0, rightPaw: 0, leftHeel: 0, rightHeel: 0 } });
    for (const pose of poses) {
      const now = pose ? numbers(pose) : before.map(() => 0);
      now.forEach((n, i) => expect(Math.abs(n - before[i]!)).toBeLessThan(0.25));
      before = now;
    }
  });

  it("bends her knees on the beat", () => {
    const d = new Dancer();
    play(d, 0, 8, 120);
    // 120 a minute: beats fall on every half second.
    const onBeat: number[] = [];
    const between: number[] = [];
    let i = 0;
    for (const pose of play(d, 8, 4, 120)) {
      const t = i++ * FRAME;
      const phase = (t % 0.5) / 0.5;
      if (phase < 0.08 || phase > 0.92) onBeat.push(pose!.limbs.knees);
      if (Math.abs(phase - 0.5) < 0.08) between.push(pose!.limbs.knees);
    }
    expect(Math.min(...onBeat)).toBeGreaterThan(Math.max(...between));
  });

  it("only sways when there is no beat", () => {
    const d = new Dancer();
    const poses = play(d, 0, 30, null);
    // Her hands stay low: none of the livelier moves.
    expect(Math.max(...poses.map((p) => p?.limbs.leftPaw ?? 0))).toBe(0);
    expect(Math.max(...poses.map((p) => p?.limbs.leftArm ?? 0))).toBeLessThan(0.3);
    expect(poses.at(-1)).not.toBeNull();
  });

  it("stops when the music stops, when she is busy, and when nobody reports any more", () => {
    const d = new Dancer();
    play(d, 0, 5, 120);
    d.hear({ playing: false, bpm: null, sinceBeatMs: 0 }, 5000);
    for (let t = 5; t < 6; t += FRAME) d.update(FRAME, t * 1000, true);
    expect(d.update(FRAME, 6000, true)).toBeNull();

    play(d, 10, 5, 120);
    for (let t = 15; t < 16; t += FRAME) d.update(FRAME, t * 1000, false);
    expect(d.update(FRAME, 16_000, false)).toBeNull();

    play(d, 20, 5, 120);
    for (let t = 25; t < 32; t += FRAME) d.update(FRAME, t * 1000, true);
    expect(d.update(FRAME, 32_000, true)).toBeNull();
  });

  it("keeps her seat on a window edge", () => {
    const pose = seated(movePose("twist", 0.3));
    expect(pose.limbs.turn).toBe(0);
    expect(pose.limbs.knees).toBe(0);
    expect(withDance(STILL, pose).hipsShift).toBe(0);
    expect(withDance(STILL, null)).toBe(STILL);
  });
});
