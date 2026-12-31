// Every tunable number. "em" means multiples of the on-screen font size, so things scale with the text.

import type { Mood } from "./moods";

export interface Theme {
  face: string;
  /** The bottom of each letter. */
  blush: string;
  outline: string;
  /** Thin outer edge, so text reads on any background. */
  rim: string;
}

export const THEMES = {
  sakura: { face: "#ffffff", blush: "#ffdcec", outline: "#a8467a", rim: "#fff5fa" },
  sky: { face: "#ffffff", blush: "#d6ebff", outline: "#4a72b8", rim: "#f3f9ff" },
  lavender: { face: "#ffffff", blush: "#e8ddff", outline: "#7a5cb4", rim: "#f8f5ff" },
  milk: { face: "#5a3552", blush: "#3d2139", outline: "#fffaf4", rim: "#d9a7c2" },
} satisfies Record<string, Theme>;

export type ThemeName = keyof typeof THEMES;
/**
 * How words leave. fall: drop, bounce and pile up. scatter: the same, letter by letter. float: rise like balloons.
 * pop: swell and burst. fade: sink gently and fade.
 */
export const EXIT_STYLES = ["fall", "scatter", "float", "pop", "fade"] as const;
export type ExitStyle = (typeof EXIT_STYLES)[number];

/** Used when the exit is "mood". */
export const MOOD_EXITS: Record<Mood, ExitStyle> = {
  neutral: "fall", happy: "float", excited: "scatter", sad: "fade", angry: "scatter", shy: "pop", surprised: "pop",
};

export type SideMode = "auto" | "left" | "right" | "alternate";

export interface DialogueConfig {
  positioning: {
    side: SideMode;
    /** Space between the character and the text, em. */
    gapEm: number;
    /** Radius around the head bone never covered, world units. */
    headRadius: number;
    bodyClearance: number;
    heightEm: number;
    marginPx: number;
    depthOffset: number;
    /** Head movement smaller than this is ignored, world units. */
    deadZone: number;
    followRate: number;
    /** How far the middle lines bow away from her, em. 0 is a straight block. */
    curveEm: number;
    /** How much each line itself bends, em. */
    arcEm: number;
  };
  typography: {
    fontFamily: string;
    fontWeight: number;
    /** Font height in world units, kept within the on-screen range below (CSS px). */
    fontSize: number;
    minScreenPx: number;
    maxScreenPx: number;
    maxWidthEm: number;
    minWidthEm: number;
    maxLines: number;
    lineHeightEm: number;
    outlineEm: number;
    rimEm: number;
    /** Thickness of the letters, em. Fixed once the first letter is built. */
    depthEm: number;
    theme: ThemeName | Theme;
    /** false draws text over the scene so it is never clipped; true lets objects hide it. */
    depthTest: boolean;
  };
  /** Hand-placed unevenness. `amount` scales the rest; 0 gives tidy type. */
  /** Words written *like this*. */
  emphasis: {
    size: number;
    /** Strength of their throb. */
    pulse: number;
  };
  organic: {
    amount: number;
    tiltDeg: number;
    turnDeg: number;
    size: number;
    liftEm: number;
    /** Strength of mood movement (bob, shake). */
    movement: number;
  };
  mood: {
    /** Used when text carries no tag: a guess from punctuation, or always neutral. */
    guess: boolean;
    /** Moods recolor the text. */
    colors: boolean;
    default: Mood;
  };
  stream: {
    charsPerSecond: number;
    sentencePause: number;
    clausePause: number;
    wordStallSeconds: number;
    abandonSeconds: number;
  };
  lifetime: {
    /** Reading time after a line is complete: base + words * perWord, at most max. */
    readBaseSeconds: number;
    readPerWordSeconds: number;
    readMaxSeconds: number;
  };
  fall: {
    /** "mood" picks by the word's mood, from `byMood`. */
    style: ExitStyle | "mood";
    byMood: Record<Mood, ExitStyle>;
    /** Delay between one word letting go and the next. */
    staggerSeconds: number;
    /** em per second squared. */
    gravityEm: number;
    /** Fallen words lie this long, then fade. */
    restSeconds: number;
    fadeSeconds: number;
    /** Oldest words fade early beyond this many. */
    maxWords: number;
    /** How many words may lie on top of each other ("pile" landing only). */
    maxStack: number;
    /** How fallen words lie. flat: on their backs on the floor, seen in perspective. pile: propped up, stacking. */
    landing: "flat" | "pile";
    /** How far back the flat floor reaches behind the floor line, in em of screen height. */
    floorDepthEm: number;
  };
}

export const DEFAULT_CONFIG: DialogueConfig = {
  positioning: {
    side: "auto", gapEm: 0.55, headRadius: 0.17, bodyClearance: 0.02, heightEm: 0, marginPx: 10, depthOffset: 0.05,
    deadZone: 0.025, followRate: 6, curveEm: 0.9, arcEm: 0.2,
  },
  typography: {
    fontFamily: '"DeskMuse Bubble", "Fredoka", "Nunito", "Segoe UI Variable", system-ui, sans-serif',
    fontWeight: 600, fontSize: 0.115, minScreenPx: 17, maxScreenPx: 38, maxWidthEm: 10.5, minWidthEm: 6,
    maxLines: 3, lineHeightEm: 1.34, outlineEm: 0.14, rimEm: 0.065, depthEm: 0.16, theme: "sakura", depthTest: false,
  },
  emphasis: { size: 1.3, pulse: 1 },
  organic: { amount: 1, tiltDeg: 6, turnDeg: 14, size: 0.08, liftEm: 0.05, movement: 1 },
  mood: { guess: true, colors: true, default: "neutral" },
  stream: { charsPerSecond: 30, sentencePause: 0.22, clausePause: 0.09, wordStallSeconds: 0.45, abandonSeconds: 10 },
  lifetime: { readBaseSeconds: 1.1, readPerWordSeconds: 0.24, readMaxSeconds: 8 },
  fall: { style: "mood", byMood: MOOD_EXITS, staggerSeconds: 0.09, gravityEm: 34, restSeconds: 7, fadeSeconds: 1, maxWords: 24, maxStack: 2, landing: "flat", floorDepthEm: 0.9 },
};

export type DialogueOverrides = { [K in keyof DialogueConfig]?: Partial<DialogueConfig[K]> };

export function mergeConfig(base: DialogueConfig, over: DialogueOverrides = {}): DialogueConfig {
  const out = {} as Record<string, unknown>;
  for (const key of Object.keys(base) as (keyof DialogueConfig)[]) out[key] = { ...base[key], ...over[key] };
  return out as unknown as DialogueConfig;
}
