// The dialogue system: streamed text becomes 3D letters on a gentle curve beside the character. After reading time
// each line lets go word by word, falls, bounces, piles up on whatever is below and fades. It knows nothing about
// VRM or the host app.

import * as THREE from "three";
import { DEFAULT_CONFIG, THEMES, mergeConfig, type ExitStyle, type DialogueConfig, type DialogueOverrides, type Theme } from "./config";
import { parseEmphasis } from "./emphasis";
import { loadDialogueFont } from "./font";
import { GlyphLibrary } from "./glyphs";
import { LetterBatches, raw, type Paint } from "./letters";
import { MOODS, guessMood, parseMoods, type Mood, type MoodStyle } from "./moods";
import { airExit, arcOut, makeRandom, popScale, readingSeconds } from "./motion";
import { halfExtents, step, supportUnder, type Body, type World } from "./physics";
import { blockX, chooseSide, extents, room, type Rect, type Side } from "./placement";
import { Revealer, characters, isBlipWorthy, layoutText, releasedCount, type Layout } from "./stream";
import type { BlipInfo } from "./sound";
import { Reactor, type Reaction } from "./reaction";

export interface Capsule {
  a: THREE.Vector3;
  b: THREE.Vector3;
  radius: number;
}

/** A ledge words can land on, in CSS px (y down): a window top, for instance. */
export interface Ledge {
  left: number;
  right: number;
  y: number;
}

export interface Frame {
  dt: number;
  camera: THREE.Camera;
  viewport: { width: number; height: number };
  head: THREE.Vector3;
  obstacles?: Capsule[];
  /** The ground, CSS px from the top. Defaults to the bottom of the viewport. */
  floorY?: number;
  surfaces?: Ledge[];
}

export interface SystemOptions {
  config?: DialogueOverrides;
  /** Once for every letter or digit as it appears. */
  onBlip?: (char: string, info: BlipInfo) => void;
  /** A word hit something (for a soft thud, say). */
  onLand?: (speed: number) => void;
  /** A word popped. */
  onPop?: () => void;
  seed?: number;
}

export interface SpeakOptions {
  interrupt?: boolean;
  /** Replaces the reading time. */
  holdSeconds?: number;
  mood?: Mood;
}

export interface Utterance {
  push(chunk: string): void;
  end(): void;
  cancel(): void;
}

interface Speech {
  raw: string;
  chars: string[];
  /** The mood of each character. */
  moods: Mood[];
  /** Which characters she stresses. */
  strong: boolean[];
  mood: Mood | null;
  holdSeconds: number | null;
  ended: boolean;
  sinceText: number;
  layout: Layout | null;
  laidOut: number;
  reveal: Revealer;
  wrapEm: number | null;
  page: number;
  block: Block | null;
}

interface Letter {
  char: string;
  /** Centre within its line, em. */
  x: number;
  row: number;
  mood: Mood;
  strong: boolean;
  born: number;
  tilt: number;
  turn: number;
  size: number;
  lift: number;
  phase: number;
  /** World pose this frame, kept so a falling word starts exactly where the letter was. */
  position: THREE.Vector3;
  quaternion: THREE.Quaternion;
  scale: number;
}

interface Word {
  letters: Letter[];
  closed: boolean;
}

interface Block {
  speech: Speech;
  words: Word[];
  lineWidths: number[];
  lineX: number[];
  side: Side | null;
  wrapEm: number;
  /** Set once the text is complete. */
  hold: number | null;
  /** Seconds until the next word lets go; null while the line is still being read. */
  dropping: number | null;
  offset: { x: number; y: number } | null;
}

interface Fallen {
  body: Body;
  letters: { letter: Letter; local: THREE.Vector3; rotation: THREE.Quaternion }[];
  style: ExitStyle;
  popped?: boolean;
  em: number;
  /** Which words are drawn over which where they overlap. */
  layer: number;
  gravity: number;
  age: number;
  rested: number;
  fading: number | null;
  /** Cosmetic turn around x and y, easing to a lean that shows the letters' thickness. */
  pitch: number;
  yaw: number;
  pitchSpeed: number;
  yawSpeed: number;
  restPitch: number;
  restYaw: number;
  squash: number;
  /** How large the word lies, against its size in the air. */
  size: number;
  /** Set for words lying flat: where on the floor's depth they are, their turn on it and the point they recede to. */
  floor: { lift: number; ledgeLift: number; turn: number; vanishX: number } | null;
}

type Ground = Pick<World, "floor" | "surfaces" | "walls">;

const Z = new THREE.Vector3(0, 0, 1);

/** Slides x in proportion to height above `pivotY`. */
function shearX(matrix: THREE.Matrix4, amount: number, pivotY: number): void {
  const e = matrix.elements;
  e[0]! += amount * e[1]!;
  e[4]! += amount * e[5]!;
  e[8]! += amount * e[9]!;
  e[12]! += amount * (e[13]! - pivotY);
}
/** Whether words leaving this way end up lying somewhere. */
const lands = (style: ExitStyle) => style === "fall" || style === "scatter";
const FALLEN_LAYERS = 12;
/** Fallen words shrink a little, so the line being spoken stands out from the pile. */
const FALLEN_SIZE = 0.82;
/** Rows of floor, near to far, that flat words are dealt into. */
const LANES = 3;
/** How much smaller the farthest row looks. */
const FAR_SHRINK = 0.12;
/** Radians a flat word tips back. Short of a right angle so it can still be read. */
const FLAT_TILT = 1.06;

export class DialogueSystem {
  config: DialogueConfig;
  readonly ready: Promise<void>;
  private readonly overlay = new THREE.Scene();
  private readonly speeches: Speech[] = [];
  private readonly blocks: Block[] = [];
  private fallen: Fallen[] = [];
  private readonly random: () => number;
  private glyphs: GlyphLibrary | null = null;
  private batches: LetterBatches | null = null;
  private readonly shadows: THREE.InstancedMesh;
  private readonly measureCtx = document.createElement("canvas").getContext("2d")!;
  private readonly anchor = new THREE.Vector3();
  private readonly anchorTarget = new THREE.Vector3();
  private hasAnchor = false;
  private clock = 0;
  private released = 0;
  private readonly reactor = new Reactor();
  private readonly eye = { position: new THREE.Vector3(), forward: new THREE.Vector3(), perspective: false };
  private lastSide: Side | null = null;
  private alternate: Side = "right";
  private reach = { left: 0, right: 0 };
  private warm: string[] = [];
  private readonly paints = new Map<string, Paint>();

  constructor(
    private readonly scene: THREE.Object3D,
    private readonly options: SystemOptions = {},
  ) {
    this.config = mergeConfig(DEFAULT_CONFIG, options.config);
    this.random = makeRandom(options.seed ?? (Math.random() * 2 ** 32) >>> 0);
    this.shadows = this.makeShadows();
    this.ready = loadDialogueFont().then(() => {
      const t = this.config.typography;
      this.glyphs = new GlyphLibrary({
        font: (px) => this.font(px), outlineEm: t.outlineEm, rimEm: t.rimEm, depthEm: t.depthEm,
      });
      this.batches = new LetterBatches(this.glyphs);
      this.overlay.add(this.shadows, this.batches.group);
      // Common letters are built a few per frame before they are needed.
      this.warm = [..."etaoinshrdlucmfwypvbgkqjxzETAOINSHRDLUCMFWYPVBGKQJXZ0123456789.,!?'~-…:"];
    });
  }

  private font(px: number): string {
    const t = this.config.typography;
    return `${t.fontWeight} ${px}px ${t.fontFamily}`;
  }

  private makeShadows(): THREE.InstancedMesh {
    const material = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      vertexShader: /* glsl */ `
        varying vec2 vUv;
        varying float vStrength;
        void main() {
          vUv = uv * 2.0 - 1.0;
          vStrength = instanceColor.r;
          gl_Position = projectionMatrix * modelViewMatrix * instanceMatrix * vec4(position, 1.0);
        }`,
      fragmentShader: /* glsl */ `
        varying vec2 vUv;
        varying float vStrength;
        void main() {
          float d = 1.0 - clamp(length(vUv), 0.0, 1.0);
          gl_FragColor = vec4(0.16, 0.04, 0.12, d * d * vStrength);
        }`,
    });
    const mesh = new THREE.InstancedMesh(new THREE.PlaneGeometry(2, 2), material, 96);
    mesh.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(96 * 3), 3);
    mesh.frustumCulled = false;
    mesh.renderOrder = -1;
    mesh.count = 0;
    return mesh;
  }

  /** Changes settings live. Letter thickness and outline widths apply only before the first letter is built. */
  configure(overrides: DialogueOverrides): void {
    this.config = mergeConfig(this.config, overrides);
    this.paints.clear();
  }

  begin(options: SpeakOptions = {}): Utterance {
    if (options.interrupt) this.clear();
    const speech: Speech = {
      raw: "", chars: [], moods: [], strong: [], mood: options.mood ?? null, holdSeconds: options.holdSeconds ?? null,
      ended: false, sinceText: 0, layout: null, laidOut: -1, reveal: new Revealer(), wrapEm: null, page: -1,
      block: null,
    };
    this.speeches.push(speech);
    const alive = () => this.speeches.includes(speech);
    return {
      push: (chunk) => {
        if (speech.ended || !alive() || !chunk) return;
        speech.raw += chunk;
        speech.sinceText = 0;
        this.read(speech);
      },
      end: () => {
        if (speech.ended) return;
        speech.ended = true;
        this.read(speech);
      },
      cancel: () => this.drop(speech),
    };
  }

  say(text: string, options: SpeakOptions = {}): Utterance {
    const utterance = this.begin(options);
    utterance.push(text.trim());
    utterance.end();
    return utterance;
  }

  private read(speech: Speech): void {
    const tagged = parseMoods(speech.raw, speech.ended);
    const { text, strong } = parseEmphasis(tagged.text, speech.ended);
    // Tag positions were counted with the asterisks still there.
    const marks = tagged.marks.map((m) => ({ ...m, at: parseEmphasis(tagged.text.slice(0, m.at), false).text.length }));
    // Emoji would extrude as blobs.
    const all = characters(text);
    speech.chars = [];
    speech.moods = [];
    speech.strong = [];
    let offset = 0;
    let mood = speech.mood ?? (this.config.mood.guess && !marks.length ? guessMood(text) : this.config.mood.default);
    let next = 0;
    for (const char of all) {
      while (next < marks.length && marks[next]!.at <= offset) mood = marks[next++]!.mood;
      const stressed = strong[offset] ?? false;
      offset += char.length;
      if (/\p{Extended_Pictographic}/u.test(char)) continue;
      speech.chars.push(char);
      speech.moods.push(mood);
      speech.strong.push(stressed);
    }
    speech.laidOut = -1;
  }

  /** Whatever is showing falls now, and waiting text is forgotten. */
  clear(): void {
    this.speeches.length = 0;
    for (const block of this.blocks) block.dropping ??= 0;
  }

  private drop(speech: Speech): void {
    if (speech.block) speech.block.dropping ??= 0;
    const i = this.speeches.indexOf(speech);
    if (i >= 0) this.speeches.splice(i, 1);
  }

  /** What she might do about her words right now; see `Reaction`. */
  get reaction(): Reaction {
    return this.reactor.state;
  }

  /** True while text is being typed, read or moving. Words lying still do not count. */
  get busy(): boolean {
    return this.speeches.length > 0 || this.blocks.length > 0 || this.fallen.some((f) => !f.body.resting || f.fading !== null || !lands(f.style));
  }

  /** The mood of the words she is saying or has just said, or null once they are dropping. */
  get mood(): Mood | null {
    const block = this.blocks.find((b) => b.dropping === null);
    if (!block) return null;
    const { moods, reveal } = block.speech;
    return moods[Math.min(Math.max(reveal.count - 1, 0), moods.length - 1)] ?? null;
  }

  /** The text still standing, or null. */
  get text(): string | null {
    const shown = this.blocks.map((b) => b.words.map((w) => w.letters.map((l) => l.char).join("")).join(" "));
    return shown.join(" ").trim() || null;
  }

  get stats() {
    return {
      standing: this.blocks.length,
      fallen: this.fallen.length,
      resting: this.fallen.filter((f) => f.body.resting).length,
      waiting: this.speeches.length,
      glyphs: this.glyphs?.size ?? 0,
      words: this.fallen.map((f) => ({ x: f.body.x, y: f.body.y, text: f.letters.map((l) => l.letter.char).join("") })),
      sides: this.blocks.map((b) => b.side),
    };
  }

  update(frame: Frame): void {
    const dt = Math.max(0, Math.min(frame.dt, 0.1));
    this.clock += dt;
    this.reactor.tick(dt);
    this.follow(frame.head, dt);
    if (!this.batches || !this.glyphs) return;
    for (let i = 0; i < 2 && this.warm.length; i++) this.glyphs.get(this.warm.pop()!);

    const { camera, viewport } = frame;
    camera.updateMatrixWorld();
    const t = this.config.typography;
    const viewZ = this.anchor.clone().applyMatrix4(camera.matrixWorldInverse).z;
    const perspective = (camera as THREE.PerspectiveCamera).isPerspectiveCamera === true;
    const towardEye = -viewZ - this.config.positioning.depthOffset;
    const depth = perspective ? Math.max(0.1, towardEye) : towardEye;
    const worldPerPx = (2 * (perspective ? depth : 1)) / (camera.projectionMatrix.elements[5]! * viewport.height);
    const fontPx = THREE.MathUtils.clamp(t.fontSize / worldPerPx, t.minScreenPx, t.maxScreenPx);
    const turn = camera.getWorldQuaternion(new THREE.Quaternion());
    camera.getWorldPosition(this.eye.position);
    camera.getWorldDirection(this.eye.forward);
    this.eye.perspective = perspective;
    /** CSS px to a point in the scene at the text's depth. */
    const unproject = (x: number, y: number) => {
      const v = new THREE.Vector3((x / viewport.width) * 2 - 1, 1 - (y / viewport.height) * 2, 0).applyMatrix4(
        camera.projectionMatrixInverse,
      );
      if (perspective) v.multiplyScalar(depth / -v.z);
      else v.z = -depth;
      return v.applyMatrix4(camera.matrixWorld);
    };

    const p = this.anchor.clone().project(camera);
    const head = { x: ((p.x + 1) / 2) * viewport.width, y: ((1 - p.y) / 2) * viewport.height };
    const headWorldPerPx = (2 * (perspective ? -viewZ : 1)) / (camera.projectionMatrix.elements[5]! * viewport.height);
    const headHalf = this.config.positioning.headRadius / headWorldPerPx;
    const obstacles = this.screenRects(frame.obstacles ?? [], camera, viewport, headWorldPerPx);

    this.advanceSpeech(dt, fontPx, head, headHalf, obstacles, viewport);
    const ground = this.ground(frame, unproject);

    this.batches.begin();
    const em = fontPx * worldPerPx;
    for (let i = this.blocks.length - 1; i >= 0; i--) {
      const block = this.blocks[i]!;
      this.standing(block, dt, { fontPx, head, headHalf, obstacles, viewport, unproject, turn, em, ground });
      if (!block.words.length && block.dropping !== null) {
        this.blocks.splice(i, 1);
        if (block.speech.block === block) block.speech.block = null;
      }
    }
    this.physics(dt, ground);
    this.batches.end();
  }

  /** Draws the letters over the scene. Call after `renderer.render(scene, camera)`. */
  render(renderer: THREE.WebGLRenderer, camera: THREE.Camera): void {
    const host = this.config.typography.depthTest ? (this.scene as THREE.Scene) : this.overlay;
    for (const child of [this.shadows, this.batches?.group]) {
      if (child && child.parent !== host) host.add(child);
    }
    if (host !== this.overlay) return;
    const auto = renderer.autoClear;
    renderer.autoClear = false;
    renderer.clearDepth();
    renderer.render(this.overlay, camera);
    renderer.autoClear = auto;
  }

  /**
   * Moves a letter along its line of sight: it looks exactly the same size in the same place, but is drawn over
   * letters on lower layers instead of cutting through them.
   */
  private bringForward(matrix: THREE.Matrix4, layer: number): void {
    if (this.config.typography.depthTest) return;
    const e = matrix.elements;
    const at = new THREE.Vector3(e[12], e[13], e[14]);
    if (this.eye.perspective) {
      const k = 1 - layer * 0.022;
      at.sub(this.eye.position).multiplyScalar(k).add(this.eye.position);
      for (const i of [0, 1, 2, 4, 5, 6, 8, 9, 10]) e[i]! *= k;
    } else at.addScaledVector(this.eye.forward, -layer * 0.07);
    matrix.setPosition(at);
  }

  private follow(head: THREE.Vector3, dt: number): void {
    const { deadZone, followRate } = this.config.positioning;
    if (!this.hasAnchor || (!this.blocks.length && !this.speeches.length) || head.distanceTo(this.anchor) > 2) {
      this.anchor.copy(head);
      this.anchorTarget.copy(head);
      this.hasAnchor = true;
      return;
    }
    const gap = head.distanceTo(this.anchorTarget);
    if (gap > deadZone) this.anchorTarget.lerp(head, (gap - deadZone) / gap);
    this.anchor.lerp(this.anchorTarget, 1 - Math.exp(-dt * followRate));
  }

  private screenRects(capsules: Capsule[], camera: THREE.Camera, viewport: Frame["viewport"], worldPerPx: number): Rect[] {
    const p = new THREE.Vector3();
    const q = new THREE.Vector3();
    return capsules.map((c) => {
      p.copy(c.a).project(camera);
      q.copy(c.b).project(camera);
      const r = (c.radius + this.config.positioning.bodyClearance) / worldPerPx;
      const xs = [((p.x + 1) / 2) * viewport.width, ((q.x + 1) / 2) * viewport.width];
      const ys = [((1 - p.y) / 2) * viewport.height, ((1 - q.y) / 2) * viewport.height];
      return { left: Math.min(...xs) - r, right: Math.max(...xs) + r, top: Math.min(...ys) - r, bottom: Math.max(...ys) + r };
    });
  }

  private advanceSpeech(
    dt: number,
    fontPx: number,
    head: { x: number; y: number },
    headHalf: number,
    obstacles: Rect[],
    viewport: Frame["viewport"],
  ): void {
    const speech = this.speeches[0];
    if (!speech) return;
    const { stream, typography: t, positioning } = this.config;
    speech.sinceText += dt;
    if (!speech.ended && speech.sinceText > stream.abandonSeconds) {
      speech.ended = true;
      this.read(speech);
    }
    if (speech.ended && !speech.chars.length) {
      this.speeches.shift();
      return;
    }
    // One line stands beside her at a time: the next waits until the last one has been read and has let go.
    if (this.blocks.some((b) => b.speech !== speech && b.dropping === null)) return;

    if (speech.wrapEm === null) {
      const band = { top: head.y - fontPx * 3, bottom: head.y + fontPx * 3 };
      const input = {
        headX: head.x, extent: extents(head.x, headHalf, obstacles, band), viewportWidth: viewport.width,
        gap: positioning.gapEm * fontPx, margin: positioning.marginPx, width: 0,
      };
      const side = positioning.side;
      const free = side === "left" || side === "right" ? room(input, side) : Math.max(room(input, "left"), room(input, "right"));
      speech.wrapEm = THREE.MathUtils.clamp(free / fontPx - positioning.curveEm - 0.5, t.minWidthEm, t.maxWidthEm);
    }

    const available = releasedCount(speech.chars, speech.ended || speech.sinceText > stream.wordStallSeconds);
    const limit = Math.max(available, speech.reveal.count);
    const current = speech.moods[Math.min(speech.reveal.count, speech.moods.length - 1)] ?? "neutral";
    // A full page must be read before the next one starts.
    if (speech.block && speech.block.hold !== null && speech.block.dropping === null) return;

    const speed = stream.charsPerSecond * MOODS[current].speed;
    const fresh = speech.reveal.step(dt, speech.chars, limit, { ...stream, charsPerSecond: speed });
    if (fresh.length) {
      if (!speech.layout || speech.laidOut !== limit) {
        this.measureCtx.font = this.font(100);
        speech.layout = layoutText(speech.chars.slice(0, limit), speech.wrapEm, (s) => this.measureCtx.measureText(s).width / 100, (i) =>
          speech.strong[i] ? this.config.emphasis.size : 1,
        );
        speech.laidOut = limit;
      }
      let sounds = 0;
      for (let k = 0; k < fresh.length; k++) {
        const i = fresh[k]!;
        const glyph: Layout["glyphs"][number] | undefined = speech.layout.glyphs[i];
        if (!glyph) continue;
        const page = Math.floor(glyph.line / t.maxLines);
        const visible = glyph.char.trim() !== "";
        if (page !== speech.page && visible) {
          if (speech.block && speech.block.hold === null) {
            // Put this and the rest back until the full page has been read.
            this.finish(speech.block);
            speech.reveal.count = i;
            return;
          }
          speech.block = {
            speech, words: [], lineWidths: [], lineX: [], side: null, wrapEm: speech.wrapEm, hold: null,
            dropping: null, offset: null,
          };
          speech.page = page;
          this.blocks.push(speech.block);
          const tone = speech.moods[i]!;
          if (tone === "angry" || tone === "surprised") this.reactor.startled();
        }
        const block = speech.block;
        if (!block || page !== speech.page) continue;
        const row = glyph.line % t.maxLines;
        block.lineWidths[row] = speech.layout.lineWidths[glyph.line]!;
        this.addLetter(block, glyph.char, glyph.x + glyph.width / 2, row, speech.moods[i]!, speech.strong[i]!);
        if (isBlipWorthy(glyph.char)) {
          const lift = speech.strong[i] ? 3 : 0;
          this.options.onBlip?.(glyph.char, { pitch: MOODS[speech.moods[i]!].pitch + lift, delaySeconds: sounds / speed });
          sounds++;
        }
      }
    }
    if (speech.ended && speech.reveal.count >= speech.chars.length) {
      if (speech.block) this.finish(speech.block);
      this.speeches.shift();
    }
  }

  private addLetter(block: Block, char: string, x: number, row: number, mood: Mood, strong: boolean): void {
    const last = block.words[block.words.length - 1];
    if (!char.trim()) {
      if (last) last.closed = true;
      return;
    }
    const o = this.config.organic;
    const r = () => (this.random() * 2 - 1) * o.amount;
    const letter: Letter = {
      char, x, row, mood, strong, born: this.clock,
      tilt: THREE.MathUtils.degToRad(o.tiltDeg) * r(),
      turn: THREE.MathUtils.degToRad(o.turnDeg) * r(),
      size: (1 + o.size * r()) * (strong ? this.config.emphasis.size : 1),
      lift: o.liftEm * r(),
      phase: this.random() * Math.PI * 2,
      position: new THREE.Vector3(), quaternion: new THREE.Quaternion(), scale: 0,
    };
    // Chinese and Japanese have no spaces: each character is its own falling piece.
    const solo = /[\u2E80-\u9FFF\uF900-\uFAFF\uAC00-\uD7AF]/.test(char);
    if (last && !last.closed && !solo && last.letters[0]!.row === row) last.letters.push(letter);
    else block.words.push({ letters: [letter], closed: solo });
  }

  private finish(block: Block): void {
    const { readBaseSeconds, readPerWordSeconds, readMaxSeconds } = this.config.lifetime;
    block.hold ??= block.speech.holdSeconds ?? readingSeconds(block.words.length, readBaseSeconds, readPerWordSeconds, readMaxSeconds);
  }

  private paint(mood: Mood): Paint {
    const theme = this.config.typography.theme;
    const base: Theme = typeof theme === "string" ? THEMES[theme] : theme;
    const colors = (this.config.mood.colors && MOODS[mood].colors) || base;
    let paint = this.paints.get(mood);
    if (!paint) {
      paint = { face: raw(colors.face), blush: raw(colors.blush), outline: raw(colors.outline), rim: raw(colors.rim) };
      this.paints.set(mood, paint);
    }
    return paint;
  }

  private standing(
    block: Block,
    dt: number,
    f: {
      fontPx: number;
      head: { x: number; y: number };
      headHalf: number;
      obstacles: Rect[];
      viewport: Frame["viewport"];
      unproject: (x: number, y: number) => THREE.Vector3;
      turn: THREE.Quaternion;
      em: number;
      ground: Ground;
    },
  ): void {
    const { positioning, typography: t, organic } = this.config;
    const { fontPx, head, viewport } = f;
    const rows = Math.max(1, block.lineWidths.length);
    const widest = Math.max(1, ...block.lineWidths.map((w) => w ?? 0));
    const margin = positioning.marginPx;
    const gap = positioning.gapEm * fontPx;
    const height = rows * t.lineHeightEm * fontPx;

    const band = { top: head.y - height, bottom: head.y + height };
    const now = extents(head.x, f.headHalf, f.obstacles, band);
    const shrink = 1 - Math.exp(-dt * 0.8);
    for (const side of ["left", "right"] as const) {
      this.reach[side] = now[side] > this.reach[side] ? now[side] : this.reach[side] + (now[side] - this.reach[side]) * shrink;
    }
    const input = (width: number) => ({ headX: head.x, extent: this.reach, viewportWidth: viewport.width, gap, margin, width });

    const wanted = chooseSide(input((block.wrapEm + positioning.curveEm) * fontPx), positioning.side, block.side ?? this.lastSide, this.alternate);
    if (!block.side) {
      block.side = wanted;
      this.alternate = wanted === "right" ? "left" : "right";
    } else if (wanted !== block.side && positioning.side !== "alternate" && block.dropping === null) {
      block.side = wanted;
      block.offset = null;
      for (const word of block.words) for (const l of word.letters) l.born = this.clock;
    }
    this.lastSide = block.side;
    const sign = block.side === "right" ? 1 : -1;

    const extra = (positioning.curveEm + t.outlineEm * 2) * fontPx;
    const free = Math.max(1, room(input(widest * fontPx + extra), block.side));
    const fit = THREE.MathUtils.clamp(free / (widest * fontPx + extra), 0.7, 1);
    const width = (widest + positioning.curveEm) * fontPx * fit;
    const x = blockX(input(width), block.side, width);
    const wantedTop = head.y - positioning.heightEm * fontPx - height * 0.55;
    const top = Math.max(margin + fontPx * 0.4, Math.min(wantedTop, viewport.height - margin - height));
    const target = { x: x - head.x, y: top - head.y };
    if (!block.offset) block.offset = target;
    else {
      const k = 1 - Math.exp(-dt * 9);
      block.offset.x += (target.x - block.offset.x) * k;
      block.offset.y += (target.y - block.offset.y) * k;
    }
    const left = head.x + block.offset.x;
    const originY = head.y + block.offset.y;

    block.lineWidths.forEach((w, row) => {
      // Lines hug the side nearer her.
      const want = block.side === "left" ? widest - w : 0;
      const have = block.lineX[row];
      block.lineX[row] = have === undefined ? want : have + (want - have) * (1 - Math.exp(-dt * 14));
    });

    if (block.hold !== null && block.dropping === null && (block.hold -= dt) <= 0) block.dropping = 0;

    const local = new THREE.Quaternion();
    const euler = new THREE.Euler(0, 0, 0, "YXZ");
    const matrix = new THREE.Matrix4();
    const scaled = new THREE.Vector3();
    const em = f.em * fit;
    let index = 0;
    for (const word of block.words) {
      for (const l of word.letters) {
        const style: MoodStyle = MOODS[l.mood];
        const lineWidth = block.lineWidths[l.row]!;
        const u = lineWidth > 0 ? (l.x / lineWidth) * 2 - 1 : 0;
        const bend = positioning.arcEm * Math.min(1, lineWidth / 6);
        // On her left the bow points the other way, so the block starts inset by the curve.
        const outward = arcOut(l.row, rows, positioning.curveEm) * sign + (sign < 0 ? positioning.curveEm : 0);
        const age = this.clock - l.born;
        const move = organic.movement;
        const wave = this.clock * style.bobHz * Math.PI * 2 - index * style.wave;
        const stress = l.strong ? this.config.emphasis.pulse : 0;
        const shake = style.shake * move + 0.012 * stress * Math.exp(-age * 1.5);
        const throb = 1 + 0.05 * stress * Math.sin(this.clock * 7.5);
        const lx = block.lineX[l.row]! + l.x + outward + Math.sin(this.clock * 61 + l.phase * 7) * shake;
        const ly =
          -(l.row + 0.5) * t.lineHeightEm +
          bend * (1 - u * u) +
          l.lift +
          Math.sin(wave) * style.bob * move +
          Math.cos(this.clock * 53 + l.phase * 5) * shake -
          style.droop * (0.07 + 0.05 * Math.sin(l.phase)) * Math.min(1, age * 1.4);
        const roll =
          l.tilt + bend * u * 0.5 + Math.sin(wave + 1.3) * style.bob * 0.8 * move - style.droop * 0.12 * Math.sin(l.phase) * Math.min(1, age);
        euler.set(style.droop * 0.18, l.turn - sign * 0.14 + Math.sin(this.clock * 0.9 + l.phase) * 0.05 * move, roll);
        local.setFromEuler(euler);
        l.quaternion.copy(f.turn).multiply(local);
        const pop = popScale(age, style.pop + stress);
        l.scale = em * l.size * style.size * pop;
        const sx = left + lx * fontPx * fit;
        const sy = originY - ly * fontPx * fit - (1 - Math.min(1, age * 8)) * fontPx * 0.25;
        l.position.copy(f.unproject(sx, sy));
        matrix.compose(l.position, l.quaternion, scaled.setScalar(l.scale * throb));
        this.bringForward(matrix, FALLEN_LAYERS + 2);
        this.batches!.add(l.char, matrix, this.paint(l.mood), 1);
        index++;
      }
    }

    if (block.dropping !== null) {
      block.dropping -= dt;
      if (block.dropping <= 0 && block.words.length) {
        this.release(block.words.shift()!, sign, f.ground);
        block.dropping = this.config.fall.staggerSeconds;
      }
    }
  }

  /** A word lets go: its letters become one rigid piece, keeping exactly the pose they had. */
  private release(word: Word, sign: number, ground: Ground): void {
    const shown = word.letters.filter((l) => l.scale > 0);
    if (!shown.length) return;
    const { style, byMood } = this.config.fall;
    const exit = style === "mood" ? byMood[shown[0]!.mood] : style;
    if (exit === "scatter") for (const letter of shown) this.letGo([letter], exit, sign, ground);
    else this.letGo(shown, exit, sign, ground);
  }

  private letGo(letters: Letter[], exit: ExitStyle, sign: number, ground: Ground): void {
    const style = MOODS[letters[0]!.mood];
    const centre = new THREE.Vector3();
    for (const l of letters) centre.add(l.position);
    centre.divideScalar(letters.length);
    const xs = letters.map((l) => l.position.x);
    const em = letters.reduce((a, l) => a + l.scale / l.size, 0) / letters.length;
    const halfW = (Math.max(...xs) - Math.min(...xs)) / 2 + em * 0.45;
    const r = () => this.random() * 2 - 1;
    const { fall } = this.config;
    const halfWidth = halfW * FALLEN_SIZE;
    const flat = fall.landing === "flat" && lands(exit);
    const clampX = (x: number, half: number) =>
      THREE.MathUtils.clamp(x, ground.walls.left + half, Math.max(ground.walls.left + half, ground.walls.right - half));
    // It drops more or less where it was, drifting a little outward. Words that meet on the way down collide.
    let aim = clampX(centre.x + sign * em * this.random() * 2, halfWidth);
    let size = FALLEN_SIZE;
    let floor: Fallen["floor"] = null;
    if (flat) {
      // The floor has depth, so a word is thrown toward the clearest patch of it. It is chosen now, in the air.
      const lying = this.fallen.filter((f) => f.floor && f.fading === null);
      let best = { score: Infinity, lane: 0, x: aim };
      for (let lane = 0; lane < LANES; lane++) {
        const lift = (lane / (LANES - 1)) * fall.floorDepthEm * em;
        // Beside her feet, on the text's side first and the other side once that fills.
        for (const side of [sign, -sign]) {
          for (let out = 0; out <= 10; out += 0.75) {
            const x = clampX(this.anchor.x + side * (halfW + em * (2 + out + this.random() * 0.6)), halfW);
            let score = out * 0.02 + (side === sign ? 0 : 0.35) + this.random() * 0.1;
            // Keep clear of where she stands, so no word lies across her legs.
            if (Math.abs(x - this.anchor.x) < halfW + em * 1.9) score += 3;
            for (const other of lying) {
              const across = 1 - Math.abs(other.body.aim - x) / (other.body.halfW + halfW);
              const along = 1 - Math.abs(other.floor!.lift - lift) / (em * 0.9);
              if (across > 0 && along > 0) score += across * along * 4;
            }
            if (score < best.score) best = { score, lane, x };
          }
        }
      }
      const depth = best.lane / (LANES - 1);
      aim = best.x;
      size = 1 - FAR_SHRINK * depth;
      floor = {
        lift: depth * fall.floorDepthEm * em,
        // A window top is a narrow ledge, with much less room front to back.
        ledgeLift: depth * em * 0.3,
        turn: r() * 0.22,
        vanishX: this.anchor.x,
      };
    }
    const gravity = fall.gravityEm * em * style.gravity;
    const vy = em * (2 + this.random() * 3) * style.hop;
    const body: Body = {
      x: centre.x, y: centre.y, angle: 0, vx: 0, vy, spin: r() * 3 * style.spin,
      halfW: halfW * size, halfH: em * 0.55 * size * (flat ? Math.cos(FLAT_TILT) : 1), resting: false, calm: 0, aim,
    };
    // Time to reach whatever lies below the chosen spot, and the sideways speed that gets there in that time.
    const landing = supportUnder({ ...body, x: aim }, { ...this.lifted(ground, floor), gravity }, [], centre.y);
    const drop = Math.max(em, centre.y - landing - body.halfH);
    const flight = (vy + Math.sqrt(vy * vy + 2 * gravity * drop)) / gravity;
    body.vx = (aim - centre.x) / flight;
    if (lands(exit)) this.reactor.dropped({ x: aim, y: landing, z: centre.z });
    this.fallen.push({
      body,
      style: exit,
      letters: letters.map((letter) => ({
        letter,
        local: letter.position.clone().sub(centre),
        rotation: letter.quaternion.clone(),
      })),
      em, layer: floor ? (LANES - 1 - Math.round((1 - size) / FAR_SHRINK * (LANES - 1))) * 2 + (this.released++ % 2) : this.released++ % FALLEN_LAYERS, gravity: style.gravity, age: 0, rested: 0, fading: null,
      pitch: 0, yaw: 0, pitchSpeed: r() * 4 * style.spin, yawSpeed: r() * 3 * style.spin,
      restPitch: flat ? -FLAT_TILT : -0.3 - this.random() * 0.25, restYaw: flat ? 0 : r() * 0.35, squash: 0,
      size, floor,
    });
  }

  /** The floor, ledges and screen edges on the plane the words fall in. */
  private ground(frame: Frame, unproject: (x: number, y: number) => THREE.Vector3): Ground {
    const { viewport } = frame;
    const margin = this.config.positioning.marginPx;
    const floorPx = (frame.floorY ?? viewport.height) - margin * 0.3;
    return {
      floor: unproject(viewport.width / 2, floorPx).y,
      surfaces: (frame.surfaces ?? []).map((s) => {
        const a = unproject(s.left, s.y);
        return { left: a.x, right: unproject(s.right, s.y).x, y: a.y };
      }),
      walls: { left: unproject(margin, floorPx).x, right: unproject(viewport.width - margin, floorPx).x },
    };
  }

  private lifted(ground: Ground, floor: Fallen["floor"]): Ground {
    if (!floor) return ground;
    return {
      floor: ground.floor + floor.lift,
      surfaces: ground.surfaces.map((s) => ({ ...s, y: s.y + floor.ledgeLift })),
      walls: ground.walls,
    };
  }

  private physics(dt: number, ground: Ground): void {
    const { fall } = this.config;
    let shadowCount = 0;
    if (this.fallen.length) {
      // Oldest first, so lower words settle before those landing on them.
      const bodies = this.fallen.filter((x) => lands(x.style)).map((x) => x.body);
      const steps = Math.max(1, Math.ceil(dt / (1 / 120)));
      for (const item of this.fallen) {
        if (!lands(item.style)) continue;
        const world: World = {
          ...this.lifted(ground, item.floor),
          gravity: fall.gravityEm * item.em * item.gravity,
          maxPile: item.em * 0.95 * (fall.maxStack - 1),
        };
        for (let i = 0; i < steps; i++) {
          const before = item.body.vy;
          // Flat words lie side by side across the floor's depth, so they never prop on each other.
          step(item.body, dt / steps, world, item.floor ? [] : bodies);
          if (before < -item.em * 4 && item.body.vy > before * 0.2) {
            item.squash = Math.min(1, -before / (item.em * 14));
            item.pitchSpeed *= 0.4;
            item.yawSpeed *= 0.4;
            this.options.onLand?.(-before / item.em);
          }
        }
      }
    }
    // Counted in words: a letter lying alone is about a fifth of one.
    const weight = (x: Fallen) => (x.style === "scatter" ? 0.2 : 1);
    const excess = this.fallen.filter((x) => x.fading === null && lands(x.style)).reduce((n, x) => n + weight(x), 0) - fall.maxWords;
    let early = excess;
    const q = new THREE.Quaternion();
    const tumble = new THREE.Quaternion();
    const lie = new THREE.Quaternion();
    const euler = new THREE.Euler();
    const matrix = new THREE.Matrix4();
    const position = new THREE.Vector3();
    const scale = new THREE.Vector3();
    const upright = new THREE.Quaternion();
    const color = new THREE.Color();
    for (const item of this.fallen) {
      const b = item.body;
      item.age += dt;
      if (item.style === "float" || item.style === "pop" || item.style === "fade") {
        this.leaveThroughAir(item, item.style);
        continue;
      }
      if (b.resting) item.rested += dt;
      if (item.fading === null && (item.rested > fall.restSeconds || item.age > fall.restSeconds + 8)) item.fading = 0;
      if (item.fading === null && early > 0) {
        early -= weight(item);
        item.fading = 0;
      }
      if (item.fading !== null) item.fading += dt;
      const gone = item.fading === null ? 0 : Math.min(1, item.fading / fall.fadeSeconds);

      // A damped spring toward the resting lean.
      const settle = Math.min(1, item.age * 1.6);
      item.pitchSpeed += ((item.restPitch - item.pitch) * 30 * settle - item.pitchSpeed * 3.5) * dt;
      item.yawSpeed += ((item.restYaw - item.yaw) * 30 * settle - item.yawSpeed * 3.5) * dt;
      item.pitch += item.pitchSpeed * dt;
      item.yaw += item.yawSpeed * dt;
      item.squash *= Math.exp(-dt * 9);
      tumble.setFromEuler(euler.set(item.pitch, item.yaw, 0));
      q.setFromAxisAngle(Z, b.angle).multiply(tumble);
      // Once lying, letters lose their standing tilts and yaws.
      const relax = Math.min(1, item.age * 1.2);
      const low = halfExtents(b).y;
      // A flat word also turns a little where it lies, and leans toward the point the floor recedes to.
      if (item.floor) q.multiply(tumble.setFromAxisAngle(Z, item.floor.turn * relax));
      const lean = item.floor ? THREE.MathUtils.clamp((item.floor.vanishX - b.x) / (item.em * 24), -0.35, 0.35) * relax : 0;
      const shrink = 1 - (1 - item.size) * relax;
      for (const part of item.letters) {
        position.copy(part.local).multiplyScalar(shrink);
        position.x *= 1 + item.squash * 0.12;
        position.y *= 1 - item.squash * 0.3;
        position.applyQuaternion(q);
        position.x += b.x;
        position.y += b.y - gone * item.em * 0.25;
        position.z += part.letter.position.z;
        lie.copy(part.rotation).slerp(upright, relax).premultiply(q);
        const s = part.letter.scale * shrink * (1 - gone * 0.25);
        scale.set(s * (1 + item.squash * 0.22), s * (1 - item.squash * 0.3), s);
        matrix.compose(position, lie, scale);
        if (lean) shearX(matrix, lean, b.y);
        this.bringForward(matrix, item.layer);
        this.batches!.add(part.letter.char, matrix, this.paint(part.letter.mood), 1 - gone);
      }
      if (b.resting && shadowCount < 96) {
        matrix.compose(
          position.set(b.x, item.floor ? b.y - item.em * 0.14 : b.y - low + item.em * 0.04, item.letters[0]!.letter.position.z - item.em * 0.45),
          q.setFromAxisAngle(Z, item.floor ? item.floor.turn : 0),
          scale.set(b.halfW * 1.15, item.em * (item.floor ? 0.34 : 0.2), 1),
        );
        this.shadows.setMatrixAt(shadowCount, matrix);
        this.shadows.setColorAt(shadowCount, color.setRGB(0.38 * (1 - gone) * Math.min(1, item.rested * 4), 0, 0));
        shadowCount++;
      }
    }
    this.fallen = this.fallen.filter((x) => x.fading === null || x.fading < (lands(x.style) ? fall.fadeSeconds : 0));
    this.shadows.count = shadowCount;
    this.shadows.instanceMatrix.needsUpdate = true;
    this.shadows.instanceColor!.needsUpdate = true;
  }

  /** Floating, popping and fading words follow a set path instead of physics. */
  private leaveThroughAir(item: Fallen, style: "float" | "pop" | "fade"): void {
    const first = item.letters[0]!.letter;
    const path = airExit(style, item.age, first.phase);
    if (style === "pop" && !item.popped) {
      item.popped = true;
      this.options.onPop?.();
    }
    // `fading` 0 marks a finished one for removal.
    if (path.done) item.fading = 0;
    const matrix = new THREE.Matrix4();
    const position = new THREE.Vector3();
    const scale = new THREE.Vector3();
    for (const part of item.letters) {
      position.copy(part.local).multiplyScalar(path.burst);
      position.x += item.body.x + path.x * item.em;
      position.y += item.body.y + path.y * item.em;
      position.z += part.letter.position.z;
      matrix.compose(position, part.rotation, scale.setScalar(part.letter.scale * path.scale));
      this.bringForward(matrix, item.layer);
      this.batches!.add(part.letter.char, matrix, this.paint(part.letter.mood), path.alpha);
    }
  }

  dispose(): void {
    this.speeches.length = this.blocks.length = 0;
    this.fallen = [];
    this.batches?.dispose();
    this.glyphs?.dispose();
    this.shadows.removeFromParent();
    this.shadows.geometry.dispose();
    (this.shadows.material as THREE.Material).dispose();
  }
}
