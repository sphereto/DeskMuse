// How she fits in with what the user is doing. The engine says what that is; this decides how she sits.

export interface Presence {
  doing: "game" | "video" | "work" | "other";
  /** The middle of the night. */
  late: boolean;
  /** Nobody has touched the PC for a little while. */
  away: boolean;
}

/** After being touched or talked to she stays up at least this long. */
export const AWAKE_MS = 3 * 60_000;
/** How far her eyes close by themselves when it is late. */
const HEAVY_EYES = 0.38;

export class Around {
  private now: Presence = { doing: "other", late: false, away: false };
  private touchedMs = -Infinity;
  private asleep = false;

  set(presence: Presence): void {
    this.now = presence;
    if (!presence.late) this.asleep = false;
  }

  get working(): boolean {
    return this.now.doing === "work";
  }

  /** A video is in front: she watches it too. */
  get watching(): boolean {
    return this.now.doing === "video";
  }

  get sleepy(): boolean {
    return this.now.late;
  }

  /** Call every frame. `touched`: she is being touched, held or talked to. */
  posture(nowMs: number, touched: boolean): "sit" | "sleep" | null {
    if (touched) {
      this.touchedMs = nowMs;
      this.asleep = false;
      return null;
    }
    // Once asleep she sleeps on, also when the user is back at the keyboard: only a touch or a word wakes her.
    if (this.now.late && this.now.away && nowMs - this.touchedMs >= AWAKE_MS) this.asleep = true;
    if (this.asleep) return "sleep";
    return this.now.doing === "video" ? "sit" : null;
  }

  /** 0 open to 1 closed: slow, heavy blinks on top of the usual ones. */
  heavyEyes(timeS: number): number {
    if (!this.now.late) return 0;
    const nod = Math.max(0, Math.sin((timeS * Math.PI * 2) / 11)) ** 12;
    return HEAVY_EYES + (1 - HEAVY_EYES) * nod;
  }
}
