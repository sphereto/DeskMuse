import type { Host } from "./host";

/** What is needed from the host to dress her. */
type Wardrobe = Pick<Host, "loadModel" | "characterFailed" | "log">;

/** Her own look gets a second try, in case the PC was only short of memory for a moment. */
const RETRY_MS = 1500;

/**
 * Loads the model she wears: the user's file, the one they had before it, and then always the one she came with.
 * Null means that even her own could not be shown. Nothing ever stands in for her.
 */
export async function loadLook<T>(
  host: Wardrobe,
  parse: (bytes: ArrayBuffer) => Promise<T>,
  pause: (ms: number) => Promise<void> = (ms) => new Promise((done) => setTimeout(done, ms)),
): Promise<T | null> {
  const attempt = async (builtIn: boolean): Promise<{ look: T } | { error: string }> => {
    try {
      return { look: await parse(await host.loadModel(builtIn)) };
    } catch (error) {
      host.log(`model could not be loaded: ${String(error)}`);
      return { error: String(error) };
    }
  };
  for (let tries = 0; tries < 2; tries++) {
    const result = await attempt(false);
    if ("look" in result) return result.look;
    if (!(await host.characterFailed(result.error).catch(() => false))) break;
  }
  for (let tries = 0; tries < 2; tries++) {
    if (tries > 0) await pause(RETRY_MS);
    const result = await attempt(true);
    if ("look" in result) return result.look;
  }
  return null;
}
