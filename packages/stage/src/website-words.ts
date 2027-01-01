// Her words on the website: the app's own 3D letters (@companion/dialogue), for the "Ask her something" picture.
//
// The page has the same answer as ordinary text. That text makes room (`.spoken` on the picture's parent) while the
// letters are there and comes back once they are gone, so an answer can always be read, also by a screen reader.

import * as THREE from "three";
import { DialogueSystem, MOODS, type Frame, type Mood } from "@companion/dialogue";

/** Where things are, in CSS px from the top left of the canvas. */
export interface WordsPlace {
  width: number;
  height: number;
  /** The middle of her, and the ground she stands on. */
  x: number;
  ground: number;
  /** Something her words can land on, when it reaches into the canvas: the list of questions, on a phone. */
  ledge: { left: number; right: number; top: number } | null;
}

export interface WordsLayout {
  /** Letter size, px. */
  size: number;
  /** Space between the middle of her and the text, in letter sizes. Below zero the text goes over her head. */
  gap: number;
  /** The height the text is centred on, px. */
  y: number;
  lines: number;
}

const MARGIN = 8;
/** On a computer the words stand at her shoulder, this far down the picture, under the question. */
const SHOULDER = 0.39;

/** Beside her where there is room, and otherwise above her and the list. */
export function wordsLayout({ width, height, x, ledge }: WordsPlace): WordsLayout {
  if (ledge) {
    const size = Math.max(17, Math.min(26, (width - 2 * MARGIN) / 15.5));
    return { size, gap: -(width - MARGIN - x) / size, y: ledge.top / 2, lines: 3 };
  }
  const size = Math.max(17, Math.min(28, x / 15));
  return { size, gap: 0.4, y: height * SHOULDER, lines: 5 };
}

export class Words {
  private readonly dialogue: DialogueSystem;
  private layout = "";

  constructor(scene: THREE.Scene, private readonly page: HTMLElement) {
    this.dialogue = new DialogueSystem(scene, {
      config: {
        positioning: { side: "left", marginPx: MARGIN, curveEm: 0.5 },
        // The size comes from `wordsLayout` alone.
        typography: { fontSize: 10, minScreenPx: 12, maxWidthEm: 17 },
        fall: { style: "fall", restSeconds: 2.5, fadeSeconds: 0.8 },
      },
    });
  }

  /** Letters are in the air or still lying there. */
  get showing(): boolean {
    return this.dialogue.busy || this.dialogue.stats.fallen > 0;
  }

  get moving(): boolean {
    return this.dialogue.busy;
  }

  /** Where she might look: at her words as they drop. */
  get glance(): { x: number; y: number; weight: number } | null {
    return this.dialogue.reaction.glance;
  }

  say(text: string, mood: string | null): void {
    this.dialogue.say(text, { interrupt: true, mood: mood && mood in MOODS ? (mood as Mood) : "neutral" });
    this.makeRoom(true);
  }

  /** The page's own text steps aside, or comes back. */
  makeRoom(spoken: boolean): void {
    this.page.classList.toggle("spoken", spoken);
  }

  update(dt: number, camera: THREE.OrthographicCamera, place: WordsPlace, obstacles: Frame["obstacles"]): void {
    const layout = wordsLayout(place);
    const key = JSON.stringify(layout);
    if (key !== this.layout) {
      this.layout = key;
      this.dialogue.configure({
        positioning: { gapEm: layout.gap, headRadius: place.ledge ? 0 : 0.17 },
        typography: { maxScreenPx: layout.size, maxLines: layout.lines },
      });
    }
    const perPx = (camera.top - camera.bottom) / place.height;
    this.dialogue.update({
      dt,
      camera,
      viewport: { width: place.width, height: place.height },
      head: new THREE.Vector3(camera.left + place.x * perPx, camera.top - layout.y * perPx, 0),
      obstacles: place.ledge ? [] : obstacles,
      floorY: place.ground,
      surfaces: place.ledge ? [{ left: place.ledge.left, right: place.ledge.right, y: place.ledge.top }] : [],
    });
    this.makeRoom(this.showing);
  }

  render(renderer: THREE.WebGLRenderer, camera: THREE.Camera): void {
    this.dialogue.render(renderer, camera);
  }

  dispose(): void {
    this.makeRoom(false);
    this.dialogue.dispose();
  }
}
