import * as THREE from "three";

/**
 * Cuts her picture off where windows cover her. Each window is a flat shape in front of her that draws nothing but still
 * hides what is behind it. Her words are drawn afterwards, on top.
 */
export class Occluder {
  private readonly geometry = new THREE.PlaneGeometry(1, 1);
  private readonly material = new THREE.MeshBasicMaterial({ colorWrite: false });
  private readonly planes: THREE.Mesh[] = [];

  constructor(private readonly scene: THREE.Object3D) {}

  /** `covers` in pixels from the top left of a screen `height` pixels high. */
  show(covers: readonly (readonly [number, number, number, number])[], height: number, pxPerMeter: number): void {
    while (this.planes.length < covers.length) {
      const plane = new THREE.Mesh(this.geometry, this.material);
      plane.renderOrder = -1000; // before her
      this.planes.push(plane);
      this.scene.add(plane);
    }
    this.planes.forEach((plane, i) => {
      const cover = covers[i];
      plane.visible = !!cover;
      if (!cover) return;
      const [left, top, right, bottom] = cover;
      // Well in front of her, and still inside what the camera sees.
      plane.position.set((left + right) / 2 / pxPerMeter, (height - (top + bottom) / 2) / pxPerMeter, 10);
      plane.scale.set((right - left) / pxPerMeter, (bottom - top) / pxPerMeter, 1);
    });
  }
}
