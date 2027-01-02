import { describe, expect, it } from "vitest";
import {
  MAX_MESSAGES,
  addMessage,
  dayName,
  forgetOp,
  fromTurns,
  marked,
  matching,
  setStatus,
  type Message,
} from "./messages";

const msg = (id: string, text = "hi", from: Message["from"] = "user", time = 1): Omit<Message, "exchange"> => ({
  id,
  from,
  text,
  time,
  status: "sent",
});
const talk = (...all: Omit<Message, "exchange">[]): Message[] => all.reduce<Message[]>(addMessage, []);

describe("messages", () => {
  it("trims text and ignores blank messages", () => {
    expect(addMessage([], msg("a", "  hello  "))[0]?.text).toBe("hello");
    expect(addMessage([], msg("a", "   "))).toEqual([]);
  });

  it("keeps only the newest", () => {
    let list: Message[] = [];
    for (let i = 0; i < MAX_MESSAGES + 5; i++) list = addMessage(list, msg(String(i)));
    expect(list.length).toBe(MAX_MESSAGES);
    expect(list[0]?.id).toBe("5");
  });

  it("marks one message as failed, and as sent again", () => {
    const list = setStatus(talk(msg("a"), msg("b")), "b", "failed");
    expect(list.map((m) => m.status)).toEqual(["sent", "failed"]);
    expect(setStatus(list, "b", "sent")[1]?.status).toBe("sent");
  });

  it("keeps an answer with its question, and a remark of her own apart", () => {
    const list = talk(
      msg("q", "how are you", "user", 1000),
      msg("a", "fine", "assistant", 3000),
      msg("r", "Nice weather", "assistant", 900_000),
    );
    expect(list.map((m) => m.exchange)).toEqual(["q", "q", "r"]);
  });

  it("deletes exactly one exchange", () => {
    const list = talk(msg("1", "hello", "user", 1000), msg("2", "Hi!", "assistant", 2000), msg("3", "hello", "user", 5000));
    expect(forgetOp(list, "1")).toEqual({ type: "forget", fromMs: 1000, untilMs: 5000, user: "hello" });
    expect(forgetOp(talk(msg("r", "Nice weather", "assistant")), "r")).toBeNull();
    const saved = fromTurns([{ atMs: 70, user: "tea?", her: "Yes" }]);
    expect(saved.map((m) => m.from)).toEqual(["user", "assistant"]);
    expect(forgetOp(saved, "saved-70")).toEqual({ type: "forget", fromMs: 70, untilMs: 70, user: "tea?" });
  });

  it("finds whole exchanges by their words", () => {
    const list = talk(
      msg("1", "Where is my passport?", "user", 1),
      msg("2", "In the blue drawer", "assistant", 2),
      msg("3", "thanks", "user", 90_000),
    );
    expect(matching(list, "BLUE passport").map((m) => m.id)).toEqual(["1", "2"]);
    expect(matching(list, "green")).toEqual([]);
  });

  it("marks what was searched for, whatever is typed", () => {
    expect(marked("A teapot of Tea", "tea teapot").filter((p) => p.hit).map((p) => p.text)).toEqual(["teapot", "Tea"]);
    expect(marked("what (now)?", "(now)?").filter((p) => p.hit).map((p) => p.text)).toEqual(["(now)?"]);
    expect(marked("plain", "  ")).toEqual([{ text: "plain", hit: false }]);
  });

  it("names days", () => {
    const now = new Date(2027, 0, 2, 9).getTime();
    expect(dayName(new Date(2027, 0, 2, 0, 5).getTime(), now)).toBe("Today");
    expect(dayName(new Date(2027, 0, 1, 23).getTime(), now)).toBe("Yesterday");
    expect(dayName(new Date(2026, 11, 28).getTime(), now)).toMatch(/Monday.* 28 December 2026/);
  });
});
