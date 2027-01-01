// Builds tiny .vrma files in memory. Used by the tests, and handy for trying clips out before real ones exist.

type Turn = [x: number, y: number, z: number, w: number];

/** A turn of `angle` radians about one axis. */
export function about(axis: "x" | "y" | "z", angle: number): Turn {
  const s = Math.sin(angle / 2);
  return [axis === "x" ? s : 0, axis === "y" ? s : 0, axis === "z" ? s : 0, Math.cos(angle / 2)];
}

/** The left upper arm is raised out to the side and the hips are lowered, for a second. */
export function sampleVrma(): ArrayBuffer {
  // In a VRMA the figure faces +z with arms out in a T, so +1.2 rad about z is a raised left arm.
  return makeVrma([0, 1], { leftUpperArm: [about("z", 1.2), about("z", 1.2)] }, 0.8);
}

/** A clip that turns bones (one turn per time), with the hips at a height if one is given. Standing is 1. */
export function makeVrma(times: number[], turns: Record<string, Turn[]>, hips?: number): ArrayBuffer {
  const bones = Object.keys(turns).filter((name) => name !== "hips");
  const tracks = Object.entries(turns).map(([name, values]) => ({ name, path: "rotation", size: 4, values: values.flat() }));
  if (hips !== undefined) {
    tracks.push({ name: "hips", path: "translation", size: 3, values: times.flatMap(() => [0, hips, 0]) });
  }
  const floats = new Float32Array([...times, ...tracks.flatMap((t) => t.values)]);
  let offset = times.length * 4;
  const views = tracks.map((t) => {
    const view = { buffer: 0, byteOffset: offset, byteLength: t.values.length * 4 };
    offset += view.byteLength;
    return view;
  });
  const node = (name: string): number => (name === "hips" ? 0 : bones.indexOf(name) + 1);
  const json = {
    asset: { version: "2.0" },
    extensionsUsed: ["VRMC_vrm_animation"],
    extensions: {
      VRMC_vrm_animation: {
        specVersion: "1.0",
        humanoid: { humanBones: Object.fromEntries(["hips", ...bones].map((name) => [name, { node: node(name) }])) },
      },
    },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [
      { name: "hips", translation: [0, 1, 0], children: bones.map(node) },
      ...bones.map((name) => ({ name, translation: [0.2, 0.4, 0] })),
    ],
    animations: [
      {
        channels: tracks.map((t, i) => ({ sampler: i, target: { node: node(t.name), path: t.path } })),
        samplers: tracks.map((_, i) => ({ input: 0, output: i + 1 })),
      },
    ],
    buffers: [{ byteLength: floats.byteLength }],
    bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: times.length * 4 }, ...views],
    accessors: [
      { bufferView: 0, componentType: 5126, count: times.length, type: "SCALAR", min: [times[0]], max: [times.at(-1)] },
      ...tracks.map((t, i) => ({ bufferView: i + 1, componentType: 5126, count: times.length, type: t.size === 4 ? "VEC4" : "VEC3" })),
    ],
  };
  // A .glb file: a 12-byte header, then a JSON chunk and a binary chunk, each padded to four bytes.
  let text = JSON.stringify(json);
  while (text.length % 4) text += " ";
  const head = new TextEncoder().encode(text);
  const total = 12 + 8 + head.length + 8 + floats.byteLength;
  const out = new ArrayBuffer(total);
  const view = new DataView(out);
  const words = (offset: number, ...values: number[]) => values.forEach((v, i) => view.setUint32(offset + i * 4, v, true));
  words(0, 0x46546c67, 2, total);
  words(12, head.length, 0x4e4f534a);
  new Uint8Array(out, 20, head.length).set(head);
  words(20 + head.length, floats.byteLength, 0x004e4942);
  new Uint8Array(out, 28 + head.length).set(new Uint8Array(floats.buffer));
  return out;
}
