"use strict";
const $ = (id) => document.getElementById(id);
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const OUT = "cubic-bezier(.16,1,.3,1)";

/** Something its button opens: closed again by the button, a click elsewhere, Escape, or moving the focus out of it. */
function popup(box, button, changed = () => {}) {
  const set = (open) => {
    box.classList.toggle("open", open);
    button.setAttribute("aria-expanded", String(open));
    changed(open);
  };
  const isOpen = () => box.classList.contains("open");
  button.addEventListener("click", () => set(!isOpen()));
  addEventListener("click", (event) => isOpen() && !event.composedPath().some((el) => el === button || el.classList?.contains("credits")) && set(false));
  box.addEventListener("focusout", (event) => event.relatedTarget && !box.contains(event.relatedTarget) && set(false));
  box.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !isOpen()) return;
    set(false);
    button.focus();
  });
}
popup($("menu"), $("burger"), (open) => $("burger").setAttribute("aria-label", open ? "Close menu" : "Menu"));
popup($("foot"), $("creditsbtn"));

/** One row of choices, of which one is chosen. */
function choices(box, names, choose) {
  const buttons = names.map((name, i) => {
    const button = document.createElement("button");
    button.textContent = name;
    button.addEventListener("click", () => pick(i));
    return button;
  });
  const pick = (chosen) => {
    buttons.forEach((button, i) => button.setAttribute("aria-pressed", String(i === chosen)));
    choose(chosen);
  };
  box.append(...buttons);
  pick(0);
}

/** The moving Koharu (live/koharu.min.js), once she is here. Until then, and where she can't be, there are pictures. */
let koharu = null;

// ---- asking her: what the app answered, word for word, and how she takes it ----
const answers = [
  ["what is 18 × 24?", "That's 432.", "happy"],
  ["add milk to my list", "Added “milk” to your list.", "happy"],
  ["I have a math exam tomorrow", "I'll remember your math exam. You've got this.", "excited"],
  ["wake me up at 7", "I’ll wake you tomorrow at 7:00 AM. Leave the PC on and awake for me, okay?", "happy"],
  ["when I say study time, open notepad and set a timer for 25 minutes", "Got it! Say “study time” and I’ll do 2 things.", "excited"],
  ["hide", "Hehe. Can you still see me?", "happy"],
];
let asked = 0;
choices($("asks"), answers.map(([ask]) => ask), (i) => {
  asked = i;
  const [ask, reply, mood] = answers[i];
  $("you").textContent = ask;
  $("reply").textContent = reply;
  koharu?.hide(ask === "hide");
  koharu?.react("stand", "talk", 1800);
  koharu?.say("stand", reply, mood);
});

// ---- her personalities (characters/koharu/profile/temperaments.json, "work.break") ----
const moods = [
  ["Sweet", "You've been at it for a good while. Stretch a little, and drink some water?", "happy"],
  ["Tsundere", "How long are you going to sit there? Get up and stretch, dummy.", "angry", "huff"],
  ["Cool", "You've worked a long time. Rest your eyes for a moment.", null],
  ["Shy", "Um... you've been working so long. Maybe... a small break?", "shy"],
  ["Lively", "Break time! Stand up, big stretch, ready, go!", "excited", "happy"],
];
let chosen = 0;
function temper(i) {
  const [name, line, mood, reaction] = moods[i];
  koharu?.mood(mood, name === "Lively");
  if (reaction) koharu?.react("moods", reaction, 1500);
  koharu?.say("moods", line, mood);
}
choices($("moods"), moods.map(([name]) => name), (i) => {
  chosen = i;
  $("persona").dataset.mood = i;
  $("mood").textContent = moods[i][1];
  if (!reduced.matches) $("mood").animate({ opacity: [0, 1], translate: ["0 10px", "0 0"] }, { duration: 450, easing: OUT });
  temper(i);
});

// ---- sitting on the window: she moves now and then, and when poked ----
let paused = reduced.matches;
const poses = [...document.querySelectorAll("#her img")];
const lines = { kick: "Hehe.", hum: "♪", stretch: "Mmm... that's better.", sit: "A seat with a view!" };
const order = ["kick", "sit", "stretch", "sit", "hum", "sit"];
let at = 0;
let timer = 0;
/** Screen readers hear her when she was poked, not every time she moves by herself. */
function move(poked) {
  if (poked && order[at % order.length] === "sit") at++;
  const pose = order[at++ % order.length];
  for (const img of poses) img.classList.toggle("on", img.dataset.pose === pose);
  if (pose !== "sit") koharu?.gesture("perch", pose === "stretch" ? "idle.stretch" : pose);
  if (poked) koharu?.react("perch", "happy", 1200);
  $("says").setAttribute("aria-live", poked ? "polite" : "off");
  $("says").textContent = lines[pose];
  clearTimeout(timer);
  if (!paused) timer = setTimeout(move, pose === "sit" ? 7000 : 4500);
}
$("her").addEventListener("click", () => move(true));

// ---- asleep, until somebody pats her ----
const woken = ["Mmn... five more minutes...", "Huh? I was awake. Truly.", "Oh... I dozed off."];
let naps = 0;
let nap = 0;
$("sleeper").addEventListener("click", () => {
  const says = $("sleepsays");
  says.setAttribute("aria-live", "polite");
  says.textContent = woken[naps++ % woken.length];
  koharu?.wake(6);
  koharu?.react("sleep", "groggy", 2500);
  koharu?.say("sleep", says.textContent);
  clearTimeout(nap);
  nap = setTimeout(() => {
    says.setAttribute("aria-live", "off");
    says.textContent = "Zzz...";
  }, 6500);
});

// ---- something is due ----
function knock(line) {
  $("duesays").textContent = line;
  const card = $("card");
  card.classList.remove("knock");
  void card.offsetWidth; // so that the animation starts over
  card.classList.add("knock");
}
$("done").addEventListener("click", () => {
  knock("All done! Well done.");
  koharu?.react("due", "happy", 1800);
});
$("snooze").addEventListener("click", () => {
  if (!koharu || paused) return knock("Okay, 5 more minutes. I'll come right back.");
  knock("Okay, 5 more minutes. (On this page that's 5 seconds.)");
  koharu.comeBack(5, () => knock("Knock, knock! Your 5 minutes are up."));
});

// ---- stopping all movement ----
function setPaused(value) {
  paused = value;
  $("pausetext").textContent = paused ? "Let Koharu move" : "Pause Koharu";
  $("pauseicon").setAttribute("d", paused ? "M4 2l10 6-10 6z" : "M3 2h4v12H3zM9 2h4v12H9z");
  koharu?.pause(paused);
  clearTimeout(timer);
  if (!paused) timer = setTimeout(move, 4000);
}
$("pause").addEventListener("click", () => setPaused(!paused));
$("pause").hidden = reduced.matches;
setPaused(reduced.matches);
reduced.addEventListener("change", () => {
  $("pause").hidden = reduced.matches;
  setPaused(reduced.matches);
  if (!reduced.matches) return bringToLife();
  koharu?.stop();
  koharu = null;
});

// ---- the moving Koharu: about 2 MB, so only after the first picture, and only where she runs well ----
const force = new URLSearchParams(location.search).get("live") === "force"; // for trying her without a graphics card
let coming = false;
function canMove() {
  if (reduced.matches || !("DecompressionStream" in window)) return false;
  if (force) return true;
  const line = navigator.connection;
  if (line?.saveData || /2g|3g/.test(line?.effectiveType ?? "")) return false;
  const gl = document.createElement("canvas").getContext("webgl2", { failIfMajorPerformanceCaveat: true });
  if (!gl) return false;
  // Without a graphics card some browsers let the processor do the drawing, and say so only here.
  const info = gl.getExtension("WEBGL_debug_renderer_info");
  const card = String(gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
  gl.getExtension("WEBGL_lose_context")?.loseContext();
  return !/swiftshader|llvmpipe|softpipe|software|basic render/i.test(card);
}
async function bringToLife(loaded) {
  if (koharu || coming || !canMove()) return;
  coming = true;
  try {
    const { start } = await import("./live/koharu.min.js");
    const live = await start("live/koharu.bin", { force, gaveUp: () => (koharu = null), loaded });
    if (reduced.matches) return live.stop();
    koharu = live;
    koharu.pause(paused);
    temper(chosen);
    koharu.hide(answers[asked][0] === "hide");
    koharu.say("stand", answers[asked][1], answers[asked][2]); // as soon as she is in view
  } finally {
    coming = false;
  }
}

// ---- the loading screen: how much of the page, and of her, is really there ----
const LONGEST_MS = 5000; // nobody waits longer than this; what is missing comes in behind
const SHORTEST_S = 1.1; // so that the count can be seen
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
function arrive() {
  const loader = $("loader");
  const root = document.documentElement;
  const rest = [...document.body.children].filter((el) => el !== loader);
  loader.classList.add("on");
  root.classList.add("loading");
  for (const el of rest) el.inert = true;
  for (const event of ["wheel", "touchmove"]) loader.addEventListener(event, (e) => e.preventDefault(), { passive: false });

  const she = canMove();
  let page = 0;
  let her = 0;
  const first = [
    ...["300 20px Outfit", "400 20px Outfit", "400 17px Manrope", "600 18px Fredoka"].map((font) => document.fonts.load(font)),
    poses[0].decode(),
  ].map((thing) => Promise.resolve(thing).catch(() => {}).then(() => (page += 0.2)));
  Promise.all(first)
    .then(() => she && bringToLife((part) => (her = part * 0.85)))
    .then(() => she && wait(150)) // her first drawing
    .catch(() => {}) // the pictures stay
    .then(() => (page = her = 1));

  let shown = 0;
  let last = performance.now();
  requestAnimationFrame(function count(now) {
    const dt = Math.min(0.05, Math.max(0, (now - last) / 1000));
    last = now;
    const real = now > LONGEST_MS ? 1 : she ? page * 0.3 + her * 0.7 : page;
    shown = Math.min(shown + dt / SHORTEST_S, Math.max(shown, real));
    const percent = shown > 0.999 ? 100 : Math.floor(shown * 100);
    $("count").textContent = `${percent}%`;
    $("loaded").value = percent;
    if (percent < 100) return requestAnimationFrame(count);
    setTimeout(() => {
      root.classList.remove("loading");
      for (const el of rest) el.inert = false;
      intro(loader, root).finally(() => {
        root.classList.remove("arriving");
        loader.remove();
      });
    }, 220);
  });
}

/** The paper lifts, the name flies to its place in the corner, and the page comes up to meet it. */
function intro(loader, root) {
  if (reduced.matches || scrollY > innerHeight / 2) return loader.animate({ opacity: [1, 0] }, 300).finished;
  const go = (what, frames, delay, duration, easing = OUT) => {
    for (const el of typeof what === "string" ? document.querySelectorAll(what) : [what]) el.animate(frames, { delay, duration, easing, fill: "backwards" });
  };
  const up = (px) => ({ opacity: [0, 1], translate: [`0 ${px}px`, "0 0"] });
  const from = $("word").getBoundingClientRect();
  const to = $("name").getBoundingClientRect();
  root.classList.add("arriving");
  const lift = { duration: 1150, easing: "cubic-bezier(.76,0,.2,1)", fill: "forwards" };
  $("count").animate({ opacity: [1, 0], translate: ["0 0", "0 -14px"] }, { duration: 260, fill: "forwards" });
  loader.querySelector(".paper").animate({ transform: ["none", "translateY(-106%)"] }, lift);
  const flight = $("word").animate({ transform: ["none", `translate(${to.left - from.left}px,${to.top - from.top}px) scale(${to.width / from.width})`] }, lift);
  document.querySelectorAll(".clouds path").forEach((cloud, i) => go(cloud, { transform: [`translateY(${150 + i * 90}px)`, "none"] }, 380, 1700 + i * 150));
  go(".hero .window", { translate: ["0 55vh", "0 0"] }, 380, 1500);
  document.querySelectorAll(".hero .inside>*").forEach((el, i) => go(el, up(34), 760 + i * 90, 1000));
  go(".hero .perch", { opacity: [0, 1, 1], translate: ["0 -70px", "0 0", "0 0"] }, 900, 900, "cubic-bezier(.3,1.3,.5,1)");
  go("#says", { scale: [0, 1], transformOrigin: ["100% 100%", "100% 100%"] }, 1500, 550, "cubic-bezier(.3,1.5,.5,1)");
  go("#burger", { scale: [0, 1] }, 950, 600, "cubic-bezier(.3,1.4,.5,1)");
  go("#pause", up(20), 1500, 600);
  setTimeout(() => koharu?.react("perch", "happy", 1400), 1500);
  return flight.finished;
}
arrive();

// ---- the download, as soon as there is one ----
async function findDownload() {
  const response = await fetch("https://api.github.com/repos/sphereto/DeskMuse/releases?per_page=5");
  if (!response.ok) return;
  for (const release of await response.json()) {
    const file = release.assets.find((asset) => asset.name.endsWith("-setup.exe"));
    if (!file || !file.browser_download_url.startsWith("https://github.com/sphereto/DeskMuse/")) continue;
    for (const id of ["get", "get2"]) {
      $(id).href = file.browser_download_url;
      $(id).textContent = "Download for Windows";
    }
    $("getnote").textContent = `Version ${release.tag_name.replace(/^v/, "")}, ${Math.round(file.size / 1e6)} MB. An early version, so expect rough edges.`;
    const hash = /^sha256:([0-9a-f]{64})$/.exec(file.digest ?? "");
    if (hash) {
      $("hash").textContent = hash[1];
      $("sum").hidden = false;
    }
    return;
  }
}
findDownload().catch(() => {}); // the link to GitHub stays
