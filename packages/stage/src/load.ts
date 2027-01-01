// How much drawing she asks for. The machine that tests her may be too slow to draw what she wants, so what she wants
// is counted as well as what she gets: a mistake that keeps her at full speed shows on any machine.

/** How often to report. */
const REPORT_MS = 5000;
/** A longer gap than this was not drawing slowly but not drawing at all (hidden). */
const PAUSE_MS = 2000;

export class LoadMeter {
  private last: number | null = null;
  private time = 0;
  private frames = 0;
  private wanted = 0;
  private work = 0;

  /** Call at the end of every frame. `fps` is the rate chosen for the next one, `workMs` how long this one took. */
  frame(nowMs: number, fps: number, workMs: number): string | null {
    const gap = this.last === null ? null : nowMs - this.last;
    this.last = nowMs;
    if (gap === null || gap > PAUSE_MS) {
      this.reset();
      return null;
    }
    this.time += gap;
    this.frames++;
    this.wanted += fps * gap;
    this.work += workMs;
    if (this.time < REPORT_MS) return null;
    const per = (value: number, by: number): string => (value / by).toFixed(1);
    const report = `drawing: wants ${per(this.wanted, this.time)} a second, draws ${per(this.frames * 1000, this.time)}, ${per(this.work, this.frames)} ms each`;
    this.reset();
    return report;
  }

  private reset(): void {
    this.time = this.frames = this.wanted = this.work = 0;
  }
}
