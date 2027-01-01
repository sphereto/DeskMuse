// Draws every letter on screen with one instanced mesh per distinct character. Each frame the system only writes a
// transform, a color set and an opacity per letter: nothing is repainted or uploaded as a texture.

import * as THREE from "three";
import type { GlyphLibrary } from "./glyphs";

export interface Paint {
  face: THREE.Vector3;
  blush: THREE.Vector3;
  outline: THREE.Vector3;
  rim: THREE.Vector3;
}

/** A color as raw sRGB numbers, because these shaders write straight to the screen. */
export function raw(css: string): THREE.Vector3 {
  const c = new THREE.Color(css).convertLinearToSRGB();
  return new THREE.Vector3(c.r, c.g, c.b);
}

const VERTEX = /* glsl */ `
  attribute float part;
  attribute vec3 iFace;
  attribute vec3 iBlush;
  attribute vec3 iOutline;
  attribute vec3 iRim;
  attribute float iAlpha;
  varying vec4 vColor;
  void main() {
    vec3 n = normalize(mat3(modelViewMatrix) * mat3(instanceMatrix) * normal);
    // Its own soft light from the upper left, so the letters look the same whatever lights the scene has.
    float light = dot(n, normalize(vec3(-0.35, 0.55, 0.75)));
    float side = 1.0 - smoothstep(0.55, 0.98, normal.z);
    vec3 color = part < 0.5 ? mix(iBlush, iFace, smoothstep(-0.28, 0.2, position.y)) : part < 1.5 ? iOutline : iRim;
    vec3 shaded = part < 0.5 ? mix(iBlush, iOutline, 0.45) : color * (part < 1.5 ? 0.68 : 0.82);
    color = mix(color, shaded, side);
    color += vec3(0.16) * pow(max(light, 0.0), 5.0) * side;
    color *= 0.94 + 0.08 * max(light, 0.0);
    vColor = vec4(color, iAlpha);
    vec4 view = modelViewMatrix * instanceMatrix * vec4(position, 1.0);
    gl_Position = projectionMatrix * view;
    // Outline and rim sit a little further back in depth only (same place on screen), so a neighbour's
    // outline never covers part of a letter.
    if (part > 0.5) {
      vec4 back = projectionMatrix * vec4(view.xy, view.z - 0.28 * length(instanceMatrix[0].xyz), view.w);
      gl_Position.z = back.z / back.w * gl_Position.w;
    }
  }
`;

const FRAGMENT = /* glsl */ `
  varying vec4 vColor;
  void main() { gl_FragColor = vColor; }
`;

const COLORS = ["iFace", "iBlush", "iOutline", "iRim"] as const;

interface Batch {
  mesh: THREE.InstancedMesh;
  capacity: number;
  count: number;
}

export class LetterBatches {
  readonly group = new THREE.Group();
  private readonly batches = new Map<string, Batch>();
  private readonly material = new THREE.ShaderMaterial({ vertexShader: VERTEX, fragmentShader: FRAGMENT, transparent: true });

  constructor(private readonly glyphs: GlyphLibrary) {}

  private make(source: THREE.BufferGeometry, capacity: number): THREE.InstancedMesh {
    const geometry = new THREE.BufferGeometry();
    for (const name of ["position", "normal", "part"]) geometry.setAttribute(name, source.getAttribute(name));
    const dynamic = (size: number) => {
      const attribute = new THREE.InstancedBufferAttribute(new Float32Array(capacity * size), size);
      attribute.setUsage(THREE.DynamicDrawUsage);
      return attribute;
    };
    for (const name of COLORS) geometry.setAttribute(name, dynamic(3));
    geometry.setAttribute("iAlpha", dynamic(1));
    const mesh = new THREE.InstancedMesh(geometry, this.material, capacity);
    mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    mesh.frustumCulled = false;
    this.group.add(mesh);
    return mesh;
  }

  begin(): void {
    for (const batch of this.batches.values()) batch.count = 0;
  }

  add(char: string, matrix: THREE.Matrix4, paint: Paint, alpha: number): void {
    const source = this.glyphs.get(char);
    if (!source) return;
    let batch = this.batches.get(char);
    if (!batch) {
      batch = { mesh: this.make(source, 8), capacity: 8, count: 0 };
      this.batches.set(char, batch);
    }
    if (batch.count === batch.capacity) {
      const old = batch.mesh;
      batch.capacity *= 2;
      batch.mesh = this.make(source, batch.capacity);
      (batch.mesh.instanceMatrix.array as Float32Array).set(old.instanceMatrix.array as Float32Array);
      for (const name of [...COLORS, "iAlpha"]) {
        (batch.mesh.geometry.getAttribute(name).array as Float32Array).set(old.geometry.getAttribute(name).array as Float32Array);
      }
      this.group.remove(old);
      old.geometry.dispose();
      old.dispose();
    }
    const i = batch.count++;
    const { geometry } = batch.mesh;
    batch.mesh.setMatrixAt(i, matrix);
    const values = [paint.face, paint.blush, paint.outline, paint.rim];
    COLORS.forEach((name, k) => {
      const v = values[k]!;
      (geometry.getAttribute(name) as THREE.InstancedBufferAttribute).setXYZ(i, v.x, v.y, v.z);
    });
    (geometry.getAttribute("iAlpha") as THREE.InstancedBufferAttribute).setX(i, alpha);
  }

  end(): void {
    for (const { mesh, count } of this.batches.values()) {
      mesh.count = count;
      mesh.visible = count > 0;
      if (!count) continue;
      mesh.instanceMatrix.needsUpdate = true;
      for (const name of [...COLORS, "iAlpha"]) mesh.geometry.getAttribute(name).needsUpdate = true;
    }
  }

  dispose(): void {
    for (const { mesh } of this.batches.values()) {
      mesh.geometry.dispose();
      mesh.dispose();
    }
    this.batches.clear();
    this.material.dispose();
    this.group.removeFromParent();
  }
}
