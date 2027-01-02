import { describe, expect, it } from "vitest";
import { boxTime, choiceFrom, countdown, timerName, dueSoon, plansWhen, repeatFrom } from "./plansview";

const at = (day: number, h: number, m = 0) => new Date(2026, 11, day, h, m).getTime();

describe("the Plans panel", () => {
  it("says when in everyday words", () => {
    const now = at(23, 15);
    expect(plansWhen(at(23, 17), now)).toBe("Today 5:00 PM");
    expect(plansWhen(at(24, 9), now, "every day")).toBe("Tomorrow 9:00 AM · every day");
    expect(plansWhen(at(22, 9), now)).toBe("Yesterday 9:00 AM");
    expect(plansWhen(at(30, 14), now)).toMatch(/^Wed.*30 Dec 2:00 PM$/);
    expect(plansWhen(new Date(2035, 2, 3, 9).getTime(), now)).toMatch(/3 Mar 2035 9:00 AM$/);
  });

  it("repeats monthly on the day that was picked", () => {
    expect(repeatFrom("monthly", at(31, 9))).toEqual({ monthly: 31 });
    expect(repeatFrom("daily", at(31, 9))).toBe("daily");
    expect(repeatFrom("anything else", at(31, 9))).toBe("once");
  });

  it("shows a saved repeat as the choice that made it", () => {
    for (const choice of ["once", "daily", "weekdays", "weekly", "otherday", "monthly", "yearly"]) {
      expect(choiceFrom(repeatFrom(choice, at(31, 9)))).toBe(choice);
    }
    expect(choiceFrom({ everyDays: 14 })).toBe("keep");
    expect(choiceFrom({ minutes: { every: 30, from: 480, to: 1320 } })).toBe("keep");
  });

  it("counts a timer down", () => {
    expect(countdown(245_000)).toBe("4:05");
    expect(countdown(3_729_000)).toBe("1:02:09");
    expect(countdown(400)).toBe("0:01");
    expect(countdown(-5)).toBe("0:00");
  });

  it("keeps the minute when a time is opened for editing", () => {
    const ms = at(24, 9, 7);
    expect(new Date(boxTime(new Date(ms))).getTime()).toBe(ms);
  });

  it("starts the time box on a round five minutes, rolling into the next day", () => {
    expect(dueSoon(new Date(2026, 11, 23, 15, 2))).toBe("2026-12-23T15:15");
    expect(dueSoon(new Date(2026, 11, 23, 23, 49))).toBe("2026-12-24T00:00");
  });
});

describe("timerName", () => {
  it("tells timers without a name apart by their length", () => {
    expect(timerName({ text: "Tea", lengthMs: 60_000 })).toBe("Tea");
    expect(timerName({ text: "Timer", lengthMs: 5_430_000 })).toBe("1 h 30 min 30 s timer");
    expect(timerName({ text: "Timer", lengthMs: 0 })).toBe("Timer");
  });
});
