import type { ClipSlot } from "./clips";
import { createHost, type Host } from "./host";
import { PlaceholderCharacter } from "./placeholder";
import { resolveQuality } from "./presets";
import { Stage } from "./stage";
import { VrmCharacter } from "./vrm";
import type { Character } from "./character";
import "./floating/characterMenu";

async function main(): Promise<void> {
  const host = await createHost();
  const options = await host.options();
  // Anything that goes wrong should reach the terminal, because the Stage window shows no console.
  window.addEventListener("error", (e) => host.log(`error: ${e.message}`));
  window.addEventListener("unhandledrejection", (e) => host.log(`unhandled rejection: ${String(e.reason)}`));
  host.log(`renderer started (${navigator.userAgent})`);
  const canvas = document.getElementById("stage") as HTMLCanvasElement;
  const debugCanvas = document.getElementById("debug") as HTMLCanvasElement;
  if (!options.debug) debugCanvas.remove();

  let stage: Stage;
  try {
    stage = new Stage({
      canvas,
      debugCanvas: options.debug ? debugCanvas : null,
      host,
      quality: resolveQuality(options.quality),
      floorMarginPx: options.floorMarginPx,
      size: options.size,
      idlePreview: options.idlePreview,
      logLoad: options.logLoad,
    });
  } catch (error) {
    host.log(`could not start WebGL: ${String(error)}`);
    throw error;
  }

  const character = (await loadCharacter(host)) ?? new PlaceholderCharacter();
  host.log(`character: ${character.label}`);
  stage.setCharacter(character);
  await loadClips(host, character);
  watchCharacter(host, stage, character);
  // The first frame is drawn at once (the window stays hidden until it exists). She is invisible until the engine
  // says where she is, so she appears in the right place rather than jumping into it.
  stage.start();
  await stage.attachToEngine();
}

/**
 * Puts the animation clips into their slots. A file that cannot be used is reported and skipped. Returns where the
 * clip called `find` went.
 */
async function loadClips(host: Host, character: Character, find?: string): Promise<{ slot: ClipSlot; variant: number } | null> {
  let found: { slot: ClipSlot; variant: number } | null = null;
  for (const { slot, name } of await host.listClips()) {
    try {
      const variant = await character.addClip(slot, await host.loadClip(name));
      host.log(`clip loaded: ${name} (${character.clipSeconds(slot, variant)?.toFixed(1)} s)`);
      if (name === find) found = { slot, variant };
    } catch (error) {
      host.log(`clip ${name} was not used: ${String(error)}`);
      if (name === find) host.clipFailed(name, error instanceof Error ? error.message : String(error));
    }
  }
  return found;
}

/** Loads the model she wears. One that cannot be shown is reported, and the look before it is tried. */
async function loadCharacter(host: Host): Promise<Character | null> {
  // The user's file, the one before it, and the built-in one.
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      const bytes = await host.loadModel();
      return bytes ? await VrmCharacter.fromBuffer(bytes) : null;
    } catch (error) {
      host.log(`model could not be loaded: ${String(error)}`);
      if (!(await host.characterFailed(String(error)))) return null;
    }
  }
  return null;
}

/** Changes her model or her clips while she is on screen. She keeps the old model until the new one is ready. */
function watchCharacter(host: Host, stage: Stage, wearing: Character): void {
  // One at a time, so files dropped in quick succession cannot finish in the wrong order.
  let queue: Promise<void> = Promise.resolve();
  const next = (change: () => Promise<void>): void => {
    queue = queue.then(change).catch((error) => host.log(`could not change her: ${String(error)}`));
  };
  host.onCharacter(() =>
    next(async () => {
      const character = await loadCharacter(host);
      if (!character) return;
      await loadClips(host, character);
      stage.setCharacter(character);
      wearing = character;
      host.log(`character: ${character.label}`);
    }),
  );
  host.onClips((name) =>
    next(async () => {
      wearing.clearClips();
      stage.clipsReplaced();
      const added = await loadClips(host, wearing, name);
      if (added) stage.showClip(added.slot, added.variant);
    }),
  );
}

main().catch((error) => console.error("Stage failed to start:", error));
