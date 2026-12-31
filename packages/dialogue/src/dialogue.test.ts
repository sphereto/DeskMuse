import { describe, expect, it } from "vitest";
import { parseEmphasis } from "./emphasis";
import { Reactor } from "./reaction";
import { area, simplify, traceContours } from "./glyphs";
import { guessMood, parseMoods } from "./moods";
import { airExit, arcOut, popScale, readingSeconds } from "./motion";
import { halfExtents, step, type Body, type World } from "./physics";
import { blockX, chooseSide, extents, type SideInput } from "./placement";
import { letterSemitones } from "./sound";
import { Revealer, characters, isBlipWorthy, layoutText, releasedCount } from "./stream";

const measure = (s: string) => characters(s).length;

describe("streaming", () => {
  it("never moves released words when more text arrives", () => {
    const text = "I can remind you a bit before, if you like to.";
    const final = layoutText(characters(text), 11, measure).glyphs;
    for (let n = 1; n <= text.length; n++) {
      const chars = characters(text.slice(0, n));
      layoutText(chars.slice(0, releasedCount(chars, false)), 11, measure).glyphs.forEach((g, i) => {
        expect([g.line, g.x]).toEqual([final[i]!.line, final[i]!.x]);
      });
    }
  });

  it("blips for letters and digits only and rests after a sentence", () => {
    expect([" ", ".", "!", "~"].some(isBlipWorthy)).toBe(false);
    const reveal = new Revealer();
    const pace = { charsPerSecond: 10, sentencePause: 0.5, clausePause: 0.2 };
    const chars = characters("a. b");
    reveal.step(0.01, chars, 4, pace);
    reveal.step(0.1, chars, 4, pace);
    expect(reveal.step(0.3, chars, 4, pace)).toEqual([]);
  });
});

describe("mood tags", () => {
  it("removes tags and records where each mood starts", () => {
    expect(parseMoods("[happy] Hi! [mood:sad] Bye.", true)).toEqual({
      text: "Hi! Bye.",
      marks: [{ at: 0, mood: "happy" }, { at: 4, mood: "sad" }],
    });
  });

  it("holds back a half-received tag and leaves other brackets alone", () => {
    const stream = "Hello [excited] there";
    for (let n = 1; n <= stream.length; n++) {
      expect("Hello there".startsWith(parseMoods(stream.slice(0, n), false).text)).toBe(true);
    }
    expect(parseMoods("see [1] and [note", false).text).toBe("see [1] and [note");
  });

  it("guesses only from clear signs", () => {
    expect(guessMood("What?!")).toBe("surprised");
    expect(guessMood("Oh...")).toBe("sad");
    expect(guessMood("The meeting is at ten.")).toBe("neutral");
  });
});

describe("falling words", () => {
  const body = (over: Partial<Body> = {}): Body => ({
    x: 0, y: 3, angle: 0.5, vx: 0.2, vy: 0.3, spin: 2, halfW: 0.2, halfH: 0.07, resting: false, calm: 0, aim: 0, ...over,
  });
  const world: World = { gravity: 4, floor: 0, surfaces: [], walls: { left: -2, right: 2 } };
  const run = (b: Body, w: World, piles: Body[] = [], seconds = 6) => {
    for (let t = 0; t < seconds; t += 1 / 120) step(b, 1 / 120, w, piles);
    return b;
  };

  it("bounces, then lies flat on the floor", () => {
    const b = run(body(), world);
    expect(b.resting).toBe(true);
    expect(b.y - halfExtents(b).y).toBeCloseTo(0, 2);
    expect(Math.abs(b.angle)).toBeLessThan(0.15);
  });

  it("lands on a ledge from above, never from below, and falls again when it goes", () => {
    const ledge: World = { ...world, surfaces: [{ left: -1, right: 1, y: 1 }] };
    const b = run(body(), ledge);
    expect(b.y).toBeGreaterThan(1);
    expect(run(body({ y: 0.5 }), ledge).y).toBeLessThan(0.5);
    step(b, 1 / 120, world, []);
    expect(b.resting).toBe(false);
    expect(run(b, world).y).toBeLessThan(0.2);
  });

  it("never moves a landed word, even when the word under it has gone", () => {
    const first = run(body({ angle: 0, spin: 0, vx: 0 }), world);
    const second = body({ angle: 0, spin: 0, vx: 0 });
    run(second, world, [first, second]);
    const beside = run(body({ x: 0.05, angle: 0, spin: 0, vx: 0 }), world);
    const before = [first, second, beside].map((b) => [b.x, b.y]);
    for (const b of [second, beside]) run(b, world, [b], 2);
    expect([first, second, beside].map((b) => [b.x, b.y])).toEqual(before);
    expect(second.resting).toBe(true);
  });

  it("never stacks above the pile limit", () => {
    const capped: World = { ...world, maxPile: 0.12 };
    const piles: Body[] = [];
    for (let i = 0; i < 6; i++) {
      const b = body({ angle: 0, spin: 0, vx: 0 });
      piles.push(b);
      run(b, capped, piles);
    }
    expect(Math.max(...piles.map((p) => p.y))).toBeLessThan(0.07 + 0.12 + 0.02);
  });

  it("piles on a resting word", () => {
    const first = run(body({ angle: 0, spin: 0, vx: 0 }), world);
    const second = body({ angle: 0, spin: 0, vx: 0 });
    run(second, world, [first, second]);
    expect(second.y).toBeGreaterThan(first.y + 0.05);
  });
});

describe("letters", () => {
  it("traces a ring into an outer loop and a hole", () => {
    const size = 40;
    const alpha = new Uint8ClampedArray(size * size);
    for (let y = 0; y < size; y++)
      for (let x = 0; x < size; x++) {
        const r = Math.hypot(x - 20, y - 20);
        if (r < 15 && r > 6) alpha[y * size + x] = 255;
      }
    const loops = traceContours(alpha, size, size).map((l) => simplify(l, 0.7));
    expect(loops).toHaveLength(2);
    const areas = loops.map(area).sort((a, b) => Math.abs(b) - Math.abs(a));
    expect(Math.abs(areas[0]!)).toBeGreaterThan(600);
    expect(Math.sign(areas[0]!)).not.toBe(Math.sign(areas[1]!));
    expect(loops[0]!.length).toBeLessThan(40);
  });

  it("pops from nothing to full size, reads at a comfortable pace and bows in the middle", () => {
    expect(popScale(0, 1)).toBe(0);
    expect(popScale(1.5, 2)).toBeCloseTo(1, 2);
    expect(readingSeconds(5, 1, 0.25, 8)).toBe(2.25);
    expect(readingSeconds(100, 1, 0.25, 8)).toBe(8);
    expect(arcOut(1, 3, 1)).toBe(1);
    expect(arcOut(0, 3, 1)).toBe(0);
    expect(letterSemitones("a")).toBe(letterSemitones("A"));
  });
});

describe("exits through the air", () => {
  it("start where the word was and end invisible", () => {
    for (const style of ["float", "pop", "fade"] as const) {
      const start = airExit(style, 0, 0);
      expect([start.x, start.y, start.scale, start.alpha]).toEqual([0, expect.closeTo(0), 1, 1]);
      const end = airExit(style, 5, 0);
      expect(end.done).toBe(true);
      expect(end.alpha).toBeCloseTo(0);
    }
  });
});

describe("emphasis", () => {
  const strongWords = (s: string, finished = true) => {
    const r = parseEmphasis(s, finished);
    return [r.text, r.text.split("").filter((_, i) => r.strong[i]).join("")];
  };

  it("strips paired asterisks and leaves sums alone", () => {
    expect(strongWords("I *really* mean it")).toEqual(["I really mean it", "really"]);
    expect(strongWords("**so** good")).toEqual(["so good", "so"]);
    expect(strongWords("5 * 3 = 15")).toEqual(["5 * 3 = 15", ""]);
    expect(strongWords("a *lone star")).toEqual(["a *lone star", ""]);
  });

  it("never shows an asterisk while a stressed word is streaming", () => {
    const stream = "I *really* mean it";
    for (let n = 1; n <= stream.length; n++) {
      expect("I really mean it".startsWith(parseEmphasis(stream.slice(0, n), false).text)).toBe(true);
    }
  });

  it("gives stressed letters more room", () => {
    const layout = layoutText(characters("ab cd"), 20, measure, (i) => (i > 2 ? 2 : 1));
    expect(layout.glyphs.map((g) => g.x)).toEqual([0, 1, 2, 3, 5]);
    expect(layout.lineWidths).toEqual([7]);
  });
});

describe("reactions", () => {
  it("glances once, then not again for a while, and jolts briefly", () => {
    const reactor = new Reactor();
    reactor.dropped({ x: 1, y: 0, z: 0 });
    reactor.tick(0.7);
    expect(reactor.state.glance?.weight).toBeCloseTo(1);
    reactor.tick(2);
    reactor.dropped({ x: 2, y: 0, z: 0 });
    reactor.tick(0.5);
    expect(reactor.state.glance).toBeNull();
    reactor.startled();
    reactor.tick(0.1);
    expect(reactor.state.jolt).toBeGreaterThan(0.5);
    reactor.tick(1);
    expect(reactor.state.jolt).toBe(0);
  });
});

describe("placement", () => {
  const input = (headX: number): SideInput => ({
    headX, extent: { left: 40, right: 40 }, viewportWidth: 1000, gap: 10, margin: 10, width: 200,
  });

  it("stays beside her, picks the side with room and does not flicker", () => {
    expect(chooseSide(input(200), "auto", null, "right")).toBe("right");
    expect(chooseSide(input(900), "auto", "right", "right")).toBe("left");
    expect(chooseSide({ ...input(197), viewportWidth: 390 }, "auto", "right", "left")).toBe("right");
    expect(blockX(input(500), "left", 200)).toBe(250);
    expect(extents(500, 30, [{ left: 500, right: 640, top: 0, bottom: 9 }], { top: 0, bottom: 9 }).right).toBe(140);
  });
});
