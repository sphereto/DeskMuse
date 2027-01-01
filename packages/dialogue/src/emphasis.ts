// "*word*" marks a word she stresses. The asterisks are removed and the positions reported.

/** Longest stretch one pair of asterisks may cover. */
const LONGEST = 40;

/**
 * An opening asterisk touches the word after it and a closing one the word before, so "5 * 3" stays as written.
 * While the text is still arriving, an opener without its closer already counts, so no asterisk flashes on screen.
 */
export function parseEmphasis(text: string, finished: boolean): { text: string; strong: boolean[] } {
  let out = "";
  const strong: boolean[] = [];
  let open = false;
  const opens = (i: number) => {
    const next = text[i + 1];
    if ((i > 0 && /[\p{L}\p{N}]/u.test(text[i - 1]!)) || (next !== undefined && /[\s*]/.test(next))) return false;
    for (let j = i + 2; j < Math.min(text.length, i + LONGEST); j++) {
      if (text[j] === "*" && !/\s/.test(text[j - 1]!)) return true;
    }
    return !finished && text.length - i < LONGEST;
  };
  for (let i = 0; i < text.length; i++) {
    const c = text[i]!;
    if (c === "*") {
      // "**bold**" is the same as "*bold*".
      if (text[i - 1] === "*" && (open || /\*\*/.test(text.slice(i - 1, i + 1)))) continue;
      if (open && !/\s/.test(text[i - 1] ?? " ")) {
        open = false;
        continue;
      }
      if (!open && (opens(i) || (text[i + 1] === "*" && opens(i + 1)))) {
        open = true;
        continue;
      }
    }
    out += c;
    for (let k = 0; k < c.length; k++) strong.push(open);
  }
  return { text: out, strong };
}
