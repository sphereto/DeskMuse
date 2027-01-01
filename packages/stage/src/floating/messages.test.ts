import { describe, expect, it } from "vitest";
import { MAX_MESSAGES, addMessage, markFailed, withEarlier, type Message } from "./messages";

const msg = (id: string, text = "hi"): Message => ({ id, from: "user", text, time: 1, status: "sent" });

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

  it("marks one message as failed", () => {
    const list = markFailed([msg("a"), msg("b")], "b");
    expect(list.map((m) => m.status)).toEqual(["sent", "failed"]);
  });

  it("replaces remembered lines instead of repeating them", () => {
    const once = withEarlier([msg("now")], [{ from: "her", text: "before" }]);
    const twice = withEarlier(once, [{ from: "her", text: "before" }]);
    expect(twice.map((m) => m.text)).toEqual(["before", "hi"]);
    expect(twice[0]?.from).toBe("assistant");
  });
});
