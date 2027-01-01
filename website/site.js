"use strict";
const $ = (id) => document.getElementById(id);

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
choices($("chips"), answers.map(([ask]) => ask), (i) => {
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
  $("mood").textContent = moods[i][1];
  temper(i);
});

// ---- sitting on the window: she moves now and then, and when poked ----
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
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

// ---- the moving Koharu: about 2 MB, so only after the page is there, and only where she runs well ----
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
async function bringToLife() {
  if (koharu || coming || !canMove()) return;
  coming = true;
  try {
    const { start } = await import("./live/koharu.min.js");
    const live = await start("live/koharu.bin", { force, gaveUp: () => (koharu = null) });
    if (reduced.matches) return live.stop();
    koharu = live;
    koharu.pause(paused);
    temper(chosen);
  } finally {
    coming = false;
  }
}
const begin = () => bringToLife().catch(() => {}); // the pictures stay
addEventListener("load", () => ("requestIdleCallback" in window ? requestIdleCallback(begin, { timeout: 3000 }) : setTimeout(begin, 500)));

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
