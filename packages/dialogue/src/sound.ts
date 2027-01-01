// Soft text blips. Each voice is synthesized, so there is no file to ship; `url` plays your own sample instead.

export const VOICES = ["droplet", "mochi", "marimba", "bell"] as const;
export type Voice = (typeof VOICES)[number];

export interface BlipInfo {
  /** Semitones, from the mood. */
  pitch?: number;
  delaySeconds?: number;
}

export interface Blip {
  (char: string, info?: BlipInfo): void;
  /** A soft "pup" for a word landing; `speed` is in em per second. */
  land(speed: number): void;
  /** A tiny bubble for a word popping. */
  pop(): void;
  landingSounds: boolean;
  /** Browsers keep audio off until the user has clicked or typed. */
  unlock(): void;
  volume: number;
  muted: boolean;
  voice: Voice;
  /** Letters closer together than this share one sound, which is easier on the ears. */
  minGapSeconds: number;
}

/** The same letter always sounds the same, and vowels sit apart, so speech has a little tune. */
export function letterSemitones(char: string): number {
  const c = char.toLowerCase().normalize("NFD")[0] ?? "a";
  const vowel = "aeiou".indexOf(c);
  if (vowel >= 0) return [0, 4, 7, 2, -3][vowel]!;
  return [0, 2, 4, 2, 0, -3][(c.codePointAt(0) ?? 0) % 6]!;
}

export function createBlip(options: { url?: string; volume?: number; voice?: Voice; context?: AudioContext } = {}): Blip {
  let context = options.context ?? null;
  let output: AudioNode | null = null;
  let sample: AudioBuffer | null = null;
  let loading = false;
  let last = -1;
  let lastLand = -1;
  let lastPop = -1;

  const open = () => {
    context ??= new AudioContext();
    if (!output) {
      // Everything goes through a low-pass filter to take any edge off.
      const filter = context.createBiquadFilter();
      filter.type = "lowpass";
      filter.frequency.value = 2600;
      filter.Q.value = 0.3;
      filter.connect(context.destination);
      output = filter;
    }
    if (options.url && !sample && !loading) {
      loading = true;
      const ctx = context;
      void fetch(options.url)
        .then((r) => r.arrayBuffer())
        .then((b) => ctx.decodeAudioData(b))
        .then((b) => (sample = b))
        .catch((error) => console.warn("blip sound could not be loaded", error));
    }
    return context;
  };

  const tone = (ctx: AudioContext, at: number, type: OscillatorType, from: number, to: number, level: number, length: number) => {
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(from, at);
    osc.frequency.exponentialRampToValueAtTime(to, at + length * 0.45);
    // A rounded attack and a long tail: no click.
    gain.gain.setValueAtTime(0, at);
    gain.gain.linearRampToValueAtTime(level, at + 0.012);
    gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
    gain.gain.linearRampToValueAtTime(0, at + length + 0.01);
    osc.connect(gain).connect(output!);
    osc.start(at);
    osc.stop(at + length + 0.02);
  };

  const blip = ((char: string, info: BlipInfo = {}) => {
    if (blip.muted || !context || context.state !== "running") return;
    const ctx = open();
    const at = ctx.currentTime + (info.delaySeconds ?? 0);
    if (at - last < blip.minGapSeconds && at >= last) return;
    last = at;
    const semis = letterSemitones(char) + (info.pitch ?? 0) + (Math.random() - 0.5) * 0.4;
    const ratio = 2 ** (semis / 12);
    const v = blip.volume * 0.22;
    if (options.url) {
      if (!sample) return;
      const source = ctx.createBufferSource();
      source.buffer = sample;
      source.playbackRate.value = 2 ** ((info.pitch ?? 0) / 12) * (0.96 + Math.random() * 0.08);
      const gain = ctx.createGain();
      gain.gain.value = blip.volume;
      source.connect(gain).connect(output!);
      source.start(at);
    } else if (blip.voice === "droplet") {
      tone(ctx, at, "sine", 440 * ratio, 660 * ratio, v, 0.09);
    } else if (blip.voice === "mochi") {
      tone(ctx, at, "sine", 620 * ratio, 520 * ratio, v, 0.085);
      tone(ctx, at, "triangle", 310 * ratio, 260 * ratio, v * 0.45, 0.07);
    } else if (blip.voice === "marimba") {
      tone(ctx, at, "sine", 523 * ratio, 523 * ratio, v, 0.14);
      tone(ctx, at, "sine", 2093 * ratio, 2093 * ratio, v * 0.08, 0.04);
    } else {
      tone(ctx, at, "sine", 880 * ratio, 880 * ratio, v * 0.6, 0.2);
      tone(ctx, at, "sine", 1320 * ratio, 1320 * ratio, v * 0.15, 0.12);
    }
  }) as Blip;

  const ready = () => !blip.muted && context !== null && context.state === "running";
  blip.land = (speed) => {
    if (!ready()) return;
    const ctx = open();
    const at = ctx.currentTime;
    // Many words land close together: one soft sound for each little group.
    if (!blip.landingSounds || at - lastLand < 0.07) return;
    lastLand = at;
    const level = blip.volume * 0.2 * Math.max(0.25, Math.min(1, speed / 14));
    const base = 200 * (0.9 + Math.random() * 0.25);
    tone(ctx, at, "sine", base * 1.5, base * 0.7, level, 0.085);
  };
  blip.pop = () => {
    if (!ready()) return;
    const ctx = open();
    const at = ctx.currentTime;
    if (at - lastPop < 0.05) return;
    lastPop = at;
    const base = 520 * (0.9 + Math.random() * 0.3);
    tone(ctx, at, "sine", base, base * 1.9, blip.volume * 0.13, 0.06);
  };
  blip.landingSounds = true;
  blip.volume = options.volume ?? 0.55;
  blip.voice = options.voice ?? "droplet";
  blip.muted = false;
  blip.minGapSeconds = 0.055;
  blip.unlock = () => void open().resume();
  return blip;
}
