// A fallen word is a small rigid box in a vertical plane (world units, +y up). It hops off, tumbles, bounces on
// whatever is below, settles, and can pile on words already lying there.
// Once it has landed it stays where it is.

export interface Surface {
  left: number;
  right: number;
  y: number;
}

export interface Body {
  x: number;
  y: number;
  angle: number;
  vx: number;
  vy: number;
  spin: number;
  halfW: number;
  halfH: number;
  resting: boolean;
  /** Where the word was thrown to, known while it is still in the air. */
  aim: number;
  /** The word this one is lying on, or null on the floor or a ledge. */
  on?: Body | null;
  /** Seconds of near stillness. */
  calm: number;
}

export interface World {
  gravity: number;
  floor: number;
  /** Window tops and the like; words land on them only from above. */
  surfaces: Surface[];
  walls: { left: number; right: number };
  /** A pile never holds a word higher than this above the floor or ledge under it. */
  maxPile?: number;
}

const MAX_TILT = 0.9;

export function halfExtents(b: Body): { x: number; y: number } {
  const c = Math.abs(Math.cos(b.angle));
  const s = Math.abs(Math.sin(b.angle));
  return { x: c * b.halfW + s * b.halfH, y: s * b.halfW + c * b.halfH };
}

/** The highest thing under the word that it was above: the floor, a surface, or another resting word. */
export function supportUnder(body: Body, world: World, piles: Body[], fromBottom: number): number {
  const half = halfExtents(body);
  const slack = half.y * 0.5;
  let best = world.floor;
  const consider = (left: number, right: number, y: number) => {
    const overlap = Math.min(right, body.x + half.x) - Math.max(left, body.x - half.x);
    const needed = Math.min(half.x, (right - left) / 2) * 0.16;
    if (overlap > needed && y > best && fromBottom >= y - slack) best = y;
  };
  for (const s of world.surfaces) consider(s.left, s.right, s.y);
  const ceiling = best + (world.maxPile ?? Infinity);
  for (const other of piles) {
    if (other === body || !other.resting || other.y >= body.y) continue;
    const e = halfExtents(other);
    // Letters are rounded and overlap a little when stacked, which looks softer than box on box.
    const top = other.y + e.y * 0.82;
    if (top <= ceiling) consider(other.x - e.x, other.x + e.x, top);
  }
  return best;
}

export function step(body: Body, dt: number, world: World, piles: Body[]): void {
  if (body.resting) {
    const bottom = body.y - halfExtents(body).y;
    // A landed word only moves again if what holds it moves: its window, or the word below starting to fall. A word
    // below that merely fades away leaves it in place.
    const lost = body.on ? !body.on.resting : supportUnder(body, world, [], bottom) < bottom - body.halfH * 0.25;
    if (lost) {
      body.resting = false;
      body.calm = 0;
    }
    return;
  }
  const bottomBefore = body.y - halfExtents(body).y;
  body.vy -= world.gravity * dt;
  body.x += body.vx * dt;
  body.y += body.vy * dt;
  body.angle += body.spin * dt;
  // Words may tumble, but never turn so far that they would land upside down.
  if (Math.abs(body.angle) > MAX_TILT) {
    body.angle = Math.sign(body.angle) * MAX_TILT;
    body.spin *= -0.4;
  }

  const half = halfExtents(body);
  if (body.x - half.x < world.walls.left && body.vx < 0) body.vx *= -0.4;
  if (body.x + half.x > world.walls.right && body.vx > 0) body.vx *= -0.4;

  const floor = supportUnder(body, world, piles, bottomBefore);
  const depth = floor - (body.y - half.y);
  if (depth <= 0) return;
  body.y += depth;

  // The impulse acts at the lowest corner, which is what tips a word over until it lies flat.
  const c = Math.cos(body.angle);
  const s = Math.sin(body.angle);
  const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([sx, sy]) => ({
    x: sx! * body.halfW * c - sy! * body.halfH * s,
    y: sx! * body.halfW * s + sy! * body.halfH * c,
  }));
  const low = Math.min(...corners.map((p) => p.y));
  const touching = corners.filter((p) => p.y - low < body.halfH * 0.12);
  const rx = touching.reduce((a, p) => a + p.x, 0) / touching.length;
  const ry = low;
  const inertia = (body.halfW ** 2 + body.halfH ** 2) / 3;
  const vn = body.vy + body.spin * rx;
  if (vn < 0) {
    const bounce = -vn > world.gravity * 0.06 ? 0.34 : 0;
    const jn = (-(1 + bounce) * vn) / (1 + (rx * rx) / inertia);
    body.vy += jn;
    body.spin += (rx * jn) / inertia;
    const vt = body.vx - body.spin * ry;
    const jt = Math.max(-0.5 * jn, Math.min(0.5 * jn, -vt / (1 + (ry * ry) / inertia)));
    body.vx += jt;
    body.spin -= (ry * jt) / inertia;
  }
  // On the ground: bleed off speed and ease flat.
  const drag = Math.exp(-dt * 5);
  body.vx *= drag;
  body.spin *= drag;
  body.angle -= body.angle * (1 - Math.exp(-dt * 4));
  const slow = Math.abs(body.vx) + Math.abs(body.vy) < world.gravity * 0.035 && Math.abs(body.spin) < 0.6;
  body.calm = slow ? body.calm + dt : 0;
  if (body.calm > 0.18 && Math.abs(body.angle) < 0.12) {
    body.resting = true;
    body.vx = body.vy = body.spin = 0;
    const bottom = body.y - halfExtents(body).y;
    const onLedge = supportUnder(body, world, [], bottom) >= bottom - body.halfH * 0.25;
    body.on = onLedge
      ? null
      : (piles.find((o) => o !== body && o.resting && Math.abs(o.y + halfExtents(o).y * 0.82 - bottom) < body.halfH * 0.25) ?? null);
  }
}
