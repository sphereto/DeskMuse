import { describe, expect, it } from "vitest";
import { pictureWidth, sizeText } from "./squeeze";

describe("squeeze", () => {
  it("reads sizes the way the rest of the app does", () => {
    expect(sizeText(900 * 1024)).toBe("900 KB");
    expect(sizeText(2_516_582)).toBe("2.4 MB");
  });

  it("narrows the picture as her hands close", () => {
    expect(pictureWidth(-0.62)).toBeCloseTo(0.39);
    expect(pictureWidth(0.2)).toBeCloseTo(0.1);
  });
});
