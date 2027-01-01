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

// ---- asking her: what the app answered, word for word ----
const answers = [
  ["what is 18 × 24?", "That's 432."],
  ["add milk to my list", "Added “milk” to your list."],
  ["I have a math exam tomorrow", "I'll remember your math exam. You've got this."],
  ["wake me up at 7", "I’ll wake you tomorrow at 7:00 AM. Leave the PC on and awake for me, okay?"],
  ["when I say study time, open notepad and set a timer for 25 minutes", "Got it! Say “study time” and I’ll do 2 things."],
  ["hide", "Hehe. Can you still see me?"],
];
choices($("chips"), answers.map(([ask]) => ask), (i) => {
  $("you").textContent = answers[i][0];
  $("reply").textContent = answers[i][1];
});

// ---- her personalities (characters/koharu/profile/temperaments.json, "work.break") ----
const moods = [
  ["Sweet", "You've been at it for a good while. Stretch a little, and drink some water?"],
  ["Tsundere", "How long are you going to sit there? Get up and stretch, dummy."],
  ["Cool", "You've worked a long time. Rest your eyes for a moment."],
  ["Shy", "Um... you've been working so long. Maybe... a small break?"],
  ["Lively", "Break time! Stand up, big stretch, ready, go!"],
];
choices($("moods"), moods.map(([name]) => name), (i) => ($("mood").textContent = moods[i][1]));

// ---- sitting on the window: she moves now and then, and when poked ----
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
const poses = [...document.querySelectorAll("#her img")];
const lines = { kick: "Hehe.", hum: "♪", stretch: "Mmm... that's better.", sit: "A seat with a view!" };
const order = ["kick", "sit", "stretch", "sit", "hum", "sit"];
let at = 0;
let timer = 0;
function move() {
  const pose = order[at++ % order.length];
  for (const img of poses) img.classList.toggle("on", img.dataset.pose === pose);
  $("says").textContent = lines[pose];
  clearTimeout(timer);
  if (!still) timer = setTimeout(move, pose === "sit" ? 7000 : 3000);
}
$("her").addEventListener("click", move);
if (!still) timer = setTimeout(move, 5000);

// ---- something is due ----
function knock(line) {
  $("duesays").textContent = line;
  const card = $("card");
  card.classList.remove("knock");
  void card.offsetWidth; // so that the animation starts over
  card.classList.add("knock");
}
$("done").addEventListener("click", () => knock("All done! Well done."));
$("snooze").addEventListener("click", () => knock("Okay, 5 more minutes. I'll come right back."));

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
    return;
  }
}
findDownload().catch(() => {}); // the link to GitHub stays
