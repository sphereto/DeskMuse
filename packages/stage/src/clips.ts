// Animation clips (.vrma files), by slot: which one should be playing now, and how to fade between them.
//
// A slot with no file keeps the movement made in code. No three.js here, so it is easy to test.

/** The slots a clip can fill. The native side has the same list. */
export const CLIP_SLOTS = [
  "idle.stand",
  "idle.look_around",
  "idle.shift_weight",
  "idle.stretch",
  "idle.tilt_head",
  "idle.yawn",
  "reaction.pat",
  "reaction.poke",
  "reaction.alert",
  "gesture.talk",
  "sit.edge",
  "sit.floor",
  "sleep.floor",
  "held.dangle",
  "dance",
  "due.knock",
] as const;

export type ClipSlot = (typeof CLIP_SLOTS)[number];

/** These repeat for as long as they are wanted; the others play once. */
export const LOOPING: ReadonlySet<ClipSlot> = new Set<ClipSlot>([
  "idle.stand",
  "sit.edge",
  "sit.floor",
  "sleep.floor",
  "held.dangle",
  "dance",
]);

/** On the floor the clip itself says how high her hips are, so she can sit, kneel or lie down. */
export const ON_FLOOR: ReadonlySet<ClipSlot> = new Set<ClipSlot>(["sit.floor", "sleep.floor"]);

/** A clip that should be showing. `time` is how far into a play-once clip she is; loops keep their own time. */
export interface Wanted {
  slot: ClipSlot;
  time: number;
}

/** One clip to draw this frame, with how much of it shows. */
export interface ClipLayer {
  slot: ClipSlot;
  /** Which of the slot's clips, counting from 0. */
  variant: number;
  time: number;
  weight: number;
}

/** What she is doing, as far as choosing a clip goes. */
export interface Doing {
  held: boolean;
  perched: boolean;
  /** On the floor: watching a video with the user, or asleep. */
  settled?: "sit" | "sleep" | null;
  /** She fills the screen and is knocking on it: how far into it she is, in seconds. */
  knocking?: number | null;
  /** Walking or hiding, or filling the screen: none of those has a slot. */
  otherPose: boolean;
  /** Music is playing and she is free to dance. */
  dancing: boolean;
  react: { kind: string; elapsedMs: number } | null;
  gesture: { slot: ClipSlot; time: number } | null;
  /** A reaction's clip that is longer than the reaction, playing to its end. */
  tail?: Wanted | null;
}

const REACTION_SLOTS: Record<string, ClipSlot> = {
  happy: "reaction.pat",
  notice: "reaction.poke",
  huff: "reaction.poke",
  annoyed: "reaction.poke",
  upset: "reaction.poke",
  alert: "reaction.alert",
  talk: "gesture.talk",
};

/**
 * The clip for what she is doing, or null for the code movement. Something without a file of its own gets no clip at
 * all (not the standing loop), because a playing clip would cover the code movement for it.
 */
export function wantedClip(doing: Doing, has: (slot: ClipSlot) => boolean): Wanted | null {
  const pick = (slot: ClipSlot | undefined, time = 0): Wanted | null => (slot && has(slot) ? { slot, time } : null);
  if (doing.held) return pick("held.dangle");
  if (doing.perched) return pick("sit.edge");
  if (doing.knocking != null) return pick("due.knock", doing.knocking);
  if (doing.otherPose) return null;
  if (doing.settled) return pick(doing.settled === "sleep" ? "sleep.floor" : "sit.floor");
  if (doing.react) return pick(REACTION_SLOTS[doing.react.kind], doing.react.elapsedMs / 1000);
  if (doing.tail) return doing.tail;
  // Dancing without a clip is made in code, which the standing loop would cover.
  if (doing.dancing) return pick("dance");
  if (doing.gesture) return pick(doing.gesture.slot, doing.gesture.time);
  return pick("idle.stand");
}

/** When her knuckles meet the glass in a knocking clip, and which hand does it. */
export interface Knocks {
  times: number[];
  hand: "left" | "right";
}

/** A hand has to come forward at least this far (meters), and about as far as it ever does, to count as a knock. */
const KNOCK_TRAVEL_M = 0.02;
/** Hits closer together than this (seconds) are one hit. */
const KNOCK_GAP_S = 0.09;

/**
 * Finds the knocks in how far forward a hand is, sampled every `step` seconds: the moments it stops coming forward and
 * goes back. Raising the fist also ends in such a moment, but not as far out as the glass.
 */
export function knocksIn(forward: number[], step: number): number[] {
  const glass = Math.max(...forward) - KNOCK_TRAVEL_M;
  const times: number[] = [];
  let low = forward[0] ?? 0;
  let top = { at: 0, z: -Infinity };
  forward.forEach((z, at) => {
    if (z > top.z) top = { at, z };
    // It went back far enough for the furthest point to have been a hit.
    if (top.z - z >= KNOCK_TRAVEL_M / 2) {
      const time = top.at * step;
      if (top.z >= glass && top.z - low >= KNOCK_TRAVEL_M && time - (times.at(-1) ?? -1) >= KNOCK_GAP_S) times.push(time);
      low = z;
      top = { at, z };
    }
  });
  return times;
}

/** Seconds to fade a clip in or out. */
export const FADE_S = 0.25;

/** Lets a reaction's clip finish when the reaction itself is over first. Feed it every frame. */
export class ReactionTail {
  private last: Wanted | null = null;

  /** `free`: she has nothing else to do. `seconds`: how long the clip playing now lasts. */
  update(dt: number, react: Doing["react"], free: boolean, seconds: (slot: ClipSlot) => number | null): Wanted | null {
    if (react) {
      const slot = REACTION_SLOTS[react.kind];
      this.last = slot ? { slot, time: react.elapsedMs / 1000 } : null;
      return null;
    }
    if (!this.last) return null;
    this.last.time += dt;
    const total = seconds(this.last.slot);
    // It fades over its last moments, so it blends into standing rather than stopping first.
    if (!free || total === null || this.last.time >= total - FADE_S) this.last = null;
    return this.last && { ...this.last };
  }
}

/** What the blender needs to know about the clips there are. */
export interface ClipShelf {
  count(slot: ClipSlot): number;
  seconds(slot: ClipSlot, variant: number): number | null;
}

/**
 * Cross-fades from one clip to the next, so she never snaps between poses. With several clips for a slot it picks a
 * different one each time, and moves a loop on to another after a full pass. Feed it every frame.
 */
export class ClipBlender {
  private layers: (ClipLayer & { leaving: boolean })[] = [];
  private readonly choices = new Map<ClipSlot, number>();

  constructor(
    private readonly shelf: ClipShelf,
    private readonly random: () => number = Math.random,
  ) {}

  /** The clip playing in a slot, or the one that will play next. */
  variant(slot: ClipSlot): number {
    const count = this.shelf.count(slot);
    let choice = this.choices.get(slot);
    if (choice === undefined || choice >= count) {
      choice = Math.min(Math.floor(this.random() * count), Math.max(0, count - 1));
      this.choices.set(slot, choice);
    }
    return choice;
  }

  /** Makes a particular clip the next one for its slot. */
  choose(slot: ClipSlot, variant: number): void {
    this.choices.set(slot, variant);
    for (const layer of this.layers) if (layer.slot === slot && layer.variant !== variant) layer.leaving = true;
  }

  /** The clips themselves were replaced. */
  forget(): void {
    this.layers = [];
    this.choices.clear();
  }

  private another(slot: ClipSlot): void {
    const count = this.shelf.count(slot);
    if (count < 2) return;
    this.choices.set(slot, (this.variant(slot) + 1 + Math.min(count - 2, Math.floor(this.random() * (count - 1)))) % count);
  }

  update(dt: number, wanted: Wanted | null): ClipLayer[] {
    let current = this.layers.find((l) => !l.leaving);
    if (current && current.slot !== wanted?.slot) {
      current.leaving = true;
      current = undefined;
    } else if (current && LOOPING.has(current.slot) && this.shelf.count(current.slot) > 1) {
      const seconds = this.shelf.seconds(current.slot, current.variant);
      if (seconds !== null && current.time >= Math.max(seconds, 2 * FADE_S)) {
        current.leaving = true;
        current = undefined;
        this.another(wanted!.slot);
      }
    }
    if (wanted && !current) {
      const variant = this.variant(wanted.slot);
      // Wanted again while still fading out: pick it up from where it was.
      current = this.layers.find((l) => l.slot === wanted.slot && l.variant === variant);
      if (current) current.leaving = false;
      else this.layers.push((current = { slot: wanted.slot, variant, time: 0, weight: 0, leaving: false }));
    }
    for (const layer of this.layers) {
      layer.weight = Math.min(1, Math.max(0, layer.weight + ((layer.leaving ? -1 : 1) * dt) / FADE_S));
      // Loops and clips on their way out keep running; a play-once clip follows the time it is given.
      layer.time = layer === current && !LOOPING.has(layer.slot) ? wanted!.time : layer.time + dt;
    }
    const gone = this.layers.filter((l) => l.leaving && l.weight === 0);
    this.layers = this.layers.filter((l) => !gone.includes(l));
    // A slot that has come to rest gets a different clip next time.
    for (const { slot } of gone) if (!this.layers.some((l) => l.slot === slot)) this.another(slot);
    // The newest is drawn last, on top.
    return [...this.layers]
      .sort((a, b) => Number(!a.leaving) - Number(!b.leaving))
      .map(({ slot, variant, time, weight }) => ({ slot, variant, time, weight }));
  }
}
