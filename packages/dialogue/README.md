# @companion/dialogue

MiSide-inspired dialogue text for a three.js character. Chunky 3D letters type out on a gentle curve beside her, move
with her mood, then drop word by word, bounce, pile up on whatever is below and fade. Independent of VRM and of the
DeskMuse app.

```ts
import { DialogueSystem, createBlip } from "@companion/dialogue";

const blip = createBlip({ voice: "droplet" });   // droplet, mochi, marimba, bell, or { url }
const dialogue = new DialogueSystem(scene, { onBlip: blip });
window.addEventListener("pointerdown", () => blip.unlock(), { once: true });

dialogue.say("[happy] You're back! [shy] Um, I missed you.");
const reply = dialogue.begin();                  // live streaming
reply.push("[exc"); reply.push("ited] We did it!"); reply.end();

// every frame
dialogue.update({ dt, camera, viewport: { width, height }, head, obstacles, floorY, surfaces });
renderer.render(scene, camera);
dialogue.render(renderer, camera);               // text is drawn over the scene
```

`floorY` and `surfaces` (`{ left, right, y }`) are CSS px from the top-left.

## Moods

Tags: `[neutral] [happy] [excited] [sad] [angry] [shy] [surprised]` (also `[mood:sad]`). Tell your AI to start a
reply with one, and it may change mood mid-reply. Untagged text is guessed from clear punctuation only
(`mood.guess: false` turns that off). Colors, movement, typing speed, blip pitch and fall are set in `src/moods.ts`.

## Emphasis and reactions

- `*word*` makes a word bigger and throbbing, with a higher blip.
- `dialogue.reaction` gives `glance` (a world point to look at as words drop, at most every 6 s) and `jolt` (0 to 1
  at an angry or surprised line). The host applies them to the character; see `demo/main.ts`.
- `blip.land(speed)` and `blip.pop()` are the landing and popping sounds; wire them to `onLand` and `onPop`.

## Behaviour

- `fall.style` picks the exit: `mood` (default, see `MOOD_EXITS`), `fall`, `scatter`, `float`, `pop` or `fade`.
- `fall.landing: "flat"` (default) lays words on their backs on a floor with depth (`fall.floorDepthEm`); `"pile"`
  props them up and stacks them.
- Words drop where they are, collide on the way down and can overlap. A landed word never slides to a new spot.
- Words stack at most `fall.maxStack` high; past that they overlap.
- One line stands beside her at a time, at most `maxLines` rows. It starts to drop after reading time
  (`lifetime`), and the next line then begins.
- `say(text, { interrupt: true })` drops the current line at once. `holdSeconds` overrides the reading time.
- Fallen words lie for `fall.restSeconds`, at most `fall.maxWords` of them. If a surface moves away they fall again.
- `busy` is false once everything left is lying still.
- All other settings are in `src/config.ts`; `configure()` changes them live (letter thickness and outline widths
  only before the first letter is built).

## How it works

Each character is drawn once to a small canvas at three thicknesses, traced and extruded into a cached 3D
geometry. Letters on screen are instances of those, so a frame only writes transforms and colors. Physics is a
small 2D rigid-body solver per word.

## Limits

- Emoji are dropped. The bundled font (Fredoka, OFL) covers Latin; other scripts use system fonts.
- Words overlap in a crowded pile; newer ones are drawn on top.
- In a very narrow viewport the text shrinks to 70% and can then overlap her.

## Commands

```
pnpm --filter @companion/dialogue test
pnpm --filter @companion/dialogue typecheck
pnpm --filter @companion/dialogue dev
pnpm --filter @companion/dialogue build:demo && python3 packages/dialogue/demo/build-single.py
```
