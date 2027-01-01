// Letting her go on a window's top edge: which edge that is.

import type { Perch } from "./locomotion";

/** As `SEAT_MARGIN_PX` in the engine (`crates/brain/src/surfaces.rs`). */
const SEAT_MARGIN_PX = 30;
/** The edge may be this far above her hips or below her feet, at her normal size. */
const REACH_PX = 40;

/**
 * The edge she would sit on if she were let go here: one that crosses her legs, and of several the one nearest to her
 * hips. `feet` is the height of her feet above the floor, `seat` how far her hips are above them.
 */
export function seatAt(perches: Perch[], x: number, feet: number, seat: number, size: number): Perch | null {
  const reach = REACH_PX * size;
  const hips = feet + seat;
  let best: Perch | null = null;
  for (const at of perches) {
    if (at.y < feet - reach || at.y > hips + reach) continue;
    if (!at.visible.some(([from, to]) => x >= from + SEAT_MARGIN_PX && x <= to - SEAT_MARGIN_PX)) continue;
    if (!best || Math.abs(at.y - hips) < Math.abs(best.y - hips)) best = at;
  }
  return best;
}
