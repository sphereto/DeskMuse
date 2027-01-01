// Where text goes on screen: always to the left or right of the character. Pure, in CSS px with y down.

import type { SideMode } from "./config";

export type Side = "left" | "right";

export interface Rect {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** How far the character reaches left and right of her head within a horizontal band of the screen. */
export function extents(
  headX: number,
  headHalf: number,
  obstacles: Rect[],
  band: { top: number; bottom: number },
): { left: number; right: number } {
  let left = headHalf;
  let right = headHalf;
  for (const o of obstacles) {
    if (o.bottom < band.top || o.top > band.bottom) continue;
    left = Math.max(left, headX - o.left);
    right = Math.max(right, o.right - headX);
  }
  return { left, right };
}

export interface SideInput {
  headX: number;
  extent: { left: number; right: number };
  viewportWidth: number;
  gap: number;
  margin: number;
  /** Width the text wants. */
  width: number;
}

export function room(input: SideInput, side: Side): number {
  const { headX, extent, viewportWidth, gap, margin } = input;
  return side === "right" ? viewportWidth - margin - (headX + extent.right + gap) : headX - extent.left - gap - margin;
}

/**
 * Picks a side. A forced side is kept while it can show at least half the width; otherwise the other side is used,
 * because unreadable or face-covering text is worse than switching. "auto" sticks to the previous side while it fits,
 * and afterwards until the other side is clearly better, so it never flickers when both sides are about equal.
 */
export function chooseSide(input: SideInput, mode: SideMode, previous: Side | null, alternateNext: Side): Side {
  const l = room(input, "left");
  const r = room(input, "right");
  const better: Side = r >= l ? "right" : "left";
  const wanted: Side | null = mode === "left" || mode === "right" ? mode : mode === "alternate" ? alternateNext : previous;
  if (!wanted) return better;
  const has = wanted === "right" ? r : l;
  const other = wanted === "right" ? l : r;
  if (mode !== "auto") return has >= input.width * 0.5 || has >= other ? wanted : better;
  return has >= input.width * 0.92 || other <= has * 1.2 + 16 ? wanted : better;
}

/** Left edge of a block on a side, kept inside the viewport. */
export function blockX(input: SideInput, side: Side, width: number): number {
  const { headX, extent, viewportWidth, gap, margin } = input;
  const x = side === "right" ? headX + extent.right + gap : headX - extent.left - gap - width;
  return Math.max(margin, Math.min(x, viewportWidth - margin - width));
}
