// Koharu on the website: the app's own character, drawn into whichever picture of her is on screen.
//
// The page works without this. It starts from still pictures, and `website/site.js` loads this file only when the
// visitor's computer can draw her well. Built with `pnpm --filter @companion/stage build:website`.

import * as THREE from "three";
import { VrmCharacter } from "./vrm";
import type { CharacterInput } from "./character";
import { Dancer, withDance } from "./dance";
import { IdleDirector, STILL, gesturePose, MOVE_SECONDS, type IdlePose, type Move, type Place } from "./idle";
import { BlinkScheduler, Smoothed, breathing, gazeToward } from "./motion";
import { Mouth } from "./mouth";
import { MoodFace, NEUTRAL, emoteFor } from "./reactions";
import { knockAt, riseCurve } from "./loom";
import { Words, type WordsPlace } from "./website-words";

export type ViewName = "perch" | "stand" | "due" | "moods" | "behind" | "sleep";

/** What a picture shows, in meters. Its box in the page is this high; the canvas may be wider than the box. */
interface Framing {
  /** How tall the box is, and where its lower edge is: above her feet, or above the edge she sits on. */
  height: number;
  bottom: number;
  /** How far she stands to the right of the middle of the box. */
  x?: number;
  place: Place;
}

/** `website/style.css` has the matching boxes (`.koharu`). */
const FRAMES: Record<ViewName, Framing> = {
  perch: { height: 1.56, bottom: -0.6, place: "seat" },
  sleep: { height: 1.56, bottom: -0.6, place: "seat" },
  stand: { height: 1.7, bottom: -0.03, place: "stand" },
  moods: { height: 1.7, bottom: -0.03, place: "stand" },
  due: { height: 0.62, bottom: 1.03, place: "stand" },
  behind: { height: 1.42, bottom: 0.25, x: -0.2, place: "behind" },
};
const MAX_PIXELS = 2400;
const ACTIVE_MS = 3000;
/** With the pointer still she is drawn at half the rate. */
const CALM_FRAME_MS = 30;
/** Slower than this for a while, and the still pictures come back. */
const TOO_SLOW_MS = 70;
const TRIAL_FRAMES = 40;
/** How far she leans out from behind a window, and how far she draws back when the pointer comes close. */
const LEAN = 0.36;
const DUCK_M = 0.34;
const NEAR_PX = 130;
/** In "hide" she ducks until only her eyes are over the edge. */
const HIDE_M = 1.32;
const KNOCKS = 2;

interface View {
  name: ViewName;
  box: HTMLElement;
  canvas: HTMLCanvasElement;
  /** Her 3D words, in the picture that has a `.stage` for them. */
  words: Words | null;
  paint: CanvasRenderingContext2D;
  frame: Framing;
  seen: number;
}

/** What the page can ask of her. Anything for a picture that she is not in just now is ignored. */
export interface Koharu {
  /** She says something: her mouth moves for about as long as it takes to read. */
  say(view: ViewName, text: string, mood?: string | null): void;
  /** One of the app's reactions: "happy", "huff", "alert"... */
  react(view: ViewName, kind: string, ms?: number): void;
  /** One of the app's small movements: "kick", "hum", "idle.stretch"... */
  gesture(view: ViewName, move: Move): void;
  hide(hidden: boolean): void;
  /** Leaves the close-up, and comes back to knock after `seconds` (or right away). */
  comeBack(seconds: number, then: () => void): void;
  knock(): void;
  mood(name: string | null, dancing: boolean): void;
  wake(seconds: number): void;
  pause(paused: boolean): void;
  stop(): void;
}

async function load(url: string, loaded: (part: number) => void = () => {}): Promise<VrmCharacter> {
  const response = await fetch(url);
  if (!response.ok || !response.body) throw new Error(`${url}: ${response.status}`);
  const size = Number(response.headers.get("content-length")) || 1.7e6;
  let got = 0;
  const counted = new TransformStream<Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>>({
    transform(chunk, out) {
      got += chunk.byteLength;
      loaded(Math.min(1, got / size));
      out.enqueue(chunk);
    },
  });
  const file = response.body.pipeThrough(counted).pipeThrough(new DecompressionStream("gzip"));
  return VrmCharacter.fromBuffer(await new Response(file).arrayBuffer());
}

/**
 * Brings her to life in every `[data-koharu]` box. Rejects when this computer has no graphics card to draw with
 * (unless `force`). `gaveUp` is called when she turns out to be too slow here, `loaded` with how much of her is there (0 to 1).
 */
export async function start(model: string, options: { force?: boolean; gaveUp?: () => void; loaded?: (part: number) => void } = {}): Promise<Koharu> {
  const renderer = new THREE.WebGLRenderer({
    alpha: true,
    antialias: true,
    premultipliedAlpha: true,
    powerPreference: "low-power",
    failIfMajorPerformanceCaveat: !options.force,
  });
  renderer.setClearColor(0x000000, 0);
  const scene = new THREE.Scene();
  const key = new THREE.DirectionalLight(0xffffff, 2.2);
  key.position.set(-1.5, 3, 4);
  scene.add(key, new THREE.AmbientLight(0xffffff, 1.1)); // the same light as in the app (stage.ts)
  const camera = new THREE.OrthographicCamera(0, 1, 1, 0, -20, 20);
  const her = await load(model, options.loaded);
  scene.add(her.root);

  const views: View[] = [...document.querySelectorAll<HTMLElement>("[data-koharu]")].map((box) => {
    const canvas = document.createElement("canvas");
    canvas.setAttribute("aria-hidden", "true"); // the picture under it has the description
    const name = box.dataset["koharu"] as ViewName;
    const stage = box.nextElementSibling?.matches(".stage") ? box.nextElementSibling : null;
    (stage ?? box).append(canvas);
    const words = stage ? new Words(scene, stage.parentElement!) : null;
    return { name, box, canvas, words, paint: canvas.getContext("2d")!, frame: FRAMES[name], seen: 0 };
  });

  const yaw = new Smoothed();
  const pitch = new Smoothed();
  const blink = new BlinkScheduler();
  const mouth = new Mouth();
  const face = new MoodFace();
  const idle = new IdleDirector();
  const dancer = new Dancer();
  const duck = new Smoothed();
  const hiding = new Smoothed();
  const nod = new Smoothed(1);

  let current: View | null = null;
  let pointer: { x: number; y: number; at: number } | null = null;
  let reaction: { kind: string; from: number; ms: number } | null = null;
  let asked: { move: Move; t: number } | null = null;
  let words: { mood: string | null; until: number } | null = null;
  let personality: { mood: string | null; dancing: boolean } = { mood: "happy", dancing: false };
  let hidden = false;
  /** What she answered last. She says it when her picture comes into view. */
  let answer: { text: string; mood: string | null; said: boolean } | null = null;
  let awakeUntil = 0;
  // The close-up: below the edge, on her way up, or here.
  let close: "below" | "up" | "here" | "down" = "below";
  let closeT = 0;
  let knocking: number | null = null;
  let back: { at: number; then: () => void } | null = null;
  let paused = false;
  let stopped = false;
  let last = 0;
  let time = 0;
  let trial = 0;
  let spent = 0;
  let request = 0;

  const onPointer = (event: PointerEvent): void => {
    pointer = { x: event.clientX, y: event.clientY, at: performance.now() };
  };
  // A finger that has left the screen is not there to be looked at any more.
  const onLeave = (event: PointerEvent): void => {
    if (event.pointerType !== "mouse" || event.type === "pointerout") {
      if (event.type !== "pointerout" || !event.relatedTarget) pointer = null;
    }
  };
  addEventListener("pointermove", onPointer, { passive: true });
  addEventListener("pointerdown", onPointer, { passive: true });
  addEventListener("pointercancel", onLeave, { passive: true });
  document.addEventListener("pointerout", onLeave, { passive: true });

  const watcher = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        const view = views.find((v) => v.box === entry.target);
        if (view) view.seen = entry.intersectionRect.height;
      }
      wake();
    },
    { threshold: [0, 0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 1] },
  );
  for (const view of views) watcher.observe(view.box);

  function wake(): void {
    if (request || stopped || paused || document.hidden || !views.some((v) => v.seen > 0)) return;
    last = performance.now();
    request = requestAnimationFrame(tick);
  }
  document.addEventListener("visibilitychange", wake);

  /** She is in one place at a time: where the most of her can be seen. */
  function choose(): View | null {
    let best = current && current.seen > 0 ? current : null;
    for (const view of views) if (view.seen > (best ? best.seen * 1.15 : 0)) best = view;
    return best;
  }

  function tick(now: number): void {
    request = 0;
    if (stopped || paused || document.hidden) return;
    const next = choose();
    if (!next) return; // the observer starts it again
    request = requestAnimationFrame(tick);
    const busy = (pointer && now - pointer.at < ACTIVE_MS) || reaction || asked || close === "up" || close === "down" || next.words?.moving;
    if (!busy && now - last < CALM_FRAME_MS) return;
    const dt = Math.min(0.1, Math.max(0, (now - last) / 1000));
    last = now;
    time += dt;
    const moved = next !== current;
    if (moved) {
      if (current) leave(current);
      current = next;
      yaw.value = pitch.value = 0;
      reaction = asked = null;
      if (next.name === "due" && close === "here") close = "below";
      closeT = 0;
    }
    if (next.words && answer && (!answer.said || (moved && !next.words.showing))) {
      answer.said = true;
      speak(next, answer.text, answer.mood);
    }
    pose(next, dt, now, moved);
    draw(next, dt);
    next.box.classList.add("live");
    // A fair trial: the first frames set everything up, so they do not count.
    if (!options.force && trial < TRIAL_FRAMES) {
      trial++;
      if (trial > TRIAL_FRAMES / 2) spent += dt * 1000;
      if (trial === TRIAL_FRAMES && spent / (TRIAL_FRAMES / 2) > TOO_SLOW_MS) {
        stop();
        options.gaveUp?.();
      }
    }
  }

  function pose(view: View, dt: number, now: number, moved: boolean): void {
    const { name, frame } = view;
    const box = view.box.getBoundingClientRect();
    const pxPerMeter = box.height / frame.height;
    const seat = frame.place === "seat";
    const x = frame.x ?? 0;

    // Where she is: on her feet, on an edge, coming up from below or ducking.
    let y = seat ? -her.seatOffsetM : 0;
    let knock = 0;
    if (name === "due") {
      closeT += dt;
      if (close === "below" && back && now >= back.at) {
        const { then } = back;
        back = null;
        close = "up";
        closeT = 0;
        then();
      } else if (close === "below" && !back && view.seen > box.height * 0.35) {
        close = "up";
        closeT = 0;
      }
      if (close === "up" && closeT > 0.7) {
        close = "here";
        knocking = 0;
      }
      if (close === "down" && closeT > 0.4) close = "below";
      const up = close === "up" ? riseCurve(closeT / 0.7) : close === "down" ? 1 - (closeT / 0.4) ** 2 : close === "here" ? 1 : 0;
      y -= (1 - up) * frame.height * 1.1;
      if (knocking !== null) {
        knocking += dt;
        const { weight, pulse } = knockAt(knocking, KNOCKS);
        knock = weight * (0.75 + 0.25 * pulse);
        if (knocking > 2) knocking = null;
      }
    }
    if (name === "stand") y -= hiding.step(hidden ? HIDE_M : 0, dt, 9);

    const asleep = nod.step(name === "sleep" && now >= awakeUntil ? 1 : 0, dt, 3);
    const slump = name === "sleep" ? asleep : 0;

    const head = { x: box.left + box.width / 2 + x * pxPerMeter, y: box.bottom - (y + 1.45 - frame.bottom) * pxPerMeter };
    const near = !!pointer && Math.hypot(pointer.x - head.x, pointer.y - head.y) < NEAR_PX;
    let lean = 0;
    let out = 0;
    if (name === "behind") {
      const shy = duck.step(near ? 1 : 0, dt, near ? 12 : 3);
      lean = LEAN * (1 - shy);
      out = -DUCK_M * shy;
    }

    if (reaction && now - reaction.from > reaction.ms) reaction = null;
    let emote = reaction ? emoteFor(reaction.kind, now - reaction.from, reaction.ms) : NEUTRAL;
    if (words && now > words.until) words = null;
    const feeling = words?.mood ?? (name === "moods" ? personality.mood : null);
    const looks = face.step(feeling, !reaction || reaction.kind === "talk", dt);
    emote = { ...emote, faces: looks.faces, headPitch: emote.headPitch + looks.headPitch, headYaw: emote.headYaw + looks.headYaw };

    const dancing = name === "moods" && !reaction;
    if (dancing) dancer.hear({ playing: personality.mood === "happy" || personality.dancing, bpm: personality.dancing ? 118 : null, sinceBeatMs: (time * 1000) % (60_000 / 118) }, now);
    const dance = dancer.update(dt, now, dancing);
    let body: IdlePose = idle.update(dt, {
      free: !reaction && !asked && !dance && slump < 0.1 && !hidden && name !== "due",
      engaged: near,
      place: frame.place,
      inward: -1,
    });
    if (asked) {
      asked.t += dt;
      // She stretches away from her speech bubble, which is on her right.
      body = gesturePose(asked.move, asked.t, asked.move === "idle.stretch" ? -1 : 1);
      if (asked.t > MOVE_SECONDS[asked.move]) asked = null;
    }
    if (name === "due") body = { ...STILL, chestPitch: 0.1, headRoll: 0.07 * Math.sin(time * 1.3), smile: 0.4 };
    body = withDance(body, dance);
    if (lean) body = { ...body, spineRoll: body.spineRoll - lean, headRoll: body.headRoll + lean * 0.35, smile: Math.max(body.smile, 0.35) };

    // Her eyes follow the pointer, or for a moment her own words as they drop.
    const glance = view.words?.glance;
    const dropped = glance && glance.weight > 0.3 ? { x: box.left + box.width / 2 + glance.x * pxPerMeter, y: box.bottom - (glance.y - frame.bottom) * pxPerMeter } : null;
    const target = dropped ?? pointer;
    const look = gazeToward(head, target);
    const free = (1 - slump) * (1 - body.attention);
    her.root.position.set(x + out, y + emote.bob, 0);
    her.root.rotation.y = dance?.limbs.turn ?? 0;
    const input: CharacterInput = {
      dt,
      time,
      gaze: { yaw: yaw.step(look.yaw, dt, 9) * free, pitch: pitch.step(look.pitch, dt, 9) * free },
      blink: Math.max(blink.update(dt), slump, body.eyesClosed),
      mouth: Math.max(mouth.open(now), body.mouth),
      breath: breathing(time),
      lookTarget: new THREE.Vector3(
        target && !slump ? x + (target.x - head.x) / pxPerMeter : x,
        y + 1.45 - (target && !slump ? (target.y - head.y) / pxPerMeter : 0),
        2.5,
      ),
      walk: { blend: 0, phase: 0 },
      sit: seat ? 1 : 0,
      floorSit: 0,
      slump: slump * 0.75,
      emote,
      idle: body,
      knock,
      dance: dance?.limbs,
      clips: [],
    };
    her.update(input);
    if (moved) {
      her.resetPhysics();
      // Her hair settles before anybody sees it.
      for (let i = 0; i < 20; i++) her.update({ ...input, dt: 1 / 30 });
    }
  }

  function place(boxed: DOMRect, shown: DOMRect, canvas: HTMLCanvasElement): WordsPlace {
    const list = canvas.closest("section")?.querySelector("[data-ledge]")?.getBoundingClientRect();
    const beside = list && list.right > shown.left && list.top < shown.bottom;
    return {
      width: shown.width,
      height: shown.height,
      x: boxed.left + boxed.width / 2 - shown.left,
      ground: Math.min(boxed.bottom, shown.bottom) - shown.top,
      ledge: beside ? { left: list.left - shown.left, right: list.right - shown.left, top: list.top - shown.top } : null,
    };
  }

  function speak(view: View, text: string, mood: string | null): void {
    const now = performance.now();
    const ms = Math.min(4500, 400 + text.length * 55);
    // No sound here, so no loudness to follow: open and shut about as often as speaking does.
    const levels = Array.from({ length: Math.round(ms / 60) }, (_, i) => (i % 3 === 2 ? 12 : 45 + ((i * 37) % 50)));
    mouth.start(60, levels, now);
    words = { mood, until: now + ms + 1200 };
    view.words?.say(text, mood);
  }

  /** Her picture stands still from here on: without letters, and with the page's own text. */
  function leave(view: View): void {
    if (!view.words) return;
    view.words.makeRoom(false);
    draw(view, 0);
  }

  /** Without `dt` it is a still, and her words are left out of it. */
  function draw({ box, canvas, paint, frame, words }: View, dt: number): void {
    const ratio = Math.min(devicePixelRatio, 2);
    const scale = Math.min(1, MAX_PIXELS / (Math.max(canvas.clientWidth, canvas.clientHeight) * ratio));
    const width = Math.round(canvas.clientWidth * ratio * scale);
    const height = Math.round(canvas.clientHeight * ratio * scale);
    if (!width || !height) return;
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    const size = renderer.getSize(new THREE.Vector2());
    if (size.x !== width || size.y !== height) renderer.setSize(width, height, false);
    // The canvas may reach past her box on every side; the box is what `frame` describes.
    const boxed = box.getBoundingClientRect();
    const shown = canvas.getBoundingClientRect();
    const perPx = frame.height / boxed.height;
    const middle = boxed.left + boxed.width / 2;
    camera.left = (shown.left - middle) * perPx;
    camera.right = (shown.right - middle) * perPx;
    camera.bottom = frame.bottom + (boxed.bottom - shown.bottom) * perPx;
    camera.top = frame.bottom + (boxed.bottom - shown.top) * perPx;
    camera.updateProjectionMatrix();
    if (words && dt > 0) words.update(dt, camera, place(boxed, shown, canvas), her.segments());
    renderer.render(scene, camera);
    if (words && dt > 0) words.render(renderer, camera);
    paint.clearRect(0, 0, width, height);
    paint.drawImage(renderer.domElement, 0, 0);
  }

  function stop(): void {
    if (stopped) return;
    stopped = true;
    cancelAnimationFrame(request);
    watcher.disconnect();
    removeEventListener("pointermove", onPointer);
    removeEventListener("pointerdown", onPointer);
    removeEventListener("pointercancel", onLeave);
    document.removeEventListener("pointerout", onLeave);
    document.removeEventListener("visibilitychange", wake);
    for (const view of views) {
      view.words?.dispose();
      view.box.classList.remove("live");
      view.canvas.remove();
    }
    renderer.dispose();
    renderer.forceContextLoss();
  }
  // The graphics driver can take the picture away at any time. Then the still pictures are right again.
  renderer.domElement.addEventListener("webglcontextlost", () => {
    if (stopped) return;
    stop();
    options.gaveUp?.();
  });

  wake();
  return {
    say(view, text, mood = null) {
      if (views.some((v) => v.name === view && v.words)) answer = { text, mood, said: false };
      else if (view === current?.name) speak(current, text, mood);
    },
    react(view, kind, ms = 1600) {
      if (view === current?.name) reaction = { kind, from: performance.now(), ms };
    },
    gesture(view, move) {
      if (view === current?.name) asked = { move, t: 0 };
    },
    hide(value) {
      hidden = value;
    },
    comeBack(seconds, then) {
      if (close !== "down") closeT = 0;
      close = "down";
      knocking = null;
      back = { at: performance.now() + seconds * 1000, then };
    },
    knock() {
      knocking = 0;
    },
    mood(name, dancing) {
      personality = { mood: name, dancing };
    },
    wake(seconds) {
      awakeUntil = performance.now() + seconds * 1000;
    },
    pause(value) {
      paused = value;
      // Letters must not hang in the air: the page's own text takes over.
      if (paused && current) leave(current);
      wake();
    },
    stop,
  };
}
