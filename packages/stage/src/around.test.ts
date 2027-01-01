import { expect, it } from "vitest";
import { Around, AWAKE_MS } from "./around";

it("sits down to watch a video with the user", () => {
  const around = new Around();
  expect(around.posture(0, false)).toBeNull();
  around.set({ doing: "video", late: false, away: true });
  expect(around.posture(10, false)).toBe("sit");
  expect(around.posture(20, true)).toBeNull();
});

it("nods off late at night when nobody is there, and sleeps on until touched", () => {
  const around = new Around();
  around.set({ doing: "other", late: true, away: false });
  expect(around.posture(0, false)).toBeNull();
  expect(around.heavyEyes(0)).toBeGreaterThan(0.2);
  around.set({ doing: "other", late: true, away: true });
  expect(around.posture(1, false)).toBe("sleep");
  around.set({ doing: "other", late: true, away: false });
  expect(around.posture(2, false)).toBe("sleep");
  expect(around.posture(3, true)).toBeNull();
  around.set({ doing: "other", late: true, away: true });
  expect(around.posture(4, false)).toBeNull();
  expect(around.posture(4 + AWAKE_MS, false)).toBe("sleep");
  around.set({ doing: "other", late: false, away: true });
  expect(around.posture(5 + AWAKE_MS, false)).toBeNull();
  expect(around.heavyEyes(0)).toBe(0);
});
