// The conversation as the history window shows it. No DOM here, so it can be tested.

export interface Message {
  id: string;
  /** Messages with the same one belong together: what was said, and the answers to it. They are deleted together. */
  exchange: string;
  from: "user" | "assistant";
  text: string;
  /** Set for a longer text she made, such as a summary. */
  title?: string;
  /** Milliseconds since 1970. */
  time: number;
  status: "sent" | "failed";
}

/** One saved exchange (see `history` in the app). */
export interface Turn {
  atMs: number;
  user: string;
  her: string;
}

export interface HistoryPage {
  turns: Turn[];
  /** There are older ones. */
  more: boolean;
}

export type HistoryOp =
  | { type: "read"; beforeMs: number; words: string }
  | { type: "forget"; fromMs: number; untilMs: number; user: string }
  | { type: "clear" };

/** Keeps the latest messages of this run only, so a long day does not grow without limit. */
export const MAX_MESSAGES = 200;

export function makeId(now: number = Date.now()): string {
  return `${now.toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

/** Returns a new list with the message added. Blank text is ignored. An answer joins the exchange it follows. */
export function addMessage(list: readonly Message[], message: Omit<Message, "exchange">): Message[] {
  const text = message.text.trim();
  if (text === "") return [...list];
  const last = list.at(-1);
  // Something she says out of the blue is no answer: nothing was said to her lately.
  const answers = message.from === "assistant" && last && message.time - last.time < 60_000;
  return [...list, { ...message, text, exchange: answers ? last.exchange : message.id }].slice(-MAX_MESSAGES);
}

export function setStatus(list: readonly Message[], id: string, status: Message["status"]): Message[] {
  return list.map((m) => (m.id === id ? { ...m, status } : m));
}

/** Saved exchanges as messages, oldest first. */
export function fromTurns(turns: readonly Turn[]): Message[] {
  return turns.flatMap((turn) => {
    const exchange = `saved-${turn.atMs}`;
    const line = (from: Message["from"], text: string): Message[] =>
      text.trim() === "" ? [] : [{ id: `${exchange}-${from}`, exchange, from, text, time: turn.atMs, status: "sent" }];
    return [...line("user", turn.user), ...line("assistant", turn.her)];
  });
}

/** How to delete the exchange from what is saved, or null for something she said by herself, which is not saved. */
export function forgetOp(list: readonly Message[], exchange: string): HistoryOp | null {
  const said = list.findIndex((m) => m.exchange === exchange && m.from === "user");
  if (said < 0) return null;
  const { time, text } = list[said]!;
  if (exchange.startsWith("saved-")) return { type: "forget", fromMs: time, untilMs: time, user: text };
  // It is saved when she answers, so a moment later than it was said, and before the next thing was.
  const next = list.slice(said + 1).find((m) => m.from === "user");
  return { type: "forget", fromMs: time, untilMs: next ? next.time : Date.now(), user: text };
}

const wordsOf = (find: string): string[] => find.toLowerCase().split(/\s+/).filter(Boolean);

/** The exchanges that hold every word, in any of their messages. The app searches the saved ones the same way. */
export function matching(list: readonly Message[], find: string): Message[] {
  const words = wordsOf(find);
  const texts = new Map<string, string>();
  for (const m of list) {
    texts.set(m.exchange, `${texts.get(m.exchange) ?? ""}\n${m.title ?? ""}\n${m.text}`.toLowerCase());
  }
  return list.filter((m) => words.every((w) => texts.get(m.exchange)?.includes(w)));
}

/** The text cut up so that the words searched for can be marked. */
export function marked(text: string, find: string): { text: string; hit: boolean }[] {
  const words = wordsOf(find).map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  if (words.length === 0) return [{ text, hit: false }];
  // Longest first, so that "tea" does not cut "teapot" short.
  words.sort((a, b) => b.length - a.length);
  return text
    .split(new RegExp(`(${words.join("|")})`, "giu"))
    .map((part, i) => ({ text: part, hit: i % 2 === 1 }))
    .filter((part) => part.text !== "");
}

const midnight = (ms: number): number => new Date(ms).setHours(0, 0, 0, 0);

/** The heading above a day: "Today", "Yesterday", "Monday 28 December", with the year if it was another one. */
export function dayName(ms: number, nowMs: number): string {
  // Rounded, because a day with a clock change is not exactly 24 hours.
  const ago = Math.round((midnight(nowMs) - midnight(ms)) / 86_400_000);
  if (ago === 0) return "Today";
  if (ago === 1) return "Yesterday";
  const at = new Date(ms);
  const sameYear = at.getFullYear() === new Date(nowMs).getFullYear();
  return at.toLocaleDateString("en-GB", {
    weekday: "long",
    day: "numeric",
    month: "long",
    ...(!sameYear && { year: "numeric" }),
  });
}

export const sameDay = (a: number, b: number): boolean => midnight(a) === midnight(b);
