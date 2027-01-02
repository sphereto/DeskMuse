import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import * as THREE from "three";
import { clearArms, depthIn, sliceUp, type BodyShape } from "./body-shape";
import { VrmCharacter } from "./vrm";
import { STILL, type IdlePose } from "./idle";
import { NEUTRAL } from "./reactions";

/** A tube of points: 0.1 wide each way along x, 0.06 along z, from y = 0 to 0.6. */
function tube(rx = 0.1, rz = 0.06): number[] {
  const points: number[] = [];
  for (let y = 0; y <= 0.6; y += 0.01) {
    for (let a = 0; a < 24; a++) points.push(rx * Math.cos((a / 24) * Math.PI * 2), y, rz * Math.sin((a / 24) * Math.PI * 2));
  }
  return points;
}

/** One arm hanging straight down at `x`, beside a tube. */
function armBeside(x: number): { shape: BodyShape; root: THREE.Object3D; hand: THREE.Object3D } {
  const [root, body, shoulder, elbow, hand] = Array.from({ length: 5 }, () => new THREE.Object3D()) as [THREE.Object3D, THREE.Object3D, THREE.Object3D, THREE.Object3D, THREE.Object3D];
  root.add(body, shoulder);
  shoulder.add(elbow);
  elbow.add(hand);
  shoulder.position.set(x, 0.62, 0);
  elbow.position.set(0, -0.22, 0);
  hand.position.set(0, -0.2, 0);
  const arm = { shoulder, elbow, hand, sleeve: 0.04, palm: 0.02, fingers: new THREE.Vector3(0, -0.06, 0), swung: null };
  return { shape: { trunk: [{ node: body, volume: sliceUp(tube())! }], arms: [arm] }, root, hand };
}

describe("her outline", () => {
  it("is measured from points, and says nothing about a handful of them", () => {
    const volume = sliceUp(tube())!;
    for (const slice of volume.slices) {
      expect(slice.rx).toBeCloseTo(0.1, 2);
      expect(slice.rz).toBeCloseTo(0.06, 2);
    }
    expect(sliceUp([0, 0, 0, 1, 1, 1])).toBeNull();
  });

  it("knows how deep something is in it, and the way out", () => {
    const volume = sliceUp(tube())!;
    const out = new THREE.Vector3();
    expect(depthIn(volume, new THREE.Vector3(0.2, 0.3, 0), 0.02, out)).toBe(0);
    expect(depthIn(volume, new THREE.Vector3(0.09, 0.3, 0), 0.02, out)).toBeCloseTo(0.03, 2);
    expect(out.x).toBeCloseTo(1, 3);
    expect(depthIn(volume, new THREE.Vector3(0, 0.3, 0.05), 0, out)).toBeCloseTo(0.01, 2);
    expect(out.z).toBeCloseTo(1, 3);
    expect(depthIn(volume, new THREE.Vector3(0, 0.9, 0), 0.05, out)).toBe(0);
  });
});

describe("keeping her arms out of her body", () => {
  it("leaves an arm that is clear alone", () => {
    const { shape, root } = armBeside(0.3);
    clearArms(shape, root, 1 / 60);
    expect(shape.arms[0]!.shoulder.quaternion.angleTo(new THREE.Quaternion())).toBeLessThan(1e-6);
  });

  it("swings an arm that is inside out to her side, and no further than it must", () => {
    const { shape, root, hand } = armBeside(0.1);
    clearArms(shape, root, 1 / 60);
    root.updateMatrixWorld(true);
    const at = hand.getWorldPosition(new THREE.Vector3());
    expect(at.x).toBeGreaterThan(0.11);
    expect(at.x).toBeLessThan(0.2);
  });

  it("follows a sudden need over several frames", () => {
    const { shape, root } = armBeside(0.3);
    clearArms(shape, root, 1 / 60);
    const shoulder = shape.arms[0]!.shoulder;
    shoulder.position.x = 0.1;
    const turns: number[] = [];
    for (let i = 0; i < 60; i++) {
      shoulder.quaternion.identity(); // the pose is made afresh every frame
      clearArms(shape, root, 1 / 60);
      turns.push(shoulder.quaternion.angleTo(new THREE.Quaternion()));
    }
    expect(turns[0]!).toBeLessThan(turns.at(-1)! * 0.3);
    expect(turns.at(-1)!).toBeGreaterThan(0.05);
  });
});

describe("Koharu", () => {
  /** The real model without its pictures, which cannot be decoded outside a browser. */
  const load = () => {
    const file = readFileSync(new URL("../../../characters/koharu/model.vrm", import.meta.url));
    const length = file.readUInt32LE(12);
    const json = JSON.parse(file.toString("utf8", 20, 20 + length)) as Record<string, any>;
    json["materials"] = json["materials"].map(({ name }: { name: string }) => ({ name }));
    delete json["textures"];
    delete json["images"];
    delete json["extensions"].VRM.materialProperties;
    delete json["extensions"].VRM.meta.texture;
    const text = Buffer.from(JSON.stringify(json).padEnd(length, " "));
    text.copy(file, 20);
    return VrmCharacter.fromBuffer(file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer);
  };
  const pose = (character: VrmCharacter, more: { sit?: number; idle?: Partial<IdlePose>; knock?: number; gap?: number }) => {
    for (let i = 0; i < 30; i++) {
      character.update({
        dt: 1 / 30, time: 1, gaze: { yaw: 0, pitch: 0 }, blink: 0, mouth: 0, breath: 0, lookTarget: new THREE.Vector3(0, 1.4, 3),
        walk: { blend: 0, phase: 0 }, floorSit: 0, slump: 0, emote: NEUTRAL, clips: [], sit: more.sit ?? 0, knock: more.knock ?? 0, idle: { ...STILL, ...more.idle },
        ...(more.gap === undefined ? {} : { hold: { weight: 1, gap: more.gap } }),
      });
    }
    const [left, right] = (["left", "right"] as const).map((side) => character.fistPosition(new THREE.Vector3(), side)) as [THREE.Vector3, THREE.Vector3];
    return { left, right };
  };

  it("holds her hands beside her when standing, and in her lap when sitting", async () => {
    const character = await load();
    const standing = pose(character, {});
    expect(standing.left.x).toBeGreaterThan(0.18);
    expect(standing.right.x).toBeLessThan(-0.18);
    for (const lean of [0, 0.2]) {
      const seated = pose(character, { sit: 1, idle: { chestPitch: lean } });
      for (const hand of [seated.left, seated.right]) {
        // Above the edge she sits on, in front of her, near the middle: not through the window.
        expect(hand.y).toBeGreaterThan(character.seatOffsetM + 0.05);
        expect(hand.z).toBeGreaterThan(0.1);
        expect(Math.abs(hand.x)).toBeLessThan(0.12);
      }
    }
    const stretching = pose(character, { sit: 1, idle: { armRaise: 2.4 } });
    expect(stretching.left.y).toBeGreaterThan(1.4);
  }, 30_000);

  it("lets go of a pose completely", async () => {
    const character = await load();
    const before = pose(character, {});
    for (const between of [{ sit: 1 }, { knock: 1 }, { gap: 0 }]) {
      pose(character, between);
      const after = pose(character, {});
      expect(after.left.distanceTo(before.left)).toBeLessThan(0.005);
      expect(after.right.distanceTo(before.right)).toBeLessThan(0.005);
    }
  }, 30_000);
});
