import * as THREE from "three";
import { VrmCharacter } from "../../stage/src/vrm";
import { IdleDirector } from "../../stage/src/idle";
import { BlinkScheduler, breathing } from "../../stage/src/motion";
import { NEUTRAL, emoteFor } from "../../stage/src/reactions";
import { DialogueSystem, createBlip, type DialogueOverrides, type ExitStyle, type Mood, type SideMode, type ThemeName, type Utterance, type Voice } from "../src";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const view = $("view");
const canvas = $<HTMLCanvasElement>("scene");

const renderer = new THREE.WebGLRenderer({ canvas, alpha: true, antialias: true, premultipliedAlpha: true });
renderer.setClearColor(0x000000, 0);
const scene = new THREE.Scene();
const key = new THREE.DirectionalLight(0xffffff, 2.2);
key.position.set(-1.5, 3, 4);
scene.add(key, new THREE.AmbientLight(0xffffff, 1.1));

const perspective = new THREE.PerspectiveCamera(30, 1, 0.05, 50);
const ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, -20, 20);
let camera: THREE.Camera = perspective;

const blip = createBlip({ volume: 0.5 });
/** Her mouth moves while characters are arriving. */
let lastBlip = 0;
const dialogue = new DialogueSystem(scene, {
  onBlip: (char, info) => {
    lastBlip = performance.now();
    blip(char, info);
  },
  onLand: (speed) => blip.land(speed),
  onPop: () => blip.pop(),
});
for (const type of ["pointerdown", "keydown"]) window.addEventListener(type, () => blip.unlock());

const state = { x: 0, distance: 4.2, orbit: 0 };

// ---- controls ----
function slider(parent: string, label: string, min: number, max: number, step: number, value: number, apply: (v: number) => void) {
  const row = document.createElement("label");
  row.className = "field";
  const input = Object.assign(document.createElement("input"), { type: "range", min: String(min), max: String(max), step: String(step), value: String(value) });
  const out = document.createElement("output");
  out.textContent = String(value);
  input.addEventListener("input", () => {
    out.textContent = input.value;
    apply(Number(input.value));
  });
  row.append(label, input, out);
  $(parent).append(row);
  return input;
}
const set = (o: DialogueOverrides) => dialogue.configure(o);
slider("sliders", "Size", 0.08, 0.18, 0.005, 0.115, (v) => set({ typography: { fontSize: v } }));
slider("sliders", "Speed", 8, 60, 1, 30, (v) => set({ stream: { charsPerSecond: v } }));
slider("sliders", "Read time", 0.05, 0.6, 0.01, 0.24, (v) => set({ lifetime: { readPerWordSeconds: v } }));
slider("sliders", "Distance", 0, 3, 0.05, 0.55, (v) => set({ positioning: { gapEm: v } }));
slider("sliders", "Curve", 0, 2.5, 0.1, 0.9, (v) => set({ positioning: { curveEm: v } }));
slider("sliders", "Uneven", 0, 2, 0.1, 1, (v) => set({ organic: { amount: v } }));
slider("sliders", "Movement", 0, 2, 0.1, 1, (v) => set({ organic: { movement: v } }));
slider("sliders", "Gravity", 12, 70, 1, 34, (v) => set({ fall: { gravityEm: v } }));
slider("sliders", "Floor depth", 0, 3.6, 0.1, 0.9, (v) => set({ fall: { floorDepthEm: v } }));
slider("sliders", "Lie (s)", 2, 30, 1, 7, (v) => set({ fall: { restSeconds: v } }));
const xSlider = slider("scene-sliders", "Her place", -1.4, 1.4, 0.05, 0, (v) => (state.x = v));
slider("scene-sliders", "Zoom out", 2, 7, 0.1, 4.2, (v) => (state.distance = v));
slider("scene-sliders", "Orbit", -35, 35, 1, 0, (v) => (state.orbit = v));

const value = (e: Event) => (e.target as HTMLSelectElement).value;
const checked = (e: Event) => (e.target as HTMLInputElement).checked;
$("side").addEventListener("change", (e) => set({ positioning: { side: value(e) as SideMode } }));
$("theme").addEventListener("change", (e) => set({ typography: { theme: value(e) as ThemeName } }));
$("bg").addEventListener("change", (e) => (view.className = value(e)));
$("camera").addEventListener("change", (e) => (camera = value(e) === "ortho" ? ortho : perspective));
$("landing").addEventListener("change", (e) => {
  set({ fall: { landing: value(e) as "flat" | "pile", style: "fall" } });
  $<HTMLSelectElement>("exit").value = "fall";
  dialogue.say("Here is how I lie on the floor now.", { interrupt: true, holdSeconds: 0.8 });
});
$("exit").addEventListener("change", (e) => {
  set({ fall: { style: value(e) as ExitStyle } });
  dialogue.say("Watch how I leave this time.", { interrupt: true, holdSeconds: 0.8 });
});
$("voice").addEventListener("change", (e) => {
  blip.voice = value(e) as Voice;
  blip.unlock();
  [..."aeiou"].forEach((c, i) => window.setTimeout(() => blip(c), 80 + i * 90));
});
$("sound").addEventListener("change", (e) => (blip.muted = !checked(e)));
$("depth").addEventListener("change", (e) => set({ typography: { depthTest: checked(e) } }));
$("thuds").addEventListener("change", (e) => (blip.landingSounds = checked(e)));
$("moodColors").addEventListener("change", (e) => set({ mood: { colors: checked(e) } }));

const MOOD_LINES: Record<Mood, string> = {
  neutral: "All right. Here is what I have for you.",
  happy: "You're back! I saved you a *seat*~",
  excited: "Guess what?! We finished the whole list!",
  sad: "Oh... you have to go already...",
  angry: "Hey! You skipped lunch *again*!",
  shy: "Um, I made this for you...",
  surprised: "Wait, it's midnight already?!",
};
for (const button of document.querySelectorAll<HTMLButtonElement>("[data-mood]")) {
  const mood = button.dataset["mood"] as Mood;
  button.addEventListener("click", () => dialogue.say(MOOD_LINES[mood], { mood, interrupt: true }));
}

// Pretend windows that words can land on.
const wins = [$("win1"), $("win2")];
const places = [{ x: 0.04, y: 0.62, w: 0.27 }, { x: 0.68, y: 0.7, w: 0.27 }];
function layoutWindows() {
  wins.forEach((el, i) => {
    const p = places[i]!;
    el.style.left = `${p.x * view.clientWidth}px`;
    el.style.top = `${p.y * view.clientHeight}px`;
    el.style.width = `${p.w * view.clientWidth}px`;
  });
}
wins.forEach((el, i) => {
  let from: { x: number; y: number; px: number; py: number } | null = null;
  el.addEventListener("pointerdown", (e) => {
    e.stopPropagation();
    from = { x: e.clientX, y: e.clientY, px: places[i]!.x, py: places[i]!.y };
    el.setPointerCapture(e.pointerId);
  });
  el.addEventListener("pointermove", (e) => {
    if (!from) return;
    places[i]!.x = from.px + (e.clientX - from.x) / view.clientWidth;
    places[i]!.y = from.py + (e.clientY - from.y) / view.clientHeight;
    layoutWindows();
  });
  for (const type of ["pointerup", "pointercancel"]) el.addEventListener(type, () => (from = null));
});
$("windows").addEventListener("change", (e) => wins.forEach((el) => (el.hidden = !checked(e))));

const input = $<HTMLTextAreaElement>("input");
let feeding: number | undefined;
let current: Utterance | null = null;
const stopFeeding = () => window.clearTimeout(feeding);
$("say").addEventListener("click", () => dialogue.say(input.value));
/** Sends the text in uneven little pieces with pauses, the way a language model does. */
$("stream").addEventListener("click", () => {
  stopFeeding();
  current?.end();
  const utterance = (current = dialogue.begin());
  let rest = input.value;
  const next = () => {
    if (!rest) return utterance.end();
    const n = 1 + Math.floor(Math.random() * 7);
    utterance.push(rest.slice(0, n));
    rest = rest.slice(n);
    feeding = window.setTimeout(next, Math.random() < 0.08 ? 500 : 40 + Math.random() * 110);
  };
  next();
});
$("stop").addEventListener("click", () => {
  stopFeeding();
  dialogue.clear();
});
const LINES: Record<string, string[]> = {
  short: ["Ooh, hello!"],
  triple: ["Good morning!", "Did you sleep well?", "I made a little list for you."],
  long: [
    "Here is what I found for today. You have a meeting at ten, then a quiet afternoon. Rain is likely around four, so bring an umbrella if you head out. I can remind you a bit before, if you like. Just say the word and I'll take care of it!",
  ],
};
for (const button of document.querySelectorAll<HTMLButtonElement>("[data-line]")) {
  button.addEventListener("click", () => LINES[button.dataset["line"]!]!.forEach((line) => dialogue.say(line)));
}
let waveStarted = -1e9;
$("wave").addEventListener("click", () => {
  waveStarted = performance.now();
  dialogue.say("[happy] Over here! Hehe~", { interrupt: true });
});

// Drag her sideways.
let dragFrom: { pointer: number; x: number } | null = null;
view.addEventListener("pointerdown", (e) => {
  dragFrom = { pointer: e.clientX, x: state.x };
  view.setPointerCapture(e.pointerId);
});
view.addEventListener("pointermove", (e) => {
  if (!dragFrom) return;
  const metersPerPx = (2 * state.distance * Math.tan(THREE.MathUtils.degToRad(15))) / view.clientHeight;
  state.x = THREE.MathUtils.clamp(dragFrom.x + (e.clientX - dragFrom.pointer) * metersPerPx, -1.4, 1.4);
  xSlider.value = state.x.toFixed(2);
});
for (const type of ["pointerup", "pointercancel"]) view.addEventListener(type, () => (dragFrom = null));

// ---- character and loop ----
async function modelBytes(): Promise<ArrayBuffer> {
  const embedded = document.getElementById("model");
  if (!embedded) return (await fetch("./model.vrm")).arrayBuffer();
  const raw = atob(embedded.textContent!.trim());
  const packed = Uint8Array.from(raw, (c) => c.charCodeAt(0));
  return new Response(new Blob([packed]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
}

function resize() {
  const w = view.clientWidth;
  const h = view.clientHeight;
  renderer.setPixelRatio(Math.min(2, window.devicePixelRatio));
  renderer.setSize(w, h, false);
  layoutWindows();
}
new ResizeObserver(resize).observe(view);
resize();

async function main() {
  // Some sandboxed pages cannot fetch blob: URLs, which ImageBitmap texture loading needs; image elements can.
  (self as { createImageBitmap?: unknown }).createImageBitmap = undefined;
  const character = await VrmCharacter.fromBuffer(await modelBytes());
  scene.add(character.root);
  $("loading").remove();

  const idle = new IdleDirector();
  const blink = new BlinkScheduler();
  const head = new THREE.Vector3();
  const lookTarget = new THREE.Vector3();
  const feet = new THREE.Vector3();
  const glanceAt = new THREE.Vector3();
  let last = performance.now();
  const start = last;
  let greeted = false;

  renderer.setAnimationLoop(() => {
    const now = performance.now();
    const dt = Math.min((now - last) / 1000, 0.1);
    last = now;
    const time = (now - start) / 1000;
    const w = view.clientWidth;
    const h = view.clientHeight;
    const aspect = w / h;

    const angle = THREE.MathUtils.degToRad(state.orbit);
    perspective.aspect = aspect;
    perspective.position.set(Math.sin(angle) * state.distance, 1.2, Math.cos(angle) * state.distance);
    perspective.lookAt(0, 1.05, 0);
    perspective.updateProjectionMatrix();
    const half = state.distance * Math.tan(THREE.MathUtils.degToRad(15));
    ortho.left = -half * aspect;
    ortho.right = half * aspect;
    ortho.top = half;
    ortho.bottom = -half;
    ortho.position.copy(perspective.position);
    ortho.quaternion.copy(perspective.quaternion);
    ortho.updateProjectionMatrix();

    character.root.position.x = state.x;
    const speaking = dialogue.busy;
    const wave = now - waveStarted < 3000 ? emoteFor("alert", now - waveStarted, 3000) : NEUTRAL;
    // Her reaction to her own words, mixed into where she looks and how she holds her head.
    const react = $<HTMLInputElement>("react").checked ? dialogue.reaction : { glance: null, jolt: 0 };
    lookTarget.copy(camera.position);
    const gaze = { yaw: 0, pitch: 0 };
    if (react.glance) {
      const { x, y, z, weight } = react.glance;
      lookTarget.lerp(glanceAt.set(x, y, z + 0.6), weight);
      character.headPosition(glanceAt);
      gaze.yaw = THREE.MathUtils.clamp(Math.atan2(x - glanceAt.x, 1.2), -0.7, 0.7) * weight;
      gaze.pitch = THREE.MathUtils.clamp(Math.atan2(glanceAt.y - y, 2), 0, 0.5) * weight;
    }
    character.update({
      dt, time, gaze, blink: blink.update(dt),
      mouth: now - lastBlip < 180 ? Math.max(0, Math.sin(time * 17)) * 0.3 : 0,
      breath: breathing(time), lookTarget, walk: { blend: 0, phase: 0 }, sit: 0, floorSit: 0, slump: 0,
      emote: { ...wave, bob: wave.bob + react.jolt * 0.02, headPitch: wave.headPitch - react.jolt * 0.22 }, idle: idle.update(dt, { free: !speaking, engaged: speaking }), clips: [],
    });

    character.headPosition(head);
    // The floor is where her feet are; in the app that is the top of the taskbar.
    feet.set(state.x, 0, 0).project(camera);
    const floorY = Math.min(h - 8, ((1 - feet.y) / 2) * h);
    $("ground").style.height = `${h - floorY + 110}px`;
    const surfaces = wins
      .filter((el) => !el.hidden)
      .map((el) => ({ left: el.offsetLeft, right: el.offsetLeft + el.offsetWidth, y: el.offsetTop }));
    const before = performance.now();
    dialogue.update({
      dt, camera, viewport: { width: w, height: h }, head, obstacles: character.segments(), floorY, surfaces,
    });
    cost.push(performance.now() - before);
    renderer.render(scene, camera);
    dialogue.render(renderer, camera);
    if (!greeted) {
      greeted = true;
      void dialogue.ready.then(() => dialogue.say("[happy] Hi! I'm Koharu. [neutral] Watch my words drop when you've read them."));
    }
  });
}

// For automated checks.
const cost: number[] = [];
Object.assign(window, { demo: { dialogue, state, cost, renderer } });

main().catch((error) => {
  $("loading").textContent = `Could not start: ${String(error)}`;
  console.error(error);
});
