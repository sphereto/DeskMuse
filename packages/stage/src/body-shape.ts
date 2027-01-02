// Keeps her arms out of her body. Poses and clips turn bones without knowing how thick her clothes are, so on a wide
// sweater the hands and sleeves would sink in. Her outline is measured once from the model, in slices along each bone
// of her trunk and thighs; each frame an arm that is inside it is swung out at the shoulder, by as little as will do.

import * as THREE from "three";
import type { VRM, VRMHumanBoneName } from "@pixiv/three-vrm";

/** An oval cross-section in a bone's own space, looking along y. */
interface Slice {
  x: number;
  z: number;
  rx: number;
  rz: number;
}

/** Slices along one bone from `bottom` up, `SLICE_M` apart. Empty ones are filled from their neighbours. */
export interface Volume {
  bottom: number;
  slices: Slice[];
}

export interface BodyShape {
  trunk: { node: THREE.Object3D; volume: Volume }[];
  arms: Arm[];
}

interface Arm {
  shoulder: THREE.Object3D;
  elbow: THREE.Object3D;
  hand: THREE.Object3D;
  /** Half the thickness of the sleeve and of the hand, in the model's own size. */
  sleeve: number;
  palm: number;
  /** From the wrist to about the first finger joints, in the hand's space. */
  fingers: THREE.Vector3;
  /** How the arm is swung just now, or null before the first frame. */
  swung: THREE.Quaternion | null;
}

const SLICE_M = 0.03;
const TRUNK: VRMHumanBoneName[] = ["hips", "spine", "chest", "upperChest", "leftUpperLeg", "rightUpperLeg"];
/** Fewer points than this say nothing about a shape. */
const MIN_POINTS = 24;
/** A sleeve may rest this far into the body: cloth gives, and arms held clear of it look stiff. */
const GIVE_M = 0.008;
/** The most an arm is ever swung, in radians. Beyond this the pose itself is at fault. */
const MAX_SWING = 0.7;
const ROUNDS = 4;
/** How fast the swing follows what is needed (per second): a brush against her side must not look like a twitch. */
const FOLLOW = 14;

/** Slices through a cloud of points (x, y, z, x, y, z...), or null when there are too few. */
export function sliceUp(points: readonly number[]): Volume | null {
  if (points.length < MIN_POINTS * 3) return null;
  let bottom = Infinity;
  let top = -Infinity;
  for (let i = 1; i < points.length; i += 3) {
    bottom = Math.min(bottom, points[i]!);
    top = Math.max(top, points[i]!);
  }
  const count = Math.max(1, Math.ceil((top - bottom) / SLICE_M));
  const boxes = Array.from({ length: count }, () => ({ n: 0, x0: Infinity, x1: -Infinity, z0: Infinity, z1: -Infinity }));
  for (let i = 0; i < points.length; i += 3) {
    const box = boxes[Math.min(count - 1, Math.floor((points[i + 1]! - bottom) / SLICE_M))]!;
    box.n++;
    box.x0 = Math.min(box.x0, points[i]!);
    box.x1 = Math.max(box.x1, points[i]!);
    box.z0 = Math.min(box.z0, points[i + 2]!);
    box.z1 = Math.max(box.z1, points[i + 2]!);
  }
  const good = boxes.flatMap((box, at) => (box.n >= 4 ? [{ at, box }] : []));
  if (good.length === 0) return null;
  const slices = boxes.map((_, i) => {
    const { box } = good.reduce((best, other) => (Math.abs(other.at - i) < Math.abs(best.at - i) ? other : best));
    return { x: (box.x0 + box.x1) / 2, z: (box.z0 + box.z1) / 2, rx: (box.x1 - box.x0) / 2, rz: (box.z1 - box.z0) / 2 };
  });
  return { bottom, slices };
}

/**
 * How far a ball at `p` is inside the volume, with the way out written to `out` (sideways only, length 1).
 * 0 when it is outside.
 */
export function depthIn(volume: Volume, p: THREE.Vector3, radius: number, out: THREE.Vector3): number {
  const at = (p.y - volume.bottom) / SLICE_M - 0.5;
  const last = volume.slices.length - 1;
  // Past either end the shape closes over half the ball's own size, so nothing jumps as an arm passes the edge.
  const past = Math.max(-0.5 - at, at - last - 0.5, 0) * SLICE_M;
  if (past > 0 && past >= radius) return 0;
  const low = volume.slices[THREE.MathUtils.clamp(Math.floor(at), 0, last)]!;
  const high = volume.slices[THREE.MathUtils.clamp(Math.floor(at) + 1, 0, last)]!;
  const t = THREE.MathUtils.clamp(at - Math.floor(at), 0, 1);
  const mix = (key: keyof Slice): number => low[key] + (high[key] - low[key]) * t;
  const reach = Math.sqrt(radius * radius - past * past);
  const [rx, rz] = [mix("rx") + reach, mix("rz") + reach];
  const [x, z] = [p.x - mix("x"), p.z - mix("z")];
  const ratio = Math.hypot(x / rx, z / rz);
  if (ratio >= 1) return 0;
  // Straight out from the oval's surface.
  out.set(x / (rx * rx), 0, z / (rz * rz));
  if (out.lengthSq() < 1e-9) out.set(Math.sign(p.x) || 1, 0, 0);
  out.normalize();
  // Distance to the surface along that direction.
  const a = (out.x / rx) ** 2 + (out.z / rz) ** 2;
  const b = (x * out.x) / (rx * rx) + (z * out.z) / (rz * rz);
  return (-b + Math.sqrt(b * b - a * (ratio * ratio - 1))) / a;
}

/** Measures her. Call it while the model is still in the pose it was saved in. */
export function measureBody(vrm: VRM, root: THREE.Object3D): BodyShape | null {
  const { humanoid } = vrm;
  root.updateMatrixWorld(true);
  const owners = new Map<THREE.Object3D, VRMHumanBoneName>();
  for (const name of Object.keys(humanoid.humanBones) as VRMHumanBoneName[]) {
    const bone = humanoid.getRawBoneNode(name);
    if (bone) owners.set(bone, name);
  }
  const ownerOf = (bone: THREE.Object3D | null): VRMHumanBoneName | null => {
    for (let b = bone; b; b = b.parent) {
      const name = owners.get(b);
      if (name) return name;
    }
    return null;
  };

  const clouds = new Map<VRMHumanBoneName, number[]>();
  const p = new THREE.Vector3();
  vrm.scene.traverse((object) => {
    const mesh = object as THREE.SkinnedMesh;
    if (!mesh.isSkinnedMesh) return;
    const { skinIndex, skinWeight, position } = mesh.geometry.attributes;
    if (!skinIndex || !skinWeight || !position) return;
    const names = mesh.skeleton.bones.map(ownerOf);
    // A mesh may share its points with others and use only some of them.
    const index = mesh.geometry.index;
    const used = index ? new Set<number>(index.array) : new Set(Array.from({ length: position.count }, (_, i) => i));
    for (const i of used) {
      let [best, most] = [0, 0];
      for (let k = 0; k < 4; k++) {
        const weight = skinWeight.getComponent(i, k);
        if (weight > most) [best, most] = [skinIndex.getComponent(i, k), weight];
      }
      const name = names[best];
      const node = name && (TRUNK.includes(name) || /LowerArm$|Hand$/.test(name)) ? humanoid.getNormalizedBoneNode(name) : null;
      if (!name || !node) continue;
      node.worldToLocal(mesh.getVertexPosition(i, p).applyMatrix4(mesh.matrixWorld));
      const cloud = clouds.get(name) ?? [];
      clouds.set(name, cloud);
      cloud.push(p.x, p.y, p.z);
    }
  });

  const trunk = TRUNK.flatMap((name) => {
    const node = humanoid.getNormalizedBoneNode(name);
    const volume = sliceUp(clouds.get(name) ?? []);
    return node && volume ? [{ node, volume }] : [];
  });
  // In the T-pose an arm lies along x, so its thickness is what is left.
  const thickness = (name: VRMHumanBoneName): number => {
    const cloud = clouds.get(name) ?? [];
    const sizes: number[] = [];
    for (let i = 0; i < cloud.length; i += 3) sizes.push(Math.hypot(cloud[i + 1]!, cloud[i + 2]!));
    sizes.sort((a, b) => a - b);
    return sizes[Math.floor(sizes.length * 0.7)] ?? 0;
  };
  const arms = (["left", "right"] as const).flatMap((side) => {
    const shoulder = humanoid.getNormalizedBoneNode(`${side}UpperArm`);
    const elbow = humanoid.getNormalizedBoneNode(`${side}LowerArm`);
    const hand = humanoid.getNormalizedBoneNode(`${side}Hand`);
    if (!shoulder || !elbow || !hand) return [];
    const finger = humanoid.getNormalizedBoneNode(`${side}MiddleIntermediate`);
    const fingers = finger ? hand.worldToLocal(finger.getWorldPosition(new THREE.Vector3())) : hand.position.clone().multiplyScalar(0.4);
    return [{ shoulder, elbow, hand, sleeve: thickness(`${side}LowerArm`), palm: Math.min(thickness(`${side}Hand`), 0.03), fingers, swung: null }];
  });
  return trunk.length > 0 && arms.length > 0 ? { trunk, arms } : null;
}

/** Hair saved without any weight hangs by this much of its own stiffness, so it falls when she bows her head. */
const HAIR_WEIGHT = 0.3;

/** Gives weightless hair some weight, and makes what it bumps into as thick as her sleeves really are. */
export function fitHair(vrm: VRM, shape: BodyShape | null): void {
  const springs = vrm.springBoneManager;
  const head = vrm.humanoid.getRawBoneNode("head");
  if (!springs || !head) return;
  const under = (bone: THREE.Object3D, top: THREE.Object3D): boolean => {
    for (let b: THREE.Object3D | null = bone; b; b = b.parent) if (b === top) return true;
    return false;
  };
  for (const { bone, settings } of springs.joints) {
    if (!under(bone, head)) continue;
    const weight = settings.stiffness * HAIR_WEIGHT;
    if (settings.gravityPower >= weight) continue;
    settings.gravityPower = weight;
    settings.gravityDir.set(0, -1, 0);
  }
  for (const [i, side] of (["left", "right"] as const).entries()) {
    const arm = shape?.arms[i];
    const [lower, hand] = [vrm.humanoid.getRawBoneNode(`${side}LowerArm`), vrm.humanoid.getRawBoneNode(`${side}Hand`)];
    if (!arm || !lower) continue;
    for (const collider of springs.colliders) {
      const ball = collider.shape as { radius?: number };
      if (ball.radius === undefined || !under(collider, lower) || (hand && under(collider, hand))) continue;
      ball.radius = Math.max(ball.radius, arm.sleeve);
    }
  }
}

const swing = new THREE.Quaternion();
const turned = new THREE.Quaternion();
const axis = new THREE.Vector3();
const from = new THREE.Vector3();
const local = new THREE.Vector3();
const way = new THREE.Vector3();

/** Swings her arms out of her body, where the pose just made put them inside. */
export function clearArms(shape: BodyShape, root: THREE.Object3D, dt: number): void {
  root.updateMatrixWorld(true);
  const into = shape.trunk.map(({ node, volume }) => ({ node, volume, inverse: node.matrixWorld.clone().invert() }));
  const size = root.getWorldScale(new THREE.Vector3()).x;
  for (const arm of shape.arms) {
    let left = MAX_SWING;
    const posed = arm.shoulder.quaternion.clone();
    const needed = new THREE.Quaternion();
    for (let round = 0; round < ROUNDS && left > 0; round++) {
      let deepest = GIVE_M;
      const at = new THREE.Vector3();
      const push = new THREE.Vector3();
      const a = arm.elbow.getWorldPosition(new THREE.Vector3());
      const b = arm.hand.getWorldPosition(new THREE.Vector3());
      const c = arm.hand.localToWorld(arm.fingers.clone());
      const spots: [THREE.Vector3, number][] = [
        ...[0.25, 0.5, 0.75, 1].map((t): [THREE.Vector3, number] => [a.clone().lerp(b, t), t === 1 ? arm.palm : arm.sleeve]),
        [b.clone().lerp(c, 0.5), arm.palm],
        [c, arm.palm],
      ];
      for (const [spot, radius] of spots) {
        for (const { node, volume, inverse } of into) {
          const depth = depthIn(volume, local.copy(spot).applyMatrix4(inverse), radius, way) * size;
          if (depth <= deepest) continue;
          deepest = depth;
          at.copy(spot);
          push.copy(way).transformDirection(node.matrixWorld).multiplyScalar(depth - GIVE_M);
        }
      }
      if (push.lengthSq() === 0) break;
      // The smallest turn about the shoulder that moves that spot the way it has to go.
      arm.shoulder.getWorldPosition(from);
      at.sub(from);
      axis.crossVectors(at, push);
      const turn = axis.length();
      if (turn < 1e-8) break;
      const angle = Math.min(turn / at.lengthSq(), left);
      left -= angle;
      // That turn is about a world axis; the bone wants it in its parent's space.
      const parent = arm.shoulder.parent!;
      parent.getWorldQuaternion(turned).invert();
      swing.setFromAxisAngle(axis.divideScalar(turn).applyQuaternion(turned), angle);
      arm.shoulder.quaternion.premultiply(swing);
      needed.premultiply(swing);
      arm.shoulder.updateMatrixWorld(true);
    }
    arm.swung = arm.swung ? arm.swung.slerp(needed, 1 - Math.exp(-FOLLOW * dt)) : needed;
    arm.shoulder.quaternion.copy(posed).premultiply(arm.swung);
  }
}
