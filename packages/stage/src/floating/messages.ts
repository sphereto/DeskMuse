// The message list shared by the history page and whatever else wants to show the conversation.

export interface Message {
  id: string;
  from: "user" | "assistant";
  text: string;
  /** Set for a longer text she made, such as a summary. It can be copied. */
  title?: string;
  /** Milliseconds since 1970, or 0 for lines remembered from an earlier run. */
  time: number;
  status: "sent" | "failed" | "earlier";
}

/** Keeps the latest messages only, so a long day does not grow without limit. */
export const MAX_MESSAGES = 200;

export function makeId(now: number = Date.now()): string {
  return `${now.toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

/** Returns a new list with the message added. Blank text is ignored. */
export function addMessage(list: readonly Message[], message: Message): Message[] {
  const text = message.text.trim();
  if (text === "") return [...list];
  return [...list, { ...message, text }].slice(-MAX_MESSAGES);
}

export function markFailed(list: readonly Message[], id: string): Message[] {
  return list.map((m) => (m.id === id ? { ...m, status: "failed" as const } : m));
}

/** Puts remembered lines above what has been said in this run, replacing any remembered before. */
export function withEarlier(
  list: readonly Message[],
  earlier: readonly { from: "you" | "her"; text: string }[],
): Message[] {
  const old: Message[] = earlier.map((line, i) => ({
    id: `earlier-${i}`,
    from: line.from === "you" ? "user" : "assistant",
    text: line.text,
    time: 0,
    status: "earlier",
  }));
  return [...old, ...list.filter((m) => m.status !== "earlier")].slice(-MAX_MESSAGES);
}
