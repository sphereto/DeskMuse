// Keeps the interface uniform: values live in tokens.css and everything else refers to them. See DESIGN.md.

import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const here = fileURLToPath(new URL(".", import.meta.url));
const read = (file: string): string => readFileSync(join(here, file), "utf8");

const files = [
  "base.css",
  ...readdirSync(here).filter((f) => f.endsWith(".svelte")),
  ...readdirSync(join(here, "ui")).map((f) => join("ui", f)),
];

/** The styling in a file: all of a .css file, or the <style> block of a component. */
function styles(file: string): string {
  const text = read(file);
  return file.endsWith(".css") ? text : (/<style>([\s\S]*)<\/style>/.exec(text)?.[1] ?? "");
}

const RULES: [string, RegExp][] = [
  ["a colour outside tokens.css", /#[0-9a-f]{3,8}\b|\b(rgb|hsl)a?\(/i],
  ["a font size that is not --text-*", /font-size:\s*\d/],
  ["a font weight that is not --weight-*", /font-weight:\s*\d+;/],
  ["a corner radius that is not --radius-*", /border-radius:[^;]*\d+px/],
];

describe("design rules", () => {
  it.each(files)("%s takes its values from the tokens", (file) => {
    const css = styles(file);
    for (const [name, pattern] of RULES) expect(pattern.exec(css)?.[0], `${file}: ${name}`).toBeUndefined();
  });

  it("uses no token that is not defined", () => {
    const defined = new Set([...read("tokens.css").matchAll(/(--[\w-]+):/g)].map((m) => m[1]));
    for (const file of files) {
      // A component may also set a property of its own from its markup, as style:--name.
      const own = new Set([...read(file).matchAll(/style:(--[\w-]+)/g)].map((m) => m[1]));
      for (const [, name] of styles(file).matchAll(/var\((--[\w-]+)/g)) {
        if (!own.has(name)) expect(defined, `${file}: ${name}`).toContain(name);
      }
    }
  });

  it("gives every colour a dark value", () => {
    const [light = "", dark = ""] = read("tokens.css").split("prefers-color-scheme: dark");
    const colours = (css: string): string[] => [...css.matchAll(/(--color-[\w-]+):/g)].map((m) => m[1]!).sort();
    expect(colours(dark)).toEqual(colours(light));
  });
});
