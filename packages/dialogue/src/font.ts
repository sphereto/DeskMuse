/// <reference types="vite/client" />
// The bundled rounded typeface (Fredoka SemiBold, SIL Open Font License; see fonts/fredoka.LICENSE.txt).

import latin from "./fonts/fredoka-latin-600-normal.woff2";
import latinExt from "./fonts/fredoka-latin-ext-600-normal.woff2";

let loading: Promise<void> | null = null;

/** Data URLs are decoded here, so a strict content security policy does not need to allow them for fonts. */
function source(url: string): string | ArrayBuffer {
  if (!url.startsWith("data:")) return `url(${JSON.stringify(url)})`;
  const raw = atob(url.slice(url.indexOf(",") + 1));
  return Uint8Array.from(raw, (c) => c.charCodeAt(0)).buffer;
}

export function loadDialogueFont(): Promise<void> {
  loading ??= (async () => {
    const faces = [
      new FontFace("DeskMuse Bubble", source(latin), {
        weight: "600",
        unicodeRange: "U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+2000-206F, U+20AC, U+2122",
      }),
      new FontFace("DeskMuse Bubble", source(latinExt), {
        weight: "600",
        unicodeRange: "U+0100-02BA, U+1E00-1E9F, U+1EF2-1EFF, U+20A0-20C0",
      }),
    ];
    for (const face of faces) document.fonts.add(face);
    await Promise.all(faces.map((f) => f.load())).catch((error) => console.warn("dialogue font not loaded", error));
  })();
  return loading;
}
