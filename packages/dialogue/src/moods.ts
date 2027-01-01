// What each mood looks, moves and sounds like. Also the inline tags an AI can put in its text: "[happy] Hi!".

export const MOOD_NAMES = ["neutral", "happy", "excited", "sad", "angry", "shy", "surprised"] as const;
export type Mood = (typeof MOOD_NAMES)[number];

export interface MoodStyle {
  /** null keeps the theme's own colors. */
  colors: { face: string; blush: string; outline: string; rim: string } | null;
  /** Multiplies the typing speed. */
  speed: number;
  /** Semitones added to the blip. */
  pitch: number;
  /** How hard a letter overshoots as it pops in. */
  pop: number;
  size: number;
  /** Idle movement, em and radians. */
  bob: number;
  bobHz: number;
  /** Delay between neighbouring letters' bobs: a wave. */
  wave: number;
  shake: number;
  /** Letters sag and lean. */
  droop: number;
  /** Fall: multiplies gravity, the upward hop and the spin. */
  gravity: number;
  hop: number;
  spin: number;
}

const base: MoodStyle = {
  colors: null, speed: 1, pitch: 0, pop: 1, size: 1, bob: 0.028, bobHz: 0.55, wave: 0.55, shake: 0, droop: 0,
  gravity: 1, hop: 1, spin: 1,
};
const mood = (over: Partial<MoodStyle>): MoodStyle => ({ ...base, ...over });
const colors = (face: string, blush: string, outline: string, rim: string) => ({ face, blush, outline, rim });

export const MOODS: Record<Mood, MoodStyle> = {
  neutral: base,
  happy: mood({
    colors: colors("#ffffff", "#ffe6cf", "#e0677f", "#fff3ee"),
    speed: 1.08, pitch: 2, pop: 1.35, bob: 0.075, bobHz: 1.15, wave: 0.75, hop: 1.25,
  }),
  excited: mood({
    colors: colors("#fffdf2", "#ffe68a", "#e8742c", "#fff7e6"),
    speed: 1.3, pitch: 4, pop: 1.9, size: 1.08, bob: 0.1, bobHz: 1.9, wave: 0.9, hop: 1.6, spin: 1.5,
  }),
  sad: mood({
    colors: colors("#eef5ff", "#bcd3f5", "#4d6699", "#dde8fa"),
    speed: 0.68, pitch: -4, pop: 0.35, size: 0.95, bob: 0.022, bobHz: 0.28, wave: 0.3, droop: 1,
    gravity: 0.65, hop: 0.25, spin: 0.55,
  }),
  angry: mood({
    colors: colors("#fff6f2", "#ffc9bd", "#c4303f", "#ffe3de"),
    speed: 1.15, pitch: -2, pop: 2.1, size: 1.1, bob: 0, shake: 0.03, gravity: 1.45, hop: 0.7, spin: 1.3,
  }),
  shy: mood({
    colors: colors("#ffffff", "#ffd3e6", "#b96b9d", "#fff0f7"),
    speed: 0.8, pitch: 1, pop: 0.6, size: 0.9, bob: 0.018, bobHz: 0.8, shake: 0.007, droop: 0.35,
    gravity: 0.8, hop: 0.6, spin: 0.7,
  }),
  surprised: mood({
    colors: colors("#ffffff", "#cdf6ee", "#2f928e", "#e9fffb"),
    speed: 1.2, pitch: 5, pop: 2.4, size: 1.06, bob: 0.04, bobHz: 1.4, wave: 1.1, hop: 1.5, spin: 1.2,
  }),
};

const TAG = new RegExp(`\\[(?:mood:\\s*)?(${MOOD_NAMES.join("|")})\\] ?`, "gi");

/** Whether `tail` (starting with "[") could still grow into a tag. */
function partialTag(tail: string): boolean {
  const t = tail.slice(1).toLowerCase();
  if (t.includes("]")) return false;
  const name = t.replace(/^mood:\s*/, "");
  return "mood:".startsWith(t) || MOOD_NAMES.some((m) => m.startsWith(name));
}

/**
 * Removes mood tags and reports where each mood starts (an index into the clean text). A tag only half received is
 * held back until the stream says what it is. Other bracketed text is left alone.
 */
export function parseMoods(raw: string, finished: boolean): { text: string; marks: { at: number; mood: Mood }[] } {
  const open = raw.lastIndexOf("[");
  if (!finished && open >= 0 && partialTag(raw.slice(open))) raw = raw.slice(0, open);
  const marks: { at: number; mood: Mood }[] = [];
  let text = "";
  let last = 0;
  for (const match of raw.matchAll(TAG)) {
    text += raw.slice(last, match.index);
    marks.push({ at: text.length, mood: match[1]!.toLowerCase() as Mood });
    last = match.index + match[0].length;
  }
  return { text: text + raw.slice(last), marks };
}

/** A cautious guess for untagged text, from punctuation and a few clear signs only. */
export function guessMood(text: string): Mood {
  const t = text.trim();
  if (/(\?!|!\?)/.test(t)) return "surprised";
  if (/!!|^(yay|wow|yes)\b.*!/i.test(t)) return "excited";
  if (/\b(sorry|sad|miss(ed)? you)\b|:\(|(\.\.\.|…)$/i.test(t)) return "sad";
  if (/~|\b(hehe|haha|yay)\b|:\)|♪/i.test(t)) return "happy";
  if (/^(um+|uh+)\b/i.test(t)) return "shy";
  return "neutral";
}
