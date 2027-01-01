import { describe, expect, it } from "vitest";
import { wordsLayout } from "./website-words";

describe("where her words go on the website", () => {
  const phone = { width: 365, height: 517, x: 285, ground: 517, ledge: { left: 0, right: 206, top: 112 } };
  const desk = { width: 518, height: 540, x: 407, ground: 540, ledge: null };

  it("puts them above the list on a phone, over the full width", () => {
    const { size, gap, y, lines } = wordsLayout(phone);
    expect(phone.x - gap * size).toBeCloseTo(phone.width - 8);
    expect(y + (lines * 1.34 * size) / 2).toBeLessThan(phone.ledge.top);
  });

  it("puts them beside her on a computer", () => {
    const { gap, y, size } = wordsLayout(desk);
    expect(gap).toBeGreaterThan(0);
    expect(y).toBeLessThan(desk.height / 2);
    expect(size).toBeGreaterThan(20);
  });

  it("keeps them readable on the smallest phone", () => {
    expect(wordsLayout({ ...phone, width: 298, x: 228 }).size).toBeGreaterThanOrEqual(17);
  });
});
