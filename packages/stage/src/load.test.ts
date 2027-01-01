import { expect, it } from "vitest";
import { LoadMeter } from "./load";

it("reports what she wants and what she gets, and leaves out the time she was hidden", () => {
  const meter = new LoadMeter();
  const reports: string[] = [];
  let now = 0;
  const draw = (seconds: number, every: number, fps: number) => {
    for (const end = now + seconds * 1000; now < end; now += every) {
      const report = meter.frame(now, fps, 4);
      if (report) reports.push(report);
    }
  };
  draw(5.2, 100, 15);
  expect(reports).toEqual(["drawing: wants 15.0 a second, draws 10.0, 4.0 ms each"]);
  now += 60_000;
  draw(4.5, 100, 15);
  expect(reports).toHaveLength(1);
  draw(1, 50, 60);
  expect(reports).toHaveLength(2);
});
