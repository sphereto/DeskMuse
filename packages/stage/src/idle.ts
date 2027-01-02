// What she does while nothing is happening: a slow sway all the time, and now and then a small gesture.
//
// Each gesture has a slot name ("idle.stretch" and so on). The movements here are made in code; an animation clip
// for a slot replaces that code later, and the timing below stays. No three.js here, so it is easy to test.

export type IdleSlot = "idle.look_around" | "idle.shift_weight" | "idle.stretch" | "idle.tilt_head" | "idle.yawn";

/** What she does without a clip slot, because her sitting loop (or her leaning out) goes on underneath. */
export type Move = IdleSlot | "look_down" | "hum" | "kick" | "look_in";

/** Standing, sitting on a window, or looking out from behind one. */
export type Place = "stand" | "seat" | "behind";

/** Offsets added on top of her standing pose. Angles in radians, lengths in meters. */
export interface IdlePose {
  headYaw: number;
  /** Positive is chin down. */
  headPitch: number;
  /** Head tilted toward a shoulder. */
  headRoll: number;
  /** Hips moved sideways (the legs lean the other way, so her feet stay put). */
  hipsShift: number;
  spineRoll: number;
  /** How far the arms are lifted out from her sides. */
  armRaise: number;
  /** Hands drawn in to her shoulders, 0 to 1. */
  gather: number;
  /** Hands together as high above her head as they go, 0 to 1. This wins over `gather`. */
  reach: number;
  /** Her right hand over her mouth, 0 to 1. */
  cover: number;
  /** Positive leans forward. */
  chestPitch: number;
  /** Shoulders lifted (radians). */
  shrug: number;
  /** 0 open to 1 closed. */
  eyesClosed: number;
  /** A soft smile, 0 to 1. */
  smile: number;
  /** Her mouth, 0 shut to 1 wide open. */
  mouth: number;
  /** 0: she watches the pointer as usual. 1: the gesture has her head, and the pointer is ignored. */
  attention: number;
  /** Sitting: how much further than usual her legs swing. */
  kick: number;
}

export const STILL: IdlePose = {
  headYaw: 0,
  headPitch: 0,
  headRoll: 0,
  hipsShift: 0,
  spineRoll: 0,
  armRaise: 0,
  gather: 0,
  reach: 0,
  cover: 0,
  chestPitch: 0,
  shrug: 0,
  eyesClosed: 0,
  smile: 0,
  mouth: 0,
  attention: 0,
  kick: 0,
};

export const IDLE_SECONDS: Record<IdleSlot, number> = {
  "idle.look_around": 4.5,
  "idle.shift_weight": 6,
  "idle.stretch": 5.2,
  "idle.tilt_head": 3,
  "idle.yawn": 3.6,
};

export const MOVE_SECONDS: Record<Move, number> = { ...IDLE_SECONDS, look_down: 4.5, hum: 7.5, kick: 4, look_in: 4 };

/** What she may do where. Yawning is added at night. */
const MOVES: Record<Place, readonly Move[]> = {
  stand: ["idle.look_around", "idle.shift_weight", "idle.stretch", "idle.tilt_head"],
  seat: ["look_down", "hum", "kick", "idle.stretch", "idle.look_around", "idle.tilt_head"],
  behind: ["look_in", "idle.look_around", "idle.tilt_head"],
};
/** With the pointer near she watches that instead. */
const LOOKS_AWAY: readonly Move[] = ["idle.look_around", "look_down", "look_in"];

/** Watching what is in the window she sits on. */
export const WATCHING: Partial<IdlePose> = { headPitch: 0.34, chestPitch: 0.12, smile: 0.2, attention: 0.85 };

const smooth = (t: number): number => {
  const c = Math.min(1, Math.max(0, t));
  return c * c * (3 - 2 * c);
};

/** Eases in over `attack` seconds, holds, and eases out over `release` seconds. */
const swell = (t: number, total: number, attack: number, release: number): number =>
  Math.min(smooth(t / attack), smooth((total - t) / release));

/** The pose `t` seconds into a gesture. `side` is 1 or -1, so it does not always go the same way. */
export function gesturePose(slot: Move, t: number, side: number): IdlePose {
  const total = MOVE_SECONDS[slot];
  if (t <= 0 || t >= total) return STILL;
  switch (slot) {
    case "idle.look_around": {
      // One way, hold, across to the other, hold, back.
      const turn = smooth(t / 0.8) - 2 * smooth((t - 1.8) / 1) + smooth((t - 3.6) / 0.8);
      return { ...STILL, headYaw: 0.6 * side * turn, headPitch: -0.05 * swell(t, total, 0.8, 0.8), attention: swell(t, total, 0.5, 0.7) };
    }
    case "idle.shift_weight": {
      const e = swell(t, total, 1.4, 1.6);
      return { ...STILL, hipsShift: 0.04 * side * e, spineRoll: 0.05 * side * e, headRoll: -0.05 * side * e };
    }
    case "idle.stretch": {
      // Hands in to her shoulders, a push up until they meet over her head, a long pull to one side, and then she lets go.
      const gather = swell(t, 2, 0.8, 0.4);
      const reach = swell(t - 0.65, total - 0.65, 1.15, 1.25);
      const pull = swell(t - 1.5, 2.6, 0.9, 0.9);
      // Letting go, her shoulders and head sink a little below where they started.
      const after = swell(t - 3.9, total - 3.9, 0.7, 0.6);
      return {
        ...STILL,
        gather,
        reach,
        // Her arms come down by the outside, clear of her face.
        armRaise: 1.5 * swell(t - 3.3, total - 3.3, 0.6, 1),
        chestPitch: 0.06 * gather * (1 - reach) - 0.13 * reach + 0.05 * after,
        headPitch: 0.1 * gather * (1 - reach) - 0.16 * reach + 0.08 * after,
        spineRoll: 0.24 * side * pull,
        headRoll: 0.08 * side * pull,
        hipsShift: -0.03 * side * pull,
        eyesClosed: smooth(reach * 1.5),
        smile: 0.5 * swell(t - 3.4, total - 3.4, 0.7, 0.6),
        attention: Math.max(gather, reach),
      };
    }
    case "idle.tilt_head": {
      const e = swell(t, total, 0.6, 0.8);
      return { ...STILL, headRoll: 0.3 * side * e, spineRoll: -0.04 * side * e, shrug: 0.05 * e, smile: 0.5 * e };
    }
    case "idle.yawn": {
      // Breathing in slowly with her head going back, then letting it out and sinking a little.
      const e = swell(t, total, 1.3, 1.1);
      const after = swell(t - 2.2, total - 2.2, 0.7, 0.7);
      return {
        ...STILL,
        mouth: smooth((e - 0.25) / 0.75),
        eyesClosed: smooth(e * 1.6),
        headPitch: -0.24 * e + 0.12 * after,
        headRoll: 0.08 * side * e,
        chestPitch: -0.09 * e + 0.05 * after,
        // A hand comes up just before her mouth is wide open, and goes down as she sinks.
        cover: swell(t - 0.25, total - 0.45, 0.85, 0.8),
        shrug: 0.08 * e,
        attention: e,
      };
    }
    case "look_down": {
      // Leaning forward to see what is in the window under her.
      const e = swell(t, total, 0.9, 1);
      return { ...STILL, chestPitch: 0.22 * e, headPitch: 0.5 * e, headYaw: 0.28 * side * e, attention: e };
    }
    case "hum": {
      const e = swell(t, total, 0.9, 0.9);
      const beat = Math.sin((t * Math.PI * 2) / 1.5);
      return { ...STILL, headRoll: 0.16 * beat * e, spineRoll: 0.05 * beat * e, headPitch: -0.05 * e, eyesClosed: e, smile: 0.7 * e, kick: 0.6 * e };
    }
    case "kick": {
      const e = swell(t, total, 0.8, 0.8);
      return { ...STILL, kick: 1.6 * e, chestPitch: -0.07 * e, headRoll: 0.08 * side * e, smile: 0.5 * e };
    }
    case "look_in": {
      // Toward the window she is behind.
      const e = swell(t, total, 0.7, 0.8);
      return { ...STILL, headYaw: 0.5 * side * e, headPitch: 0.1 * e, attention: e };
    }
  }
}

/** The sway that never stops while she stands, so she is never a statue. */
export function swayPose(time: number): IdlePose {
  const slow = Math.sin((time * Math.PI * 2) / 9);
  return { ...STILL, hipsShift: 0.008 * slow, spineRoll: 0.012 * slow, headRoll: 0.015 * Math.sin((time * Math.PI * 2) / 13) };
}

function mix(a: IdlePose, b: IdlePose, amount: number): IdlePose {
  const out = { ...a };
  for (const key of Object.keys(out) as (keyof IdlePose)[]) out[key] = a[key] + b[key] * amount;
  return out;
}

/** Seconds of quiet before the first gesture, and between gestures: a shortest wait plus a random extra. */
const FIRST_WAIT = [4, 4] as const;
const NEXT_WAIT = [8, 10] as const;
/** How fast everything fades when something else needs her body (per second). */
const FADE_PER_S = 4;

export interface IdleSignals {
  /** She has nothing else going on. */
  free: boolean;
  /** The pointer is near her: she should watch it rather than look around. */
  engaged: boolean;
  /** It is the middle of the night. She yawns then, and never otherwise. */
  sleepy?: boolean;
  /** Where she is. Standing, if not given. */
  place?: Place;
  /** 1 or -1: the side the window is on that she is behind. */
  inward?: number;
  /** The user is at work, or music plays: no humming. */
  quiet?: boolean;
}

/** Her face during a gesture whose moving is done by a clip: clips carry no faces. */
function faceOf(pose: IdlePose): IdlePose {
  return { ...STILL, eyesClosed: pose.eyesClosed, mouth: pose.mouth, smile: pose.smile, attention: pose.attention };
}

/** Decides when to make which gesture. Feed it every frame. */
export class IdleDirector {
  private playing: { slot: Move; place: Place; t: number; side: number; cancelled: boolean } | null = null;
  private wait: number;
  private last: Move | null = null;
  /** 0 to 1: how much of the idle movement shows. Eases to 0 when she is busy. */
  private gate = 0;
  private gestureGate = 1;
  private time = 0;
  /** Gestures that have an animation clip, and how long each clip lasts. */
  private readonly clips = new Map<IdleSlot, number>();

  constructor(private readonly random: () => number = Math.random) {
    this.wait = FIRST_WAIT[0] + random() * FIRST_WAIT[1];
  }

  /** The gesture going on, if any. */
  get current(): Move | null {
    return this.playing?.slot ?? null;
  }

  /** The gesture going on while she stands, and how far into it she is, in seconds: what a clip could play. */
  get gesture(): { slot: IdleSlot; time: number } | null {
    const now = this.playing;
    return now?.place === "stand" ? { slot: now.slot as IdleSlot, time: now.t } : null;
  }

  /** Clips of gestures are made for standing. */
  private clipOf(now: { slot: Move; place: Place }): number | undefined {
    return now.place === "stand" ? this.clips.get(now.slot as IdleSlot) : undefined;
  }

  /** A clip fills this gesture's slot (or, with null, no longer does): it sets the length and does the moving. */
  setClipSeconds(slot: IdleSlot, seconds: number | null): void {
    if (seconds === null) this.clips.delete(slot);
    else this.clips.set(slot, seconds);
  }

  update(dt: number, signals: IdleSignals): IdlePose {
    this.time += dt;
    const place = signals.place ?? "stand";
    this.gate = Math.min(1, Math.max(0, this.gate + (signals.free ? 1 : -1) * FADE_PER_S * dt));

    const playing = this.playing;
    if (playing) {
      playing.t += dt;
      // Once interrupted it does not come back, even if the interruption was short.
      if (!signals.free || (signals.engaged && LOOKS_AWAY.includes(playing.slot)) || place !== playing.place) playing.cancelled = true;
      if (playing.cancelled) this.gestureGate = Math.max(0, this.gestureGate - FADE_PER_S * dt);
      if (playing.t >= (this.clipOf(playing) ?? MOVE_SECONDS[playing.slot]) || this.gestureGate === 0) {
        this.playing = null;
        this.wait = NEXT_WAIT[0] + this.random() * NEXT_WAIT[1];
      }
    } else if (signals.free) {
      this.wait -= dt;
      if (this.wait <= 0) this.start(signals);
    }

    const sway = mix(STILL, swayPose(this.time), this.gate);
    // Seated, her hips stay where they are.
    if (place !== "stand") sway.hipsShift = 0;
    const now = this.playing;
    if (!now) return sway;
    const seconds = this.clipOf(now);
    if (seconds === undefined) return mix(sway, gesturePose(now.slot, now.t, now.side), this.gestureGate);
    // Only a yawn needs a face to be one. It is stretched or squeezed to the clip's length.
    if (now.slot !== "idle.yawn") return sway;
    return mix(sway, faceOf(gesturePose(now.slot, (now.t / seconds) * MOVE_SECONDS[now.slot], now.side)), this.gestureGate);
  }

  private start({ engaged, sleepy, quiet, inward, place = "stand" }: IdleSignals): void {
    const choices = MOVES[place].filter(
      (slot) => slot !== this.last && !(engaged && LOOKS_AWAY.includes(slot)) && !(slot === "hum" && (quiet || sleepy)),
    );
    // Behind a window with the pointer near there may be nothing but what she just did.
    if (choices.length === 0) choices.push("idle.tilt_head");
    // Every other gesture at night.
    const yawns = sleepy && this.last !== "idle.yawn";
    const slot = yawns ? "idle.yawn" : choices[Math.min(choices.length - 1, Math.floor(this.random() * choices.length))]!;
    this.last = slot;
    this.gestureGate = 1;
    const side = slot === "look_in" && inward ? inward : this.random() < 0.5 ? -1 : 1;
    this.playing = { slot, place, t: 0, side, cancelled: false };
  }
}
