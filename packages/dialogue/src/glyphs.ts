// Real 3D letters. Each character is drawn once to a small canvas at three thicknesses (rim, outline, face), the
// shapes are traced back out, and extruded into one geometry that is cached for good. Tracing the drawn pixels gives
// perfectly round bubble outlines, works with any font the browser can draw, and needs no font parser.

import * as THREE from "three";

export interface GlyphStyle {
  font: (px: number) => string;
  outlineEm: number;
  rimEm: number;
  depthEm: number;
}

export interface Point {
  x: number;
  y: number;
}

const EM = 96;

/** Outlines of the area where `alpha` is at least half, in pixel coordinates (marching squares). */
export function traceContours(alpha: Uint8ClampedArray, width: number, height: number): Point[][] {
  const at = (x: number, y: number) => (x < 0 || y < 0 || x >= width || y >= height ? 0 : alpha[y * width + x]!);
  const points = new Map<string, Point>();
  const next = new Map<string, string>();
  const cross = (x0: number, y0: number, x1: number, y1: number): string => {
    const key = `${x0},${y0},${x1},${y1}`;
    if (!points.has(key)) {
      const a = at(x0, y0);
      const t = (127.5 - a) / (at(x1, y1) - a);
      points.set(key, { x: x0 + (x1 - x0) * t, y: y0 + (y1 - y0) * t });
    }
    return key;
  };
  for (let y = -1; y < height; y++) {
    for (let x = -1; x < width; x++) {
      const tl = at(x, y) > 127 ? 8 : 0;
      const tr = at(x + 1, y) > 127 ? 4 : 0;
      const br = at(x + 1, y + 1) > 127 ? 2 : 0;
      const bl = at(x, y + 1) > 127 ? 1 : 0;
      const code = tl | tr | br | bl;
      if (code === 0 || code === 15) continue;
      const T = () => cross(x, y, x + 1, y);
      const R = () => cross(x + 1, y, x + 1, y + 1);
      const B = () => cross(x, y + 1, x + 1, y + 1);
      const L = () => cross(x, y, x, y + 1);
      // Each segment keeps the filled side on the same hand, so loops chain without searching.
      const link = (a: string, b: string) => next.set(a, b);
      switch (code) {
        case 1: link(L(), B()); break;
        case 2: link(B(), R()); break;
        case 3: link(L(), R()); break;
        case 4: link(R(), T()); break;
        case 5: link(R(), B()); link(L(), T()); break;
        case 6: link(B(), T()); break;
        case 7: link(L(), T()); break;
        case 8: link(T(), L()); break;
        case 9: link(T(), B()); break;
        case 10: link(T(), R()); link(B(), L()); break;
        case 11: link(T(), R()); break;
        case 12: link(R(), L()); break;
        case 13: link(R(), B()); break;
        case 14: link(B(), L()); break;
      }
    }
  }
  const loops: Point[][] = [];
  while (next.size) {
    const start = next.keys().next().value as string;
    const loop: Point[] = [];
    let key: string | undefined = start;
    while (key !== undefined && next.has(key)) {
      loop.push(points.get(key)!);
      const following: string = next.get(key)!;
      next.delete(key);
      key = following;
    }
    if (loop.length > 2) loops.push(loop);
  }
  return loops;
}

/** Ramer–Douglas–Peucker on a closed loop. */
export function simplify(loop: Point[], tolerance: number): Point[] {
  const open = (pts: Point[]): Point[] => {
    const a = pts[0]!;
    const b = pts[pts.length - 1]!;
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const len = Math.hypot(dx, dy);
    let far = 0;
    let index = 0;
    for (let i = 1; i < pts.length - 1; i++) {
      const p = pts[i]!;
      const d = len ? Math.abs(dy * (p.x - a.x) - dx * (p.y - a.y)) / len : Math.hypot(p.x - a.x, p.y - a.y);
      if (d > far) {
        far = d;
        index = i;
      }
    }
    if (far <= tolerance) return [a, b];
    return [...open(pts.slice(0, index + 1)).slice(0, -1), ...open(pts.slice(index))];
  };
  const half = Math.floor(loop.length / 2);
  return [...open(loop.slice(0, half + 1)).slice(0, -1), ...open([...loop.slice(half), loop[0]!]).slice(0, -1)];
}

export function area(loop: Point[]): number {
  let sum = 0;
  for (let i = 0; i < loop.length; i++) {
    const a = loop[i]!;
    const b = loop[(i + 1) % loop.length]!;
    sum += a.x * b.y - b.x * a.y;
  }
  return sum / 2;
}

function inside(p: Point, loop: Point[]): boolean {
  let hit = false;
  for (let i = 0, j = loop.length - 1; i < loop.length; j = i++) {
    const a = loop[i]!;
    const b = loop[j]!;
    if (a.y > p.y !== b.y > p.y && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x) hit = !hit;
  }
  return hit;
}

/** Loops to shapes with holes. An outline is outer if an even number of other outlines contain it. */
function toShapes(loops: Point[][]): THREE.Shape[] {
  const sorted = [...loops].sort((a, b) => Math.abs(area(b)) - Math.abs(area(a)));
  const outers: { loop: Point[]; shape: THREE.Shape }[] = [];
  const vectors = (l: Point[]) => l.map((p) => new THREE.Vector2(p.x, p.y));
  sorted.forEach((loop, i) => {
    const depth = sorted.slice(0, i).filter((other) => inside(loop[0]!, other)).length;
    if (depth % 2 === 0) outers.push({ loop, shape: new THREE.Shape(vectors(loop)) });
    else {
      const owner = [...outers].reverse().find((o) => inside(loop[0]!, o.loop));
      owner?.shape.holes.push(new THREE.Path(vectors(loop)));
    }
  });
  return outers.map((o) => o.shape);
}

interface Layer {
  /** 0 face, 1 outline, 2 rim: picks the color in the shader. */
  part: number;
  grow: number;
  back: number;
  front: number;
  bevel: number;
  bevelSegments: number;
  tolerance: number;
}

export class GlyphLibrary {
  private readonly cache = new Map<string, THREE.BufferGeometry | null>();
  private readonly canvas = document.createElement("canvas");
  private readonly ctx: CanvasRenderingContext2D;

  constructor(private style: GlyphStyle) {
    this.canvas.width = this.canvas.height = EM * 2.5;
    this.ctx = this.canvas.getContext("2d", { willReadFrequently: true })!;
  }

  get size(): number {
    return this.cache.size;
  }

  /** The letter's geometry in em, centred on its advance width and middle line; null for blank characters. */
  get(char: string): THREE.BufferGeometry | null {
    let geometry = this.cache.get(char);
    if (geometry === undefined) {
      geometry = char.trim() ? this.build(char) : null;
      this.cache.set(char, geometry);
    }
    return geometry;
  }

  private build(char: string): THREE.BufferGeometry | null {
    const { outlineEm, rimEm, depthEm } = this.style;
    const layers: Layer[] = [
      { part: 0, grow: 0.008, back: -0.02, front: depthEm, bevel: 0.028, bevelSegments: 2, tolerance: 0.6 },
      { part: 1, grow: outlineEm, back: -depthEm - 0.04, front: 0, bevel: 0.035, bevelSegments: 2, tolerance: 0.9 },
      { part: 2, grow: outlineEm + rimEm, back: -depthEm - 0.11, front: -depthEm - 0.03, bevel: 0.015, bevelSegments: 1, tolerance: 1.1 },
    ];
    const positions: number[] = [];
    const normals: number[] = [];
    const parts: number[] = [];
    const size = this.canvas.width;
    const mid = size / 2;
    const { ctx } = this;
    for (const layer of layers) {
      ctx.clearRect(0, 0, size, size);
      ctx.font = this.style.font(EM);
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.lineJoin = ctx.lineCap = "round";
      ctx.fillStyle = ctx.strokeStyle = "#000";
      ctx.fillText(char, mid, mid);
      // Several widths, or small round counters are left with pinholes.
      for (const share of [1, 0.66, 0.33]) {
        ctx.lineWidth = layer.grow * share * 2 * EM;
        ctx.strokeText(char, mid, mid);
      }
      const rgba = ctx.getImageData(0, 0, size, size).data;
      const alpha = new Uint8ClampedArray(size * size);
      for (let i = 0; i < alpha.length; i++) alpha[i] = rgba[i * 4 + 3]!;
      const loops = traceContours(alpha, size, size)
        .map((loop) => simplify(loop, layer.tolerance).map((p) => ({ x: (p.x - mid) / EM, y: (mid - p.y) / EM })))
        .filter((loop) => loop.length > 2 && Math.abs(area(loop)) > 0.0008);
      if (!loops.length) continue;
      const bevel = layer.bevel;
      const geometry = new THREE.ExtrudeGeometry(toShapes(loops), {
        depth: Math.max(0.005, layer.front - layer.back - bevel * 2),
        bevelEnabled: true,
        bevelSize: bevel,
        bevelOffset: -bevel,
        bevelThickness: bevel,
        bevelSegments: layer.bevelSegments,
        curveSegments: 1,
      });
      geometry.translate(0, 0, layer.back + bevel);
      const p = geometry.getAttribute("position");
      const n = geometry.getAttribute("normal");
      for (let i = 0; i < p.count; i++) {
        // The back caps are never seen from the front.
        if (i % 3 === 0 && n.getZ(i) < -0.99) {
          i += 2;
          continue;
        }
        positions.push(p.getX(i), p.getY(i), p.getZ(i));
        normals.push(n.getX(i), n.getY(i), n.getZ(i));
        parts.push(layer.part);
      }
      geometry.dispose();
    }
    if (!positions.length) return null;
    const merged = new THREE.BufferGeometry();
    merged.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
    merged.setAttribute("normal", new THREE.Float32BufferAttribute(normals, 3));
    merged.setAttribute("part", new THREE.Float32BufferAttribute(parts, 1));
    return merged;
  }

  dispose(): void {
    for (const geometry of this.cache.values()) geometry?.dispose();
    this.cache.clear();
  }
}
