import * as THREE from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { VRMHumanBoneName, VRMLoaderPlugin, VRMUtils, type VRM } from "@pixiv/three-vrm";
import { clearArms, fitHair, measureBody, type BodyShape } from "./body-shape";
import type { BodySegment, Character, CharacterInput } from "./character";
import { createVRMAnimationClip, VRMAnimationLoaderPlugin, VRMLookAtQuaternionProxy, type VRMAnimation } from "@pixiv/three-vrm-animation";
import { knocksIn, LOOPING, type ClipSlot, type Knocks } from "./clips";
import { TARGET_HEIGHT_M } from "./character";
import type { DanceLimbs } from "./dance";
import { Flow } from "./flow";
import { ARMS, type Arm, type ArmPose } from "./arms";
import { gait, type Gait } from "./gait";
import { Smoothed } from "./motion";
import { SEAT_CHANGE_S, SEAT_HOLD_S, sitting, type Sitting } from "./sitting";
import { STAND_CHANGE_S, STAND_HOLD_S, standing as standingAround } from "./standing";
import { EXPRESSIONS } from "./reactions";
import { handPose } from "./hands";
import { stance } from "./stance";

/** Pairs of humanoid bones that form the hit-map capsules, with a radius in meters at the model's natural scale. */
const BODY_PAIRS: Array<[VRMHumanBoneName, VRMHumanBoneName, number]> = [
  ["hips", "spine", 0.16],
  ["spine", "chest", 0.16],
  ["chest", "neck", 0.15],
  ["leftUpperArm", "leftLowerArm", 0.055],
  ["leftLowerArm", "leftHand", 0.05],
  ["rightUpperArm", "rightLowerArm", 0.055],
  ["rightLowerArm", "rightHand", 0.05],
  ["leftUpperLeg", "leftLowerLeg", 0.085],
  ["leftLowerLeg", "leftFoot", 0.07],
  ["rightUpperLeg", "rightLowerLeg", 0.085],
  ["rightLowerLeg", "rightFoot", 0.07],
];

/** How far the upper arms drop from the T-pose, in radians (about 76 degrees), so the hands rest by her sides. */
const ARM_DROP = 1.33;
/** A straight arm looks stiff: the elbows bend a little, bringing the hands slightly forward (radians). */
const ELBOW_EASE = 0.22;
/** Walking: how far the arms swing, how much more the elbows bend, and how far the shoulders turn against the hips. */
const ARM_SWING = 0.35;
const WALK_ELBOW = 0.3;
const WALK_SHOULDERS = 1.9;
/** Picked up: arms lifted off her sides, legs bent and paddling (radians). */
const HELD = { arm: 0.6, elbow: 0.75, thigh: [0.55, 0.3], knee: [1.05, 0.75], foot: 0.5, paddle: 0.2 } as const;
/** Sitting on an edge: thigh forward, shin down, a little kicking (radians). */
const SIT_THIGH = 1.45;
const SIT_KNEE = 1.4;
const SIT_KICK = 0.15;
/**
 * Sitting on the floor: kneeling, knees together and her feet folded under her (radians), which keeps her hips this far
 * off the floor (m). The knees bend early on the way down, or her feet would go through the floor.
 */
const KNEEL = { thigh: 1.22, knee: 2.77, foot: 1.3, together: 0.13, lift: 0.13, early: 0.7 } as const;
const SIDEWAYS = new THREE.Vector3(1, 0, 0);
/** Stretching: hands by her shoulders, and hands together above her head with the shoulders lifted. Left arm. */
const GATHER: Arm = { upper: [0.082, -0.189, -1.191], lower: [0.12, -2.4, 0] };
const REACH: Arm = { upper: [-0.67, -0.488, 0.736], lower: [-0.906, -1.05, 0] };
const REACH_SHOULDERS = 0.3;
/** Hip to ankle on a character of standard height, for keeping the feet still in a weight shift. */
const LEG_LENGTH_M = 0.8;
/** Dancing, how far a lifted heel bends the leg (radians). */
const DANCE_HEEL = 0.3;
/** A wave: how far above level the upper arm goes, how much the elbow bends, and how far the forearm swings. */
const WAVE_LIFT = 0.15;
const WAVE_BEND = 1.25;
const WAVE_SWING = 0.4;
const WAVE_PALM = 1.35;
/** Asleep: the spine and head fold forward (radians). */
const SLUMP_SPINE = 0.3;
const SLUMP_HEAD = 0.5;
/** How far her shoulders rise as she breathes in (radians). */
const BREATH_SHOULDERS = 0.028;
const MAX_PHYSICS_STEP_S = 1 / 30;
const MAX_PHYSICS_ELAPSED_S = 0.1;

/** The bones the code pose sets afresh every frame. */
const POSED_BONES: VRMHumanBoneName[] = [
  "head",
  "neck",
  "hips",
  "leftFoot",
  "rightFoot",
  "spine",
  "chest",
  "leftShoulder",
  "rightShoulder",
  "leftUpperArm",
  "rightUpperArm",
  "leftLowerArm",
  "rightLowerArm",
  "leftUpperLeg",
  "rightUpperLeg",
  "leftLowerLeg",
  "rightLowerLeg",
  ...handPose("left", 1, 0).map((h) => h.bone),
  ...handPose("right", 1, 0).map((h) => h.bone),
];
const POSED: ReadonlySet<string> = new Set(POSED_BONES);

/** A loaded clip, ready to sample: one reader per bone it moves. */
interface BoneClip {
  seconds: number;
  turns: { node: THREE.Object3D; name: string; at: THREE.Interpolant }[];
  hips: { node: THREE.Object3D; at: THREE.Interpolant } | null;
  /** Worked out for knocking clips only. */
  knocks: Knocks | null;
}

/** How finely a knocking clip is searched for its hits. */
const KNOCK_STEP_S = 1 / 60;
/** A clip longer than this is not searched to its end. */
const KNOCK_SEARCH_S = 30;

export class VrmCharacter implements Character {
  private readonly clips = new Map<ClipSlot, BoneClip[]>();
  readonly root = new THREE.Group();
  readonly label: string;
  private readonly flow = new Flow();
  /** How much of her standing around shows, and how long she has been at it (seconds). */
  private readonly handsFree = new Smoothed(1);
  private stoodFor = 0;
  /** How long she has been sitting on an edge (seconds). */
  private satFor = 0;
  private readonly lookAtTarget = new THREE.Object3D();
  private readonly scale: number;
  /** Where the hips sit when standing, so the walk bob can be added to it. */
  private readonly hipsRest: { x: number; y: number } | null;
  readonly seatOffsetM: number;
  /**
   * The pose numbers below are written for VRM 1.0. A 0.x model faces the other way inside, so its bones read
   * rotations about x and z mirrored (arms would go up instead of down). This is -1 for 0.x, 1 otherwise.
   */
  private readonly mirror: 1 | -1;
  /** Her measured outline, or null for a model too simple to measure. */
  private readonly shape: BodyShape | null;

  private constructor(private readonly vrm: VRM, label: string) {
    this.label = label;
    this.mirror = (vrm.meta as { metaVersion?: string }).metaVersion === "0" ? -1 : 1;
    this.root.add(vrm.scene);
    this.root.add(this.lookAtTarget);
    if (vrm.lookAt) vrm.lookAt.target = this.lookAtTarget;

    // Normalize to the standard height so hit-map sizes and screen placement behave the same for any model.
    const box = new THREE.Box3().setFromObject(vrm.scene);
    const height = box.getSize(new THREE.Vector3()).y;
    this.scale = height > 0 ? TARGET_HEIGHT_M / height : 1;
    this.root.scale.setScalar(this.scale);
    // Stand on y = 0.
    vrm.scene.position.y -= box.min.y;
    const hips = vrm.humanoid.getNormalizedBoneNode("hips");
    this.hipsRest = hips ? { x: hips.position.x, y: hips.position.y } : null;
    // How high the pelvis is above the feet when standing (the root is at the origin here), less a little so she
    // sits on the edge rather than with the hip joint on it.
    this.root.updateMatrixWorld(true);
    this.shape = measureBody(vrm, this.root);
    fitHair(vrm, this.shape);
    this.seatOffsetM = hips ? Math.max(0, hips.getWorldPosition(new THREE.Vector3()).y - 0.05) : TARGET_HEIGHT_M * 0.5;
  }

  /** Parses a .vrm file (VRM 0.x or 1.0). Throws if the file is not a valid VRM. */
  static async fromBuffer(buffer: ArrayBuffer): Promise<VrmCharacter> {
    const loader = new GLTFLoader();
    loader.register((parser) => new VRMLoaderPlugin(parser));
    const gltf = await loader.parseAsync(buffer, "");
    const vrm = gltf.userData["vrm"] as VRM | undefined;
    if (!vrm) throw new Error("file loaded but contains no VRM data");

    VRMUtils.removeUnnecessaryVertices(gltf.scene);
    VRMUtils.combineSkeletons(gltf.scene);
    VRMUtils.rotateVRM0(vrm); // VRM 0.x faces the other way; this makes both versions face the camera
    for (const object of vrm.scene.children) object.traverse((o) => (o.frustumCulled = false));

    const meta = vrm.meta as { name?: string; metaVersion?: string };
    const name = meta.name ?? "unnamed model";
    return new VrmCharacter(vrm, `VRM ${meta.metaVersion ?? "?"}: ${name}`);
  }

  clipCount(slot: ClipSlot): number {
    return this.clips.get(slot)?.length ?? 0;
  }

  clipSeconds(slot: ClipSlot, variant = 0): number | null {
    return this.clips.get(slot)?.[variant]?.seconds ?? null;
  }

  clipMovesHips(slot: ClipSlot, variant: number): boolean {
    return !!this.clips.get(slot)?.[variant]?.hips;
  }

  clipKnocks(variant: number): Knocks | null {
    return this.clips.get("due.knock")?.[variant]?.knocks ?? null;
  }

  /** Runs through the clip on her bones, out of sight, and watches how far forward each hand comes. */
  private findKnocks(clip: BoneClip): Knocks | null {
    const { humanoid } = this.vrm;
    const before = humanoid.getNormalizedPose();
    humanoid.resetNormalizedPose();
    const spot = new THREE.Vector3();
    const count = Math.ceil(Math.min(clip.seconds, KNOCK_SEARCH_S) / KNOCK_STEP_S) + 1;
    const forward = { left: [] as number[], right: [] as number[] };
    for (let i = 0; i < count; i++) {
      const time = Math.min(i * KNOCK_STEP_S, clip.seconds);
      for (const { node, at } of clip.turns) node.quaternion.fromArray(at.evaluate(time) as unknown as number[]);
      for (const hand of ["left", "right"] as const) {
        // `fistPosition` is in the world; in her own space forward is z, whichever way she is turned.
        forward[hand].push(this.root.worldToLocal(this.fistPosition(spot, hand)).z * this.scale);
      }
    }
    humanoid.resetNormalizedPose();
    humanoid.setNormalizedPose(before);
    const reach = (hand: "left" | "right"): number => Math.max(...forward[hand]);
    const hand = reach("left") > reach("right") ? "left" : "right";
    const times = knocksIn(forward[hand], KNOCK_STEP_S);
    return times.length > 0 ? { times, hand } : null;
  }

  clearClips(): void {
    // Bones only a clip moved go back to rest first, because nothing else would put them back.
    this.resetUnposed();
    this.clips.clear();
  }

  async addClip(slot: ClipSlot, buffer: ArrayBuffer): Promise<number> {
    const loader = new GLTFLoader();
    loader.register((parser) => new VRMAnimationLoaderPlugin(parser));
    const gltf = await loader.parseAsync(buffer, "");
    const animation = (gltf.userData["vrmAnimations"] as VRMAnimation[] | undefined)?.[0];
    if (!animation) throw new Error("not a VRM animation (.vrma) file");
    // The library wants to find this on the model before it builds a clip.
    if (this.vrm.lookAt && !this.vrm.scene.getObjectByName("lookAtProxy")) {
      const proxy = new VRMLookAtQuaternionProxy(this.vrm.lookAt);
      proxy.name = "lookAtProxy";
      this.vrm.scene.add(proxy);
    }
    // This fits the clip to the model: hip movement scaled to her size, and mirrored for a 0.x model.
    const clip = createVRMAnimationClip(animation, this.vrm);

    const names = new Map<string, string>();
    for (const name of Object.values(VRMHumanBoneName)) {
      const node = this.vrm.humanoid.getNormalizedBoneNode(name);
      if (node) names.set(node.name, name);
    }
    const bones: BoneClip = { seconds: clip.duration, turns: [], hips: null, knocks: null };
    for (const track of clip.tracks) {
      const [nodeName, property] = [track.name.slice(0, track.name.lastIndexOf(".")), track.name.slice(track.name.lastIndexOf(".") + 1)];
      const name = names.get(nodeName);
      const node = name ? this.vrm.humanoid.getNormalizedBoneNode(name as VRMHumanBoneName) : null;
      if (!name || !node) continue; // expressions and eye direction are not taken from clips
      // `createInterpolant` is how three.js reads a track at a time; its type definitions leave it out.
      const at = (track as unknown as { createInterpolant(): THREE.Interpolant }).createInterpolant();
      if (property === "quaternion") bones.turns.push({ node, name, at });
      else if (property === "position" && name === "hips") bones.hips = { node, at };
    }
    if (bones.turns.length === 0) throw new Error("the clip moves none of her bones");
    if (slot === "due.knock") bones.knocks = this.findKnocks(bones);
    const clips = this.clips.get(slot) ?? [];
    this.clips.set(slot, clips);
    return clips.push(bones) - 1;
  }

  /** Blends the clips over the pose just made. Bones a clip does not mention are left as they are. */
  private applyClips({ clips: layers, gaze, idle, emote, slump }: CharacterInput): void {
    // Sitting on a window is one clip that goes on and on. What she does meanwhile is added to it.
    const chest = !!this.vrm.humanoid.getNormalizedBoneNode("chest");
    const extra: Partial<Record<VRMHumanBoneName, [number, number, number]>> = {
      head: [(emote.headPitch + idle.headPitch) * 0.7 + SLUMP_HEAD * slump, (emote.headYaw + idle.headYaw) * 0.7, idle.headRoll * 0.7],
      neck: [(emote.headPitch + idle.headPitch) * 0.3, (emote.headYaw + idle.headYaw) * 0.3, idle.headRoll * 0.4],
      spine: [SLUMP_SPINE * slump + (chest ? 0 : idle.chestPitch), 0, idle.spineRoll],
      chest: [idle.chestPitch, 0, 0],
      leftUpperArm: [0, 0, idle.armRaise],
      rightUpperArm: [0, 0, -idle.armRaise],
    };
    const turn = new THREE.Quaternion();
    const look = new THREE.Quaternion();
    const spot = new THREE.Vector3();
    for (const layer of layers) {
      const clip = this.clips.get(layer.slot)?.[layer.variant];
      if (!clip) continue;
      const time = LOOPING.has(layer.slot) && clip.seconds > 0 ? layer.time % clip.seconds : Math.min(layer.time, clip.seconds);
      for (const { node, name, at } of clip.turns) {
        turn.fromArray(at.evaluate(time) as unknown as number[]);
        // She keeps watching the pointer: her share of the turn is added to what the clip does with her head.
        const share = name === "head" ? 0.35 : name === "neck" ? 0.15 : 0;
        if (share) turn.multiply(look.setFromEuler(new THREE.Euler(this.mirror * gaze.pitch * share, gaze.yaw * share, 0)));
        const more = layer.slot === "sit.edge" ? extra[name as VRMHumanBoneName] : undefined;
        if (more) {
          look.setFromEuler(new THREE.Euler(this.mirror * more[0], more[1], this.mirror * more[2]));
          // An arm goes up sideways from her body, whichever way the clip has turned it.
          if (name.endsWith("Arm")) turn.premultiply(look);
          else turn.multiply(look);
        }
        // Stretching has her arms to itself: the clip lets go of them for as long as it lasts.
        const own = layer.slot === "sit.edge" && name.endsWith("Arm") ? 1 - Math.max(idle.gather, idle.reach) : 1;
        node.quaternion.slerp(turn, layer.weight * own);
      }
      // Sitting and dangling are placed by the Stage, so a clip's hip height would move her twice.
      if (clip.hips && layer.slot !== "sit.edge" && layer.slot !== "held.dangle") {
        clip.hips.node.position.lerp(spot.fromArray(clip.hips.at.evaluate(time) as unknown as number[]), layer.weight);
      }
    }
  }

  get changing(): boolean {
    const during = (time: number, hold: number, change: number): boolean => time > hold && time % hold < change;
    return this.satFor > 0 ? during(this.satFor, SEAT_HOLD_S, SEAT_CHANGE_S) : this.handsFree.value > 0.5 && during(this.stoodFor, STAND_HOLD_S, STAND_CHANGE_S);
  }

  headPosition(target: THREE.Vector3): THREE.Vector3 {
    const head = this.vrm.humanoid.getNormalizedBoneNode("head");
    this.root.updateMatrixWorld(true);
    return head ? head.getWorldPosition(target) : target.set(0, TARGET_HEIGHT_M * 0.9, 0);
  }

  fistPosition(target: THREE.Vector3, side: "left" | "right" = "right"): THREE.Vector3 {
    this.root.updateMatrixWorld(true);
    const { humanoid } = this.vrm;
    const hand = humanoid.getNormalizedBoneNode(`${side}MiddleProximal`) ?? humanoid.getNormalizedBoneNode(`${side}Hand`);
    return hand ? hand.getWorldPosition(target) : this.headPosition(target);
  }

  update(input: CharacterInput): void {
    const { humanoid, expressionManager } = this.vrm;
    // Head and neck share the turn; the model's own look-at handles the eyes.
    const head = humanoid.getNormalizedBoneNode("head");
    const neck = humanoid.getNormalizedBoneNode("neck");
    const { emote, slump, idle } = input;
    const standing = Math.max(0, 1 - input.walk.blend - input.sit - input.floorSit - slump);
    const held = input.held ?? 0;
    const pose = stance(input.time, standing * (1 - held));
    if (head) {
      head.rotation.set(
        input.gaze.pitch * 0.35 + emote.headPitch * 0.7 + SLUMP_HEAD * slump + idle.headPitch * 0.7,
        input.gaze.yaw * 0.35 + emote.headYaw * 0.7 + idle.headYaw * 0.7,
        idle.headRoll * 0.7 + pose.headRoll,
      );
    }
    if (neck) {
      neck.rotation.set(
        input.gaze.pitch * 0.15 + (emote.headPitch + idle.headPitch) * 0.3,
        input.gaze.yaw * 0.15 + (emote.headYaw + idle.headYaw) * 0.3,
        idle.headRoll * 0.4,
      );
    }

    // Rest pose: arms down at the sides instead of the T-pose the file is saved in (animations replace this).
    const leftArm = humanoid.getNormalizedBoneNode("leftUpperArm");
    const rightArm = humanoid.getNormalizedBoneNode("rightUpperArm");
    // All three angles, or what sitting, holding or knocking did to an arm would still be in it afterwards.
    leftArm?.rotation.set(0, 0, -ARM_DROP + idle.armRaise);
    rightArm?.rotation.set(0, 0, ARM_DROP - idle.armRaise - emote.wave * (ARM_DROP + WAVE_LIFT));

    this.applyWalk(input.walk.blend, input.walk.phase, input.sit, input.floorSit, input.time, idle.kick);

    // A wave: the right arm is up (above), and the forearm swings from the elbow.
    const forearm = humanoid.getNormalizedBoneNode("rightLowerArm");
    if (forearm) {
      forearm.rotation.set(0, (ELBOW_EASE + WALK_ELBOW * input.walk.blend) * (1 - emote.wave), emote.wave * (-WAVE_BEND + WAVE_SWING * emote.swing));
    }
    const otherForearm = humanoid.getNormalizedBoneNode("leftLowerArm");
    if (otherForearm) otherForearm.rotation.set(0, -ELBOW_EASE - WALK_ELBOW * input.walk.blend, 0);

    // Hands: the waving one opens out.
    for (const hand of [...handPose("left", 1, input.time), ...handPose("right", 1 - emote.wave, input.time)]) {
      humanoid.getNormalizedBoneNode(hand.bone)?.rotation.set(0, hand.y, hand.z);
    }

    // Waving, her palm faces you.
    const waving = humanoid.getNormalizedBoneNode("rightHand");
    if (waving) waving.rotation.x = -WAVE_PALM * emote.wave;

    // A weight shift: the hips move sideways and the legs lean back the other way, so the feet stay where they are.
    const hips = humanoid.getNormalizedBoneNode("hips");
    if (hips && this.hipsRest) {
      // A 0.x model is turned round inside, so sideways is mirrored too.
      hips.position.x = this.hipsRest.x + (this.mirror * (idle.hipsShift + pose.shift)) / this.scale;
    }
    const lean = -(idle.hipsShift + pose.shift) / LEG_LENGTH_M;
    // The legs hang from the hips, so they undo the hips' tilt to stay under her.
    for (const side of ["left", "right"] as const) {
      const leg = humanoid.getNormalizedBoneNode(`${side}UpperLeg`);
      const knee = humanoid.getNormalizedBoneNode(`${side}LowerLeg`);
      const foot = humanoid.getNormalizedBoneNode(`${side}Foot`);
      const bend = pose.bend[side];
      if (leg) {
        // Sitting and walking turn it too, and that must not stay in it.
        leg.rotation.y = 0;
        leg.rotation.z = lean - pose.hipRoll;
        leg.rotation.x -= bend;
      }
      if (knee) knee.rotation.x += 2 * bend;
      if (foot) foot.rotation.set(-bend, 0, -lean);
    }
    const step = input.walk.blend * Math.max(0, 1 - input.sit - input.floorSit);
    const walk = gait(input.walk.phase);
    if (step > 0) this.applyGait(walk, step);
    if (held > 0) this.applyHeld(held, input.time);
    if (input.floorSit > 0) {
      const down = Math.min(1, input.floorSit);
      const bend = down ** KNEEL.early;
      for (const [side, m] of [["left", 1], ["right", -1]] as const) {
        const [thigh, shin, foot] = (["UpperLeg", "LowerLeg", "Foot"] as const).map((part) => humanoid.getNormalizedBoneNode(`${side}${part}`));
        if (thigh) {
          thigh.rotation.x -= KNEEL.thigh * bend;
          thigh.rotation.y -= m * KNEEL.together * bend;
        }
        if (shin) shin.rotation.x += KNEEL.knee * bend;
        if (foot) foot.rotation.x += KNEEL.foot * bend;
      }
      if (hips) hips.position.y += (KNEEL.lift * down) / this.scale;
    }

    // The clock stands still while she sleeps, and starts again each time she sits down.
    this.satFor = input.sit > 0 ? this.satFor + input.dt * (1 - slump) : 0;
    const seat = input.sit > 0 ? sitting(this.satFor) : null;
    if (seat) this.applySeatedLegs(seat, input.sit, input.time, idle.kick);
    if (hips) {
      hips.rotation.set(0, 0, pose.hipRoll);
      // `applyWalk` set the height afresh above, so this does not add up.
      hips.position.y -= pose.drop / this.scale;
    }

    // Breathing: a slight chest lift. Asleep, the whole spine folds forward as well.
    const spine = humanoid.getNormalizedBoneNode("spine");
    if (spine) spine.rotation.set(SLUMP_SPINE * slump, 0, idle.spineRoll + pose.spineRoll);
    const chest = humanoid.getNormalizedBoneNode("chest") ?? spine;
    if (chest) chest.rotation.x = -input.breath * 0.015 + idle.chestPitch + (chest === spine ? SLUMP_SPINE * slump : 0);
    // Walking, her shoulders turn against her hips and stay level, and her head keeps facing where she goes.
    if (spine) {
      spine.rotation.y -= walk.turn * WALK_SHOULDERS * step;
      spine.rotation.z -= walk.tilt * 1.3 * step;
    }
    if (head) {
      head.rotation.y += walk.turn * (WALK_SHOULDERS - 1) * step;
      head.rotation.z += walk.tilt * 0.3 * step;
    }

    // Standing around, she does something with her hands. Not while she dances, walks or holds something.
    const idleHands = standing > 0.99 && !input.dance && !input.hold && !input.knock && !held;
    const aroundNow = this.handsFree.step(idleHands ? 1 : 0, input.dt, 5);
    this.stoodFor += input.dt * aroundNow;
    const around = standingAround(this.stoodFor);
    if (chest) chest.rotation.x += emote.lean + around.lean * aroundNow;
    if (head) head.rotation.z += around.tilt * aroundNow;
    // Her hands go where she rests them, unless they are busy.
    const free = 1 - Math.min(1, idle.armRaise * 1.5);
    const freeRight = Math.min(free, 1 - emote.wave);
    if (input.floorSit > 0) this.restArms([ARMS.thighs.left, ARMS.thighs.right], input.floorSit * free, input.floorSit * freeRight);
    if (seat) {
      const { lean, roll, turn, tilt } = seat.body;
      const upright = input.sit * (1 - slump);
      if (spine) spine.rotation.z += roll * upright;
      if (chest) chest.rotation.x += lean * upright;
      if (head) head.rotation.set(head.rotation.x + seat.look * upright, head.rotation.y - turn * 0.8 * upright, head.rotation.z + (tilt - roll * 0.5) * upright);
      if (spine) spine.rotation.y += turn * upright;
      this.restArms([seat.arms.left, seat.arms.right], input.sit * free, input.sit * freeRight);
    }
    for (const hand of around.hands) this.applyArms(ARMS[hand.arms], hand.left * aroundNow * free, hand.right * aroundNow * freeRight);
    for (const [side, m, f] of [["left", 1, free], ["right", -1, freeRight]] as const) {
      const upper = humanoid.getNormalizedBoneNode(`${side}UpperArm`);
      if (upper) upper.rotation.z += m * around.clear * aroundNow * f;
    }
    if (emote.arms) {
      // In front of her and behind her there is no room for her hands while she sits.
      const room = emote.arms === "front" || emote.arms === "back" ? 1 - Math.min(1, input.sit + input.floorSit) : 1;
      this.applyArms(ARMS[emote.arms], emote.armsWeight * room, emote.armsWeight * room);
    }
    this.applyArms(ARMS.mouth, idle.cover, idle.cover);
    this.applyArms({ left: GATHER, right: GATHER }, idle.gather, idle.gather);
    this.applyArms({ left: REACH, right: REACH }, idle.reach, idle.reach);
    if (input.dance) this.applyDance(input.dance);
    this.applyFlow(input, (seat ? seat.body.shrug * input.sit * free : 0) + emote.shrug + idle.shrug + around.shrug * aroundNow);
    // These two must be exactly where the picture and the glass are, so they come after.
    if (input.hold) this.applyHold(input.hold.weight, input.hold.gap);
    if (input.knock) this.applyKnock(input.knock);
    if (this.mirror === -1) this.mirrorPose();
    // Every bone is set from the code pose first, so a clip that ends or fades leaves nothing behind.
    this.resetUnposed();
    this.applyClips(input);
    if (this.shape) clearArms(this.shape, this.root, input.dt);

    this.lookAtTarget.position.copy(input.lookTarget);
    this.root.worldToLocal(this.lookAtTarget.position);
    expressionManager?.setValue("blink", input.blink);
    expressionManager?.setValue("aa", input.mouth);
    const faces = emote.faces ?? {};
    // The other faces make room, or a smile over a scowl would look like neither.
    const room = 1 - Math.min(1, Object.values(faces).reduce((sum, weight) => sum + weight, 0));
    for (const name of EXPRESSIONS) {
      // VRM 0.x has no standard "surprised" face; models that have one carry it as a custom "Surprised".
      const custom = name.charAt(0).toUpperCase() + name.slice(1);
      const own = expressionManager?.getExpression?.(custom) ? custom : name;
      const reacting = name === emote.expression ? emote.weight : 0;
      // An idle smile shows only as far as no reaction is using the face.
      const smile = name === "relaxed" && !emote.expression ? idle.smile : 0;
      expressionManager?.setValue(own, (reacting + smile) * room + (faces[name] ?? 0));
    }

    // Advance physics in small steps. One long step (a slow render tier, a stalled frame) makes spring bones
    // overshoot wildly, and a huge one can fling the hair.
    const elapsed = Math.min(input.dt, MAX_PHYSICS_ELAPSED_S);
    const steps = Math.max(1, Math.ceil(elapsed / MAX_PHYSICS_STEP_S));
    for (let i = 0; i < steps; i++) this.vrm.update(elapsed / steps);
  }

  /** Lets each part of her upper body arrive in its own time. */
  private applyFlow({ dt, gaze, emote, idle, breath, walk }: CharacterInput, shrug: number): void {
    const bone = (name: VRMHumanBoneName) => this.vrm.humanoid.getNormalizedBoneNode(name);
    for (const part of ["spine", "chest", "leftUpperArm", "rightUpperArm", "leftLowerArm", "rightLowerArm"] as const) {
      const node = bone(part);
      if (!node) continue;
      const turn = { x: node.rotation.x, y: node.rotation.y, z: node.rotation.z };
      this.flow.follow(part, turn, dt);
      node.rotation.set(turn.x, turn.y, turn.z);
    }
    for (const side of ["left", "right"] as const) {
      const hand = bone(`${side}Hand`);
      const trail = this.flow.trail(side);
      // Turned about the forearm's own axes, whichever way the palm faces.
      hand?.quaternion.premultiply(new THREE.Quaternion().setFromEuler(new THREE.Euler(0, trail.y, trail.z)));
      bone(`${side}Shoulder`)?.rotation.set(0, 0, (side === "left" ? 1 : -1) * (BREATH_SHOULDERS * breath + REACH_SHOULDERS * idle.reach + shrug));
    }
    // Looking to the side, her head goes first and her body joins in. Walking, it faces where she goes.
    const [spine, chest, head] = [bone("spine"), bone("chest"), bone("head")];
    const body = this.flow.body((gaze.yaw * 0.5 + emote.headYaw + idle.headYaw) * (1 - walk.blend), dt);
    if (spine) spine.rotation.y += chest ? body * 0.4 : body;
    if (chest) chest.rotation.y = body * 0.6;
    if (head) head.rotation.y -= body;
  }

  /** Her legs over the edge, on top of what `applyWalk` made of them. */
  private applySeatedLegs({ legs, lag }: Sitting, weight: number, time: number, more: number): void {
    for (const side of ["left", "right"] as const) {
      const { thigh, knee, foot, swing } = legs[side];
      const kick = Math.sin(time * 1.8 + (side === "right" ? lag : 0)) * SIT_KICK * swing * (1 + more);
      for (const [part, [x, y, z]] of [["UpperLeg", thigh], ["LowerLeg", [knee + kick, 0, 0]], ["Foot", [foot[0] - kick * 0.4, foot[1], foot[2]]]] as const) {
        const { rotation } = this.vrm.humanoid.getNormalizedBoneNode(`${side}${part}`) ?? {};
        rotation?.set(rotation.x + (x - rotation.x) * weight, rotation.y + (y - rotation.y) * weight, rotation.z + (z - rotation.z) * weight);
      }
    }
  }

  /** Puts her hands down where she rests them, each by its own amount. */
  private restArms(arms: readonly [Arm, Arm], left: number, right: number): void {
    const [spine, chest] = [this.vrm.humanoid.getNormalizedBoneNode("spine"), this.vrm.humanoid.getNormalizedBoneNode("chest")];
    const lean = (spine?.rotation.x ?? 0) + (chest && chest !== spine ? chest.rotation.x : 0);
    const back = new THREE.Quaternion();
    for (const [side, m, weight, arm] of [["left", 1, left, arms[0]], ["right", -1, right, arms[1]]] as const) {
      for (const [part, goal] of [["UpperArm", arm.upper], ["LowerArm", arm.lower], ["Hand", arm.hand]] as const) {
        const bone = this.vrm.humanoid.getNormalizedBoneNode(`${side}${part}`);
        if (!bone || !goal) continue;
        const [x, y, z] = goal;
        bone.rotation.x += (x - bone.rotation.x) * weight;
        bone.rotation.y += (m * y - bone.rotation.y) * weight;
        bone.rotation.z += (m * z - bone.rotation.z) * weight;
        // Leaning forward would press her hands into her legs, so the arms turn back by as much as she leans.
        if (part === "UpperArm") bone.quaternion.premultiply(back.setFromAxisAngle(SIDEWAYS, -lean * weight));
      }
    }
  }

  /** Brings her arms to a pose, each by its own amount. An arm the pose says nothing about stays as it is. */
  private applyArms(pose: ArmPose, left: number, right: number): void {
    for (const [side, m, weight, arm] of [["left", 1, left, pose.left], ["right", -1, right, pose.right]] as const) {
      if (!arm || weight <= 0) continue;
      for (const [part, goal] of [["UpperArm", arm.upper], ["LowerArm", arm.lower], ["Hand", arm.hand]] as const) {
        const rotation = this.vrm.humanoid.getNormalizedBoneNode(`${side}${part}`)?.rotation;
        if (!rotation || !goal) continue;
        const [x, y, z] = goal;
        rotation.set(rotation.x + (x - rotation.x) * weight, rotation.y + (m * y - rotation.y) * weight, rotation.z + (m * z - rotation.z) * weight);
      }
    }
  }

  /** Her hips and legs in a walk. Her legs hang from her hips, so they take back what the hips do. */
  private applyGait(walk: Gait, weight: number): void {
    const bone = (name: VRMHumanBoneName) => this.vrm.humanoid.getNormalizedBoneNode(name);
    const hips = bone("hips");
    if (hips) {
      hips.rotation.y += walk.turn * weight;
      hips.rotation.z += walk.tilt * weight;
      hips.position.y -= (walk.drop * weight) / this.scale;
    }
    for (const [side, m] of [["left", 1], ["right", -1]] as const) {
      const { thigh, knee, foot, inward } = walk[side];
      const [upper, lower, ankle] = [bone(`${side}UpperLeg`), bone(`${side}LowerLeg`), bone(`${side}Foot`)];
      if (upper) {
        upper.rotation.x += thigh * weight;
        upper.rotation.y -= walk.turn * weight;
        upper.rotation.z -= (walk.tilt + m * inward) * weight;
      }
      if (lower) lower.rotation.x += knee * weight;
      if (ankle) {
        ankle.rotation.x += foot * weight;
        ankle.rotation.z += m * inward * weight;
      }
    }
  }

  /** Picked up: nothing under her feet, so they paddle, and her arms come off her sides. */
  private applyHeld(weight: number, time: number): void {
    const bone = (name: VRMHumanBoneName) => this.vrm.humanoid.getNormalizedBoneNode(name);
    for (const [i, side, m] of [[0, "left", 1], [1, "right", -1]] as const) {
      const paddle = Math.sin(time * 4.2 + i * Math.PI) * HELD.paddle;
      const [thigh, shin, foot, upper, lower] = (["UpperLeg", "LowerLeg", "Foot", "UpperArm", "LowerArm"] as const).map((part) => bone(`${side}${part}`));
      if (thigh) thigh.rotation.x -= (HELD.thigh[i]! + paddle) * weight;
      if (shin) shin.rotation.x += (HELD.knee[i]! + paddle * 1.5) * weight;
      if (foot) foot.rotation.x += HELD.foot * weight;
      if (upper) upper.rotation.z += m * (HELD.arm + paddle * 0.3) * weight;
      if (lower) lower.rotation.y -= m * HELD.elbow * weight;
    }
  }

  /** Adds dancing to the pose made so far: bent knees with the feet staying put, and arms. */
  private applyDance(dance: DanceLimbs): void {
    const bone = (name: VRMHumanBoneName) => this.vrm.humanoid.getNormalizedBoneNode(name);
    this.applyArms(ARMS.palms, dance.leftPaw, dance.rightPaw);
    for (const [side, m, arm, elbow, heel] of [
      ["left", 1, dance.leftArm, dance.leftElbow, dance.leftHeel],
      ["right", -1, dance.rightArm, dance.rightElbow, dance.rightHeel],
    ] as const) {
      const [thigh, shin, foot] = [bone(`${side}UpperLeg`), bone(`${side}LowerLeg`), bone(`${side}Foot`)];
      // Up on her toes on one side: the knee comes forward and the ball of the foot stays where it is.
      if (thigh) thigh.rotation.x -= dance.knees + DANCE_HEEL * heel;
      if (shin) shin.rotation.x += 2 * (dance.knees + DANCE_HEEL * heel);
      if (foot) foot.rotation.x -= dance.knees - DANCE_HEEL * 0.8 * heel;
      const [upper, lower] = [bone(`${side}UpperArm`), bone(`${side}LowerArm`)];
      if (upper) upper.rotation.z += m * arm;
      if (lower) lower.rotation.y -= m * elbow;
    }
    const hips = bone("hips");
    if (hips) hips.position.y -= (LEG_LENGTH_M * (1 - Math.cos(dance.knees))) / this.scale;
  }

  /** Returns the bones only clips move to rest. Without this they would stay where the last clip left them. */
  private resetUnposed(): void {
    for (const clip of [...this.clips.values()].flat()) {
      for (const { node, name } of clip.turns) if (!POSED.has(name)) node.quaternion.identity();
      if (clip.hips && this.hipsRest) clip.hips.node.position.z = 0;
    }
  }

  /** Flips x and z on every bone `update` poses. All of them are set afresh each frame, so this never adds up. */
  private applyHold(weight: number, gap: number): void {
    for (const [side, m] of [["left", 1], ["right", -1]] as const) {
      const bend = (part: "UpperArm" | "LowerArm" | "Hand", y: number, z: number) => {
        const bone = this.vrm.humanoid.getNormalizedBoneNode(`${side}${part}`);
        if (!bone) return;
        bone.rotation.x *= 1 - weight;
        bone.rotation.y += (y - bone.rotation.y) * weight;
        bone.rotation.z += (z - bone.rotation.z) * weight;
      };
      bend("UpperArm", -m * (0.55 + 0.4 * gap), -m * 1.12);
      bend("LowerArm", -m * (1.25 + 0.55 * gap), 0);
      bend("Hand", 0, 0);
    }
  }

  /** Her right fist beside her face, as if against the glass. */
  private applyKnock(weight: number): void {
    const bend = (name: string, x: number, y: number, z: number): void => {
      const bone = this.vrm.humanoid.getNormalizedBoneNode(name as VRMHumanBoneName);
      if (!bone) return;
      bone.rotation.x += (x - bone.rotation.x) * weight;
      bone.rotation.y += (y - bone.rotation.y) * weight;
      bone.rotation.z += (z - bone.rotation.z) * weight;
    };
    bend("rightUpperArm", 0, 0.75, 0.62);
    bend("rightLowerArm", 0, 0.5, -2.45);
    bend("rightHand", 0, 0, 0);
    for (const finger of ["Index", "Middle", "Ring", "Little"]) {
      for (const joint of ["Proximal", "Intermediate", "Distal"]) bend(`right${finger}${joint}`, 0, 0, 1.35);
    }
  }

  private mirrorPose(): void {
    // A set, because a model without a chest must not have its spine flipped twice.
    const nodes = new Set(POSED_BONES.map((name) => this.vrm.humanoid.getNormalizedBoneNode(name)));
    for (const node of nodes) {
      if (!node) continue;
      node.rotation.x = -node.rotation.x;
      node.rotation.z = -node.rotation.z;
    }
  }

  /**
   * A simple procedural walk: thighs swing in opposition, knees bend as each leg passes through, arms swing against
   * the legs, and the hips dip once per step. Normalized bones all share one rest pose, so the same numbers work for
   * every model. Real animation clips replace this later (Slice 4).
   *
   * Rotation sign: on a bone that hangs down, a negative rotation about x swings it forward (toward the viewer).
   */
  private applyWalk(blend: number, phase: number, sit: number, floorSit: number, time: number, more: number): void {
    const bone = (name: VRMHumanBoneName) => this.vrm.humanoid.getNormalizedBoneNode(name);
    const sides = [
      { thigh: bone("leftUpperLeg"), knee: bone("leftLowerLeg"), upperArm: bone("leftUpperArm"), offset: 0 },
      { thigh: bone("rightUpperLeg"), knee: bone("rightLowerLeg"), upperArm: bone("rightUpperArm"), offset: Math.PI },
    ];
    for (const [i, side] of sides.entries()) {
      const kick = Math.sin(time * 1.8 + side.offset) * SIT_KICK * (1 + more);
      if (side.thigh) side.thigh.rotation.x = -SIT_THIGH * sit;
      if (side.knee) side.knee.rotation.x = (SIT_KNEE + kick) * sit;
      // Arms swing against the leg on the same side. `upperArm` rotation.z (the arm drop) is set elsewhere.
      if (side.upperArm) {
        side.upperArm.rotation.x = (i === 0 ? 1 : -1) * Math.sin(phase) * ARM_SWING * blend * Math.max(0, 1 - sit - floorSit);
      }
    }
    const hips = bone("hips");
    if (hips && this.hipsRest !== null) {
      hips.position.y = this.hipsRest.y;
    }
  }

  resetPhysics(): void {
    this.root.updateMatrixWorld(true);
    this.vrm.springBoneManager?.reset();
  }

  segments(): BodySegment[] {
    this.root.updateMatrixWorld(true);
    const scale = this.root.scale.x; // only the height normalization; world units are meters
    const result: BodySegment[] = [];
    for (const [from, to, radius] of BODY_PAIRS) {
      const a = this.vrm.humanoid.getNormalizedBoneNode(from);
      const b = this.vrm.humanoid.getNormalizedBoneNode(to);
      if (!a || !b) continue; // optional bones may be missing
      result.push({
        a: a.getWorldPosition(new THREE.Vector3()),
        b: b.getWorldPosition(new THREE.Vector3()),
        radius: radius * scale,
      });
    }
    const head = this.vrm.humanoid.getNormalizedBoneNode("head");
    if (head) {
      const base = head.getWorldPosition(new THREE.Vector3());
      const top = base.clone().add(new THREE.Vector3(0, 0.12 * scale, 0));
      result.push({ a: base, b: top, radius: 0.14 * scale });
    }
    return result;
  }

  dispose(): void {
    VRMUtils.deepDispose(this.vrm.scene);
  }
}
