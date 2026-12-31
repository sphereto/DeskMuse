// "Hand it to her": she holds the dropped picture and presses it smaller. Nothing here reads a file; the native side
// does the work and only tells us names and sizes.

export interface SqueezeOffer {
  id: number;
  name: string;
  before: number;
  /** Size of the copy at Light, Balanced and Smallest. */
  /** `null` while they are still being worked out. */
  sizes: [number, number, number] | null;
}

export interface SqueezeDone {
  line: string;
  saved: boolean;
}

export interface SqueezeHost {
  run(id: number, level: number): Promise<SqueezeDone>;
  show(id: number): Promise<void>;
}

/** Arm pose: -0.62 is hands wide apart, 0.2 is hands meeting. */
const READY = -0.42;
const PRESSED = [-0.22, -0.02, 0.2] as const;
const NOTES = ["Looks the same", "Hard to tell apart", "Fine details soften"];

export function sizeText(bytes: number): string {
  if (bytes < 1024) return `${bytes} bytes`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** Width of the picture between her hands, in metres. */
export function pictureWidth(gap: number): number {
  return 0.39 - ((gap + 0.62) / 0.82) * 0.29;
}

const wait = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

export class Squeeze {
  private weight = 0;
  private gap = READY;
  private target = READY;
  private open = false;
  private turn = 0;
  private readonly card = document.createElement("div");
  private readonly picture = document.createElement("div");

  constructor(private readonly host: SqueezeHost) {
    this.card.className = "squeeze-card";
    this.picture.className = "squeeze-picture";
    this.card.hidden = this.picture.hidden = true;
    document.body.append(this.picture, this.card);
  }

  get active(): boolean {
    return this.open || this.weight > 0.01;
  }

  offer(offer: SqueezeOffer): void {
    this.turn++;
    this.open = true;
    this.target = READY;
    const { sizes } = offer;
    if (!sizes) {
      this.card.textContent = "Let me see…";
      this.card.hidden = this.picture.hidden = false;
      return;
    }
    this.card.innerHTML = `<b></b><div class="row"><span>How small?</span><strong></strong></div>
      <input type="range" min="0" max="2" value="1" aria-label="How small">
      <div class="row"><span>Light</span><span>Balanced</span><span>Smallest</span></div>
      <div class="row"><button class="quiet">Not now</button><button class="go">Squeeze it</button></div>
      <small></small>`;
    const part = <T extends HTMLElement>(selector: string) => this.card.querySelector(selector) as T;
    part("b").textContent = offer.name; // a file name is text, never markup
    const slider = part<HTMLInputElement>("input");
    const choose = () => {
      const level = Number(slider.value);
      part("strong").textContent = sizeText(sizes[level] ?? 0);
      part("small").textContent = NOTES[level] ?? "";
    };
    slider.oninput = choose;
    choose();
    part("button.quiet").onclick = () => this.close();
    part("button.go").onclick = () => void this.press(offer.id, Number(slider.value));
    this.card.hidden = this.picture.hidden = false;
  }

  close(): void {
    this.turn++;
    this.open = false;
    this.card.hidden = this.picture.hidden = true;
  }

  private async press(id: number, level: number): Promise<void> {
    const turn = ++this.turn;
    const depth = PRESSED[level] ?? PRESSED[1];
    this.card.textContent = "Nngh…";
    const work = this.host.run(id, level).catch((error: unknown) => ({ line: String(error), saved: false }));
    for (const gap of [depth, depth - 0.2, depth, depth - 0.2, depth]) {
      this.target = gap;
      await wait(420);
      if (turn !== this.turn) return;
    }
    const { line, saved } = await work;
    if (turn !== this.turn) return;
    this.target = READY;
    this.card.textContent = line;
    const button = (label: string, style: string, act: () => void) => {
      const made = document.createElement("button");
      made.textContent = label;
      made.className = style;
      made.onclick = act;
      return made;
    };
    const row = document.createElement("div");
    row.className = "row";
    row.append(button("Close", "quiet", () => this.close()));
    if (saved) {
      row.append(
        button("Show in folder", "go", () => {
          void this.host.show(id).catch((error: unknown) => {
            this.card.textContent = String(error);
          });
        }),
      );
    }
    this.card.append(row);
    await wait(15000);
    if (turn === this.turn) this.close();
  }

  /** Eases the pose along and keeps the picture and card beside her. `head` is in screen pixels. */
  update(dt: number, head: { x: number; y: number }, pxPerMeter: number, width: number): { weight: number; gap: number } {
    const ease = Math.min(1, dt * 9);
    this.weight += ((this.open ? 1 : 0) - this.weight) * ease;
    this.gap += (this.target - this.gap) * ease;
    if (this.open) {
      const w = pictureWidth(this.gap) * pxPerMeter;
      const h = 0.19 * pxPerMeter;
      Object.assign(this.picture.style, {
        width: `${w}px`,
        height: `${h}px`,
        left: `${head.x - w / 2}px`,
        top: `${head.y + 0.45 * pxPerMeter - h / 2}px`,
      });
      const side = head.x + 0.3 * pxPerMeter;
      const left = side + this.card.offsetWidth < width ? side : head.x - 0.3 * pxPerMeter - this.card.offsetWidth;
      Object.assign(this.card.style, { left: `${Math.max(0, left)}px`, top: `${Math.max(0, head.y)}px` });
    }
    return { weight: this.weight, gap: this.gap };
  }

  /** Where the card takes clicks, or null when it is away. */
  rect(): { kind: "rect"; x: number; y: number; w: number; h: number } | null {
    if (this.card.hidden) return null;
    const r = this.card.getBoundingClientRect();
    return { kind: "rect", x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) };
  }
}
