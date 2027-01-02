import { describe, expect, it } from "vitest";
import { loadLook } from "./wear";

/** `files` are the user's, newest first; a name starting with "bad" cannot be shown, and null cannot be read. */
function wardrobe(files: (string | null)[], koharu: string[] = ["koharu"]) {
  const asked: string[] = [];
  const host = {
    log: () => {},
    async loadModel(builtIn: boolean) {
      const name = builtIn || files.length === 0 ? (koharu.length > 1 ? koharu.shift()! : koharu[0]!) : files[0]!;
      asked.push(String(name));
      if (name === null) throw new Error("cannot read");
      return new TextEncoder().encode(name).buffer as ArrayBuffer;
    },
    async characterFailed() {
      return files.shift() !== undefined;
    },
  };
  const parse = async (bytes: ArrayBuffer) => {
    const name = new TextDecoder().decode(bytes);
    if (name.startsWith("bad")) throw new Error("not a model");
    return name;
  };
  return { asked, load: () => loadLook(host, parse, async () => {}) };
}

describe("what she wears", () => {
  it("is the user's file when it works", async () => {
    expect(await wardrobe(["miku"]).load()).toBe("miku");
    expect(await wardrobe([]).load()).toBe("koharu");
  });

  it("goes back through the files, and ends with her own look", async () => {
    expect(await wardrobe(["bad", "miku"]).load()).toBe("miku");
    expect(await wardrobe(["bad", "bad too"]).load()).toBe("koharu");
    expect(await wardrobe([null]).load()).toBe("koharu");
  });

  it("is her own look even when a bad file cannot be put aside", async () => {
    const stuck = { log: () => {}, loadModel: async (own: boolean) => new ArrayBuffer(own ? 1 : 0), characterFailed: () => Promise.reject(new Error("locked")) };
    const parse = async (bytes: ArrayBuffer) => {
      if (!bytes.byteLength) throw new Error("not a model");
      return "koharu";
    };
    expect(await loadLook(stuck, parse, async () => {})).toBe("koharu");
  });

  it("tries her own look twice, and then gives up rather than showing something else", async () => {
    expect(await wardrobe([], ["bad once", "bad twice", "koharu"]).load()).toBe("koharu");
    const nothing = wardrobe(["bad"], ["bad koharu"]);
    expect(await nothing.load()).toBeNull();
    expect(nothing.asked.length).toBeLessThan(6);
  });
});
