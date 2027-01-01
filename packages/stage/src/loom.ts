// When something is due she vanishes, then comes up in front of everything, huge, and knocks on the glass (ADR-0042).
// This is only the timing, as a pure state machine; the Stage does the drawing.

export interface Due {
  kind: "reminder" | "timer" | "alarm";
  /** What it is for. Empty for a timer or an alarm without a name. */
  title: string;
  /** How many other things are due as well. */
  more: number;
  /** How many times she has called about it, this time included. */
  times: number;
}

export type LoomPhase = "away" | "vanish" | "gone" | "rise" | "here" | "sink" | "back";

export interface LoomFrame {
  phase: LoomPhase;
  /** 0 to 1 through the phase; stays 0 in "here". */
  t: number;
  /** She is drawn huge, not at her place on the desktop. */
  big: boolean;
  /** How far up she has come: 0 out of sight below, 1 all the way (a little over on the way in). */
  up: number;
  /** Her fist is at the glass, 0 to 1. */
  knock: number;
  /** True in the one frame in which her knuckles hit. */
  hit: boolean;
  /** How far into her knocking clip she is, in seconds, when she has one and it is playing. */
  clip: number | null;
}

export const VANISH_S = 0.45;
export const GONE_S = 0.45;
export const RISE_S = 0.7;
export const SINK_S = 0.4;
export const BACK_S = 0.45;
/** Unanswered, she goes back to her place after this long. An alarm calls again every minute, so she stays. */
export const STAY_S = 60;
export const ALARM_STAY_S = 75;

/** An animation clip that does the knocking: how long it is, and when it hits. */
export interface KnockClip {
  seconds: number;
  hits: number[];
}
/** She rests at least this long between two rounds, however long the clip. */
const CLIP_REST_S = 1;
/** The clip fades out over its last moments. */
const CLIP_FADE_S = 0.25;

/** One round of knocking: raise the fist, hit a few times, lower it. */
const RAISE_S = 0.25;
const HIT_EVERY_S = 0.22;
const LOWER_S = 0.4;

const smooth = (t: number): number => {
  const c = Math.min(1, Math.max(0, t));
  return c * c * (3 - 2 * c);
};

/** Up with a little overshoot. */
export function riseCurve(t: number): number {
  const c = Math.min(1, Math.max(0, t)) - 1;
  const over = 1.1;
  return 1 + (over + 1) * c * c * c + over * c * c;
}

export function hits(times: number): number {
  return times < 3 ? 2 : 4;
}

/** Seconds from the start of one round of knocking to the next: more pressing each time she has to call. */
export function knockEvery(due: Due): number {
  if (due.kind !== "alarm") return 14;
  return [10, 6, 3.5][Math.min(due.times, 3) - 1] ?? 10;
}

/** The fist `t` seconds into a round. */
export function knockAt(t: number, count: number): { weight: number; pulse: number } {
  const until = RAISE_S + count * HIT_EVERY_S;
  const weight = Math.min(smooth(t / RAISE_S), smooth((until + LOWER_S - t) / LOWER_S));
  const into = (t - RAISE_S) / HIT_EVERY_S;
  // Hardest at the end of each beat, when the knuckles meet the glass.
  const pulse = into > 0 && into < count ? (into % 1) ** 2 : 0;
  return { weight, pulse };
}

export class Loom {
  private phase: LoomPhase = "away";
  private time = 0;
  private shown: Due | null = null;
  private waiting: Due | null = null;
  private leaving = false;
  private stayed = 0;
  private round = 0;
  /** The clip of this round. Kept to its end, whichever is up next. */
  private knocking: KnockClip | null = null;
  private from = 1;
  private up = 0;

  /** What she is here about, or null when she is not (or no longer) here about anything. */
  get due(): Due | null {
    return this.leaving ? null : this.shown;
  }

  get active(): boolean {
    return this.phase !== "away";
  }

  /** Something is due. While she is already here she just carries on, about the new thing. */
  call(due: Due): void {
    if (this.phase === "away" || this.phase === "sink" || this.phase === "back") this.waiting = due;
    else {
      this.shown = due;
      this.leaving = false;
      this.stayed = 0;
      this.round = 0;
    }
  }

  /** It has been dealt with. */
  over(): void {
    this.waiting = null;
    this.leaving = true;
  }

  /** `ready` is false while the user is holding her or she is busy with something they are in the middle of. */
  update(dt: number, ready: boolean, knocking: KnockClip | null = null): LoomFrame {
    let hit = false;
    let clip: number | null = null;
    let knock = 0;
    this.time += dt;
    switch (this.phase) {
      case "away":
        if (this.waiting && ready) {
          this.shown = this.waiting;
          this.waiting = null;
          this.leaving = false;
          this.enter("vanish");
        }
        break;
      case "vanish":
        if (this.time >= VANISH_S) this.enter("gone");
        break;
      case "gone":
        if (this.time >= GONE_S) this.enter(this.leaving ? "back" : "rise");
        break;
      case "rise":
        this.up = riseCurve(this.time / RISE_S);
        if (this.leaving) this.sink();
        else if (this.time >= RISE_S) {
          this.up = 1;
          this.stayed = this.round = 0;
          this.enter("here");
        }
        break;
      case "here": {
        const due = this.shown;
        this.stayed += dt;
        if (!due || this.leaving || this.stayed >= (due.kind === "alarm" ? ALARM_STAY_S : STAY_S)) {
          this.sink();
          break;
        }
        const before = this.round;
        if (before === 0) this.knocking = knocking;
        this.round += dt;
        const own = this.knocking;
        if (own) {
          hit = own.hits.some((at) => before < at && at <= this.round);
          if (this.round < own.seconds - CLIP_FADE_S) clip = this.round;
          if (this.round >= Math.max(knockEvery(due), own.seconds + CLIP_REST_S)) this.round = 0;
          break;
        }
        const count = hits(due.times);
        const beat = (t: number): number => Math.min(count, Math.max(0, Math.floor((t - RAISE_S) / HIT_EVERY_S)));
        hit = beat(this.round) > beat(before);
        const { weight, pulse } = knockAt(this.round, count);
        knock = weight * (0.75 + 0.25 * pulse);
        if (this.round >= knockEvery(due)) this.round = 0;
        break;
      }
      case "sink":
        this.up = this.from * (1 - smooth(this.time / SINK_S));
        if (this.time >= SINK_S) this.enter("back");
        break;
      case "back":
        if (this.time >= BACK_S) {
          this.shown = null;
          this.enter("away");
        }
        break;
    }
    const seconds: Partial<Record<LoomPhase, number>> = { vanish: VANISH_S, gone: GONE_S, rise: RISE_S, sink: SINK_S, back: BACK_S };
    const length = seconds[this.phase];
    const big = this.phase === "gone" || this.phase === "rise" || this.phase === "here" || this.phase === "sink";
    return { phase: this.phase, t: length ? Math.min(1, this.time / length) : 0, big, up: big ? this.up : 0, knock, hit, clip };
  }

  private sink(): void {
    this.leaving = true;
    this.from = this.up;
    this.enter("sink");
  }

  private enter(phase: LoomPhase): void {
    this.phase = phase;
    this.time = 0;
    if (phase === "gone" || phase === "back") this.up = 0;
  }
}

/** How she folds up into nothing (t 0 to 1): a small crouch, then thin and tall and gone. */
export function vanishScale(t: number): { x: number; y: number } {
  if (t < 0.35) {
    const e = smooth(t / 0.35);
    return { x: 1 + 0.1 * e, y: 1 - 0.1 * e };
  }
  const e = smooth((t - 0.35) / 0.65);
  return { x: 1.1 * (1 - e), y: 0.9 + 0.6 * e };
}

/** How big she is and where her feet are (pixels above the bottom of the screen) while she fills it. */
export function closeUp(width: number, height: number, figureM: number): { pxPerMeter: number; feetPx: number } {
  // From the top of her head to her chest, with the fist beside her face; on a tall narrow screen her shoulders decide.
  const pxPerMeter = Math.min((height * 0.94) / 0.6, width / 0.68);
  return { pxPerMeter, feetPx: height * 0.94 - figureM * pxPerMeter };
}
