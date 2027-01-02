import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import * as THREE from "three";
import { VrmCharacter } from "./vrm";
import { STILL } from "./idle";
import { about, makeVrma, sampleVrma } from "./vrma-fixture";
import { NEUTRAL, type Emote } from "./reactions";

/** The new inputs, switched off: on her feet, awake, no reaction. */
const CALM = { floorSit: 0, slump: 0, emote: NEUTRAL, idle: STILL, clips: [] };

// test-fixtures/test-model.vrm is a tiny original VRM 1.0 file written by make_test_vrm.py.
function loadFixture(): ArrayBuffer {
  const file = readFileSync(new URL("../test-fixtures/test-model.vrm", import.meta.url));
  return file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer;
}

describe("VrmCharacter", () => {
  it("loads a VRM 1.0 file and reports its name", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    expect(character.label).toContain("Synthetic test model");
  });

  it("rejects bytes that are not a model", async () => {
    await expect(VrmCharacter.fromBuffer(new ArrayBuffer(16))).rejects.toThrow();
  });

  it("scales to the standard height and produces body segments with sane sizes", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    const segments = character.segments();
    expect(segments.length).toBeGreaterThanOrEqual(10);
    for (const s of segments) {
      expect(Number.isFinite(s.a.x + s.a.y + s.a.z + s.b.x + s.b.y + s.b.z)).toBe(true);
      expect(s.radius).toBeGreaterThan(0);
    }
  });

  it("finds a head position and survives an update with gaze, blink and breath", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    const head = character.headPosition(new THREE.Vector3());
    expect(head.y).toBeGreaterThan(0);
    character.update({
      dt: 1 / 60,
      time: 1,
      gaze: { yaw: 0.4, pitch: -0.2 },
      blink: 1, mouth: 0,
      breath: 0.5,
      lookTarget: new THREE.Vector3(1, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
    });
    expect(Number.isFinite(character.headPosition(new THREE.Vector3()).x)).toBe(true);
  });
});

describe("VrmCharacter physics and pose", () => {
  const frame = (character: VrmCharacter, seconds: number) => {
    for (let t = 0; t < seconds; t += 1 / 60) {
      character.update({
        dt: 1 / 60,
        time: t,
        gaze: { yaw: 0, pitch: 0 },
        blink: 0, mouth: 0,
        breath: 0,
        lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
      });
    }
  };

  const hairTip = (character: VrmCharacter) =>
    (character.root.getObjectByName("hair3") as THREE.Object3D).getWorldPosition(new THREE.Vector3());

  /** Loads, runs a moment at the origin, then moves her to where the stage puts her (far from the origin). */
  async function movedCharacter(resetAfterMove: boolean, secondsAfterMove: number) {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    frame(character, 0.5);
    character.root.position.set(8.5, 0.24, 0);
    character.root.updateMatrixWorld(true);
    if (resetAfterMove) character.resetPhysics();
    frame(character, secondsAfterMove);
    return character;
  }

  /** How far sideways the hair tip is from her head. Hanging hair is near 0; hair flung toward the old place is far. */
  const sidewaysOffset = (character: VrmCharacter) =>
    Math.abs(hairTip(character).x - character.headPosition(new THREE.Vector3()).x);

  it("hair hangs normally right after she is moved, once physics is reset", async () => {
    const character = await movedCharacter(true, 1 / 60);
    expect(sidewaysOffset(character)).toBeLessThan(0.3);
  });

  it("without the reset the hair is flung toward its old position (the bug this guards against)", async () => {
    const character = await movedCharacter(false, 1 / 60);
    expect(sidewaysOffset(character)).toBeGreaterThan(0.5);
  });

  it("settles instead of oscillating forever, and survives a very long frame", async () => {
    const character = await movedCharacter(true, 1 / 60);
    frame(character, 4);
    const before = hairTip(character).clone();
    frame(character, 1);
    expect(hairTip(character).distanceTo(before)).toBeLessThan(0.02);
    character.update({
      dt: 5,
      time: 99,
      gaze: { yaw: 0, pitch: 0 },
      blink: 0, mouth: 0,
      breath: 0,
      lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
    });
    expect(sidewaysOffset(character)).toBeLessThan(0.3);
  });

  it("lowers the arms from the T-pose", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    frame(character, 0.2);
    const arm = character.segments().find((s) => Math.abs(s.a.x - s.b.x) < Math.abs(s.a.y - s.b.y) && s.a.y > 0.8 && Math.abs(s.a.x) > 0.1);
    expect(arm, "an arm segment pointing mostly downward").toBeDefined();
    expect((arm as { a: THREE.Vector3; b: THREE.Vector3 }).b.y).toBeLessThan((arm as { a: THREE.Vector3 }).a.y);
  });
});

describe("VrmCharacter walking", () => {
  const input = (blend: number, phase: number) => ({
    dt: 1 / 60,
    time: 0,
    gaze: { yaw: 0, pitch: 0 },
    blink: 0, mouth: 0,
    breath: 0,
    lookTarget: new THREE.Vector3(0, 1, 3),
    walk: { blend, phase },
    sit: 0,
    ...CALM,
  });

  it("swings the legs in opposition while walking and keeps them still when standing", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    const leg = (name: "leftUpperLeg" | "rightUpperLeg") =>
      (character as unknown as { vrm: { humanoid: { getNormalizedBoneNode(n: string): THREE.Object3D } } }).vrm.humanoid.getNormalizedBoneNode(name);
    character.update(input(0, 1));
    expect(leg("leftUpperLeg").rotation.x).toBeCloseTo(0, 9);
    character.update(input(1, Math.PI / 2));
    expect(leg("leftUpperLeg").rotation.x).toBeLessThan(-0.3);
    expect(leg("rightUpperLeg").rotation.x).toBeGreaterThan(0.3);
  });
});


describe("VrmCharacter resting and reacting", () => {
  const input = (extra: Partial<{ floorSit: number; slump: number; emote: Emote }>) => ({
    dt: 1 / 60,
    time: 0,
    gaze: { yaw: 0, pitch: 0 },
    blink: 0, mouth: 0,
    breath: 0,
    lookTarget: new THREE.Vector3(0, 1, 3),
    walk: { blend: 0, phase: 0 },
    sit: 0,
    ...CALM,
    ...extra,
  });
  const bone = (character: VrmCharacter, name: string) =>
    (character as unknown as { vrm: { humanoid: { getNormalizedBoneNode(n: string): THREE.Object3D } } }).vrm.humanoid.getNormalizedBoneNode(name);

  it("sits on the floor with her legs out in front", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    character.update(input({ floorSit: 1 }));
    expect(bone(character, "leftUpperLeg").rotation.x).toBeLessThan(-1);
    expect(bone(character, "rightUpperLeg").rotation.x).toBeLessThan(-1);
  });

  it("folds forward when asleep", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    character.update(input({ floorSit: 1, slump: 1 }));
    expect(bone(character, "head").rotation.x).toBeGreaterThan(0.4);
    expect(bone(character, "spine").rotation.x).toBeGreaterThan(0.2);
  });

  it("shows the reaction's expression and clears the others, even on a model that lacks them", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    const manager = (character as unknown as { vrm: { expressionManager: { setValue(n: string, v: number): void } } }).vrm.expressionManager;
    const set = new Map<string, number>();
    const original = manager.setValue.bind(manager);
    manager.setValue = (name, value) => {
      set.set(name, value);
      original(name, value);
    };
    character.update(input({ emote: { ...NEUTRAL, expression: "happy", weight: 0.8 } }));
    expect(set.get("happy")).toBeCloseTo(0.8, 5);
    expect(set.get("angry")).toBe(0);
    expect(set.get("surprised")).toBe(0);
    character.update(input({}));
    expect(set.get("happy")).toBe(0);
  });

  it("turns her head with the reaction", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    character.update(input({ emote: { ...NEUTRAL, expression: "angry", weight: 1, headYaw: 0.3 } }));
    expect(bone(character, "head").rotation.y).toBeGreaterThan(0.1);
  });
});

describe("the model she ships with (VRM 0.x)", () => {
  it("stands with her arms down, not up", async () => {
    // It has textures, which the loader decodes through browser globals. Node has none; the pose does not need them.
    vi.stubGlobal("self", globalThis);
    const quiet = vi.spyOn(console, "error").mockImplementation(() => {});
    const file = readFileSync(new URL("../../../characters/koharu/model.vrm", import.meta.url));
    const bytes = file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer;
    const character = await VrmCharacter.fromBuffer(bytes);
    character.update({
      dt: 1 / 60,
      time: 0,
      gaze: { yaw: 0, pitch: 0 },
      blink: 0, mouth: 0,
      breath: 0,
      lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
    });
    // Arm segments run downward: each starts higher than it ends.
    const arms = character.segments().filter((s) => Math.abs(s.a.x) > 0.05 && s.a.y > 0.8 && s.radius < 0.08);
    expect(arms.length).toBeGreaterThanOrEqual(4);
    for (const arm of arms) expect(arm.b.y).toBeLessThan(arm.a.y);

    // Its surprised face is a custom one with a capital letter; a startled reaction has to reach it.
    const manager = (character as unknown as { vrm: { expressionManager: { getValue(n: string): number | null } } }).vrm
      .expressionManager;
    character.update({
      dt: 1 / 60,
      time: 0,
      gaze: { yaw: 0, pitch: 0 },
      blink: 0, mouth: 0,
      breath: 0,
      lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
      emote: { ...NEUTRAL, expression: "surprised", weight: 0.7 },
    });
    expect(manager.getValue("Surprised")).toBeCloseTo(0.7, 5);
    quiet.mockRestore();
    vi.unstubAllGlobals();
  });
});

describe("VrmCharacter clips", () => {
  const still = (character: VrmCharacter, weight: number) =>
    character.update({
      dt: 1 / 60,
      time: 0,
      gaze: { yaw: 0, pitch: 0 },
      blink: 0, mouth: 0,
      breath: 0,
      lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
      clips: weight > 0 ? [{ slot: "idle.stand", variant: 0, time: 0.5, weight }] : [],
    });
  const shipped = () => {
    vi.stubGlobal("self", globalThis); // the texture loader looks for it
    const file = readFileSync(new URL("../../../characters/koharu/model.vrm", import.meta.url));
    return file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer;
  };
  const handHeight = (character: VrmCharacter) => {
    character.root.updateMatrixWorld(true);
    // The end of the left arm chain in the hit-map segments is the highest or lowest thing on her left side.
    const left = character.segments().flatMap((s) => [s.a, s.b]).filter((p) => p.x > 0.15);
    return Math.max(...left.map((p) => p.y));
  };

  for (const [what, load] of [
    ["a 1.0 model", loadFixture],
    ["the built-in 0.x model", shipped],
  ] as const) {
    it(`lays a clip over ${what}, and lets go of it`, async () => {
      const character = await VrmCharacter.fromBuffer(load());
      expect(character.clipSeconds("idle.stand")).toBeNull();
      await character.addClip("idle.stand", sampleVrma());
      expect(character.clipSeconds("idle.stand")).toBeCloseTo(1);
      expect(await character.addClip("idle.stand", sampleVrma())).toBe(1);
      expect(character.clipCount("idle.stand")).toBe(2);
      still(character, 0);
      const down = handHeight(character);
      still(character, 1);
      expect(handHeight(character)).toBeGreaterThan(down + 0.2);
      still(character, 0);
      expect(handHeight(character)).toBeCloseTo(down, 2);
    }, 30_000);
  }

  for (const [what, load] of [
    ["a 1.0 model", loadFixture],
    ["the built-in 0.x model", shipped],
  ] as const) {
    it(`adds what she does while she sits to the sitting clip on ${what}`, async () => {
      const character = await VrmCharacter.fromBuffer(load());
      const pose = (clip: boolean, idle: Partial<typeof CALM.idle>, slump = 0) => {
        character.update({
          dt: 1 / 60, time: 1, gaze: { yaw: 0, pitch: 0 }, blink: 0, mouth: 0, breath: 0,
          lookTarget: new THREE.Vector3(0, 1, 3),
          walk: { blend: 0, phase: 0 },
          ...CALM,
          sit: 1,
          slump,
          idle: { ...CALM.idle, ...idle },
          clips: clip ? [{ slot: "sit.edge", variant: 0, time: 0.5, weight: 1 }] : [],
        });
        return { hand: handHeight(character), head: character.headPosition(new THREE.Vector3()) };
      };
      const none = about("z", 0);
      await character.addClip("sit.edge", makeVrma([0, 1], { leftUpperArm: [about("z", -1.2), about("z", -1.2)], spine: [none, none] }));
      for (let i = 0; i < 90; i++) pose(true, {});
      const rest = pose(true, {});
      expect(pose(true, { armRaise: 2 }).hand).toBeGreaterThan(rest.hand + 0.2);
      // Her arms take a moment to arrive.
      for (let i = 0; i < 90; i++) pose(true, { reach: 1 });
      const stretched = pose(true, { reach: 1 }).hand;
      expect(stretched).toBeGreaterThan(rest.hand + 0.3);
      // Only her arms: her back still does what the clip says, which moves her hands a little.
      expect(stretched).toBeCloseTo(pose(false, { reach: 1 }).hand, 1);
      for (let i = 0; i < 90; i++) pose(true, {});
      expect(pose(true, {}, 1).head.z).toBeGreaterThan(rest.head.z + 0.03);
      // To the same side as without a clip.
      const [with_, without] = [pose(true, { spineRoll: 0.3 }).head.x, pose(false, { spineRoll: 0.3 }).head.x];
      expect(Math.abs(with_)).toBeGreaterThan(0.03);
      expect(Math.sign(with_)).toBe(Math.sign(without));
      for (let i = 0; i < 90; i++) pose(true, {});
      expect(pose(true, {}).hand).toBeCloseTo(rest.hand, 2);
    }, 30_000);
  }

  for (const [what, load] of [
    ["a 1.0 model", loadFixture],
    ["the built-in 0.x model", shipped],
  ] as const) {
    it(`finds the knocks in a clip on ${what}, and leaves her as she was`, async () => {
      const character = await VrmCharacter.fromBuffer(load());
      character.root.rotation.y = 0.5; // whichever way she is turned
      still(character, 0);
      const before = character.fistPosition(new THREE.Vector3());
      // Her arms are out in a T. The arm swings forward a little, then twice as far as the glass.
      const swing = (side: 1 | -1) => [0, 0.5, 0.9, 0.6, 0.9, 0].map((angle) => about("y", side * angle));
      const times = [0, 0.3, 0.5, 0.7, 0.9, 1.4];
      await character.addClip("due.knock", makeVrma(times, { rightUpperArm: swing(1) }));
      await character.addClip("due.knock", makeVrma(times, { leftUpperArm: swing(-1) }));
      await character.addClip("due.knock", makeVrma([0, 1], { rightUpperArm: [about("y", 0.9), about("y", 0.9)] }));
      for (const [variant, hand] of [[0, "right"], [1, "left"]] as const) {
        const knocks = character.clipKnocks(variant)!;
        expect(knocks.hand).toBe(hand);
        expect(knocks.times).toHaveLength(2);
        expect(knocks.times[0]).toBeCloseTo(0.5, 1);
        expect(knocks.times[1]).toBeCloseTo(0.9, 1);
      }
      expect(character.clipKnocks(2)).toBeNull();
      expect(character.fistPosition(new THREE.Vector3()).distanceTo(before)).toBeLessThan(1e-4);
      expect(character.clipMovesHips("due.knock", 0)).toBe(false);
      await character.addClip("sleep.floor", sampleVrma());
      expect(character.clipMovesHips("sleep.floor", 0)).toBe(true);
    }, 30_000);
  }

  it("refuses a file that is not a clip", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    await expect(character.addClip("idle.stand", loadFixture())).rejects.toThrow();
  });
});
