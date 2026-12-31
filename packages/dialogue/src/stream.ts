// Incremental text: splitting into characters, wrapping it so earlier words never move, and pacing the reveal.

export interface Glyph {
  char: string;
  /** Line number from the start of the reply. */
  line: number;
  /** Left edge within its line, em. */
  x: number;
  width: number;
}

export interface Layout {
  glyphs: Glyph[];
  /** Width of each line, em. */
  lineWidths: number[];
}

type Segmenter = { segment(s: string): Iterable<{ segment: string }> };
const SegmenterClass = (Intl as unknown as { Segmenter?: new () => Segmenter }).Segmenter;
const segmenter = SegmenterClass ? new SegmenterClass() : null;

/** User-visible characters, so an emoji or an accented letter is revealed whole. */
export function characters(text: string): string[] {
  return segmenter ? Array.from(segmenter.segment(text), (s) => s.segment) : Array.from(text);
}

/** Letters and digits make a sound; spaces, punctuation and symbols are silent. */
export function isBlipWorthy(char: string): boolean {
  return /[\p{L}\p{N}]/u.test(char);
}

const BREAKABLE = /[\u2E80-\u9FFF\uF900-\uFAFF\uAC00-\uD7AF\uFF00-\uFF60]/;
const isSpace = (c: string) => c !== "\n" && c !== "\r\n" && /^\s+$/.test(c);
const isBreak = (c: string) => c === "\n" || c === "\r\n";

/** How many characters may be revealed: everything up to the last complete word. */
export function releasedCount(chars: string[], finished: boolean): number {
  if (finished) return chars.length;
  for (let i = chars.length - 1; i >= 0; i--) {
    const c = chars[i]!;
    if (isSpace(c) || isBreak(c) || BREAKABLE.test(c)) return i + 1;
  }
  return 0;
}

/**
 * Greedy word wrap. Adding text at the end never changes the lines already filled (except the word still being
 * typed, which `releasedCount` holds back). Spaces take no glyph at a line start.
 */
export function layoutText(
  chars: string[],
  maxWidth: number,
  measure: (s: string) => number,
  /** Larger than 1 for characters drawn bigger, so they get the room they need. */
  scale: (index: number) => number = () => 1,
): Layout {
  const glyphs: Glyph[] = [];
  const lineWidths: number[] = [0];
  let line = 0;
  let lineText = "";
  let end = 0;
  const newLine = () => {
    line++;
    lineText = "";
    end = 0;
    lineWidths.push(0);
  };
  const advance = (char: string, index: number) =>
    (measure(lineText + char) - (lineText ? measure(lineText) : 0)) * scale(index);
  const put = (char: string) => {
    const x = end;
    const width = advance(char, glyphs.length);
    lineText += char;
    end += width;
    glyphs.push({ char, line, x, width });
    if (!isSpace(char)) lineWidths[line] = end;
  };
  /** A character that takes no room but keeps indices equal to the input's. */
  const skip = (char: string) => glyphs.push({ char, line, x: lineWidths[line]!, width: 0 });

  let i = 0;
  while (i < chars.length) {
    const c = chars[i]!;
    if (isBreak(c)) {
      skip(c);
      if (lineText) newLine();
      i++;
    } else if (isSpace(c)) {
      if (lineText) put(" ");
      else skip(c);
      i++;
    } else {
      let j = i + 1;
      if (!BREAKABLE.test(c)) while (j < chars.length && !/^\s+$/.test(chars[j]!) && !BREAKABLE.test(chars[j]!)) j++;
      const word = chars.slice(i, j);
      const wordWidth = (measure(lineText + word.join("")) - (lineText ? measure(lineText) : 0)) * scale(i);
      if (lineText && end + wordWidth > maxWidth) newLine();
      for (const char of word) {
        if (lineText && end + advance(char, glyphs.length) > maxWidth) newLine(); // a word longer than a whole line
        put(char);
      }
      i = j;
    }
  }
  return { glyphs, lineWidths };
}

/** Decides when the next character appears. */
export class Revealer {
  count = 0;
  private wait = 0;

  /** Returns the indices revealed during this step. */
  step(
    dt: number,
    chars: string[],
    available: number,
    pace: { charsPerSecond: number; sentencePause: number; clausePause: number },
  ): number[] {
    const shown: number[] = [];
    this.wait -= dt;
    while (this.wait <= 0 && this.count < available) {
      const i = this.count++;
      const char = chars[i]!;
      shown.push(i);
      // A long backlog (text that arrived all at once) is read out a little faster.
      const hurry = available - this.count > 90 ? 1.5 : 1;
      let delay = 1 / (pace.charsPerSecond * hurry);
      const next = chars[i + 1];
      if (next === undefined || /\s/.test(next)) {
        if (/[.!?…。！？]/.test(char)) delay += pace.sentencePause;
        else if (/[,;:、，]/.test(char)) delay += pace.clausePause;
      }
      this.wait += delay;
    }
    // Time spent with nothing to show is not saved up and spent in a burst later.
    if (this.count >= available) this.wait = Math.max(this.wait, 0);
    return shown;
  }
}
