"""Makes the small copy of Koharu that the website shows (website/live/koharu.bin) from characters/koharu/model.vrm.

    pip install pillow==11.3.0
    python scripts/web_model.py

It keeps her shape, bones and hair physics. It drops what the website never shows: the thumbnail, the bump maps and
the face shapes that no expression uses. Her pictures become smaller WebP files. The result is a gzipped .vrm.
"""

import gzip
import io
import json
import struct
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "characters/koharu/model.vrm"
TARGET = ROOT / "website/live/koharu.bin"
LARGEST = 1024
QUALITY = 86


def read(path):
    data = path.read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    return json.loads(data[20 : 20 + size]), data[20 + size + 8 :]


def picture(data):
    image = Image.open(io.BytesIO(data))
    image = image.convert("RGBA" if "A" in image.mode or "transparency" in image.info else "RGB")
    image.thumbnail((LARGEST, LARGEST), Image.LANCZOS)
    out = io.BytesIO()
    # exact: the colors under see-through pixels matter, they bleed into the edges of her hair.
    image.save(out, "WEBP", quality=QUALITY, method=6, exact=True)
    return out.getvalue()


def main():
    model, binary = read(SOURCE)
    vrm = model["extensions"]["VRM"]

    def part(view):
        v = model["bufferViews"][view]
        start = v.get("byteOffset", 0)
        return binary[start : start + v["byteLength"]]

    # Only the face shapes that an expression uses, renumbered, and without their normals.
    groups = vrm["blendShapeMaster"]["blendShapeGroups"]
    used = sorted({bind["index"] for group in groups for bind in group["binds"]})
    for group in groups:
        for bind in group["binds"]:
            bind["index"] = used.index(bind["index"])
    for mesh in model["meshes"]:
        mesh.pop("weights", None)
        for primitive in mesh["primitives"]:
            if "targets" in primitive:
                primitive["targets"] = [{"POSITION": primitive["targets"][i]["POSITION"]} for i in used]
                names = primitive.get("extras", {}).get("targetNames")
                if names:
                    primitive["extras"]["targetNames"] = [names[i] for i in used]
        names = mesh.get("extras", {}).get("targetNames")
        if names:
            mesh["extras"]["targetNames"] = [names[i] for i in used]

    for material in model["materials"]:
        material.pop("normalTexture", None)
    for material in vrm["materialProperties"]:
        material["textureProperties"].pop("_BumpMap", None)
    vrm["meta"].pop("texture", None)

    # Pictures nothing points at any more.
    wanted = {t for m in vrm["materialProperties"] for t in m["textureProperties"].values()}

    def textures(node):
        if isinstance(node, dict):
            for key, value in node.items():
                if key.endswith("Texture") and isinstance(value, dict) and "index" in value:
                    wanted.add(value["index"])
                textures(value)
        elif isinstance(node, list):
            for value in node:
                textures(value)

    textures(model["materials"])
    images = {model["textures"][t]["source"] for t in wanted}

    # A new binary with only what is still used.
    out = bytearray()
    views = []

    def add(data, **rest):
        while len(out) % 4:
            out.append(0)
        views.append({"buffer": 0, "byteOffset": len(out), "byteLength": len(data), **rest})
        out.extend(data)
        return len(views) - 1

    blank = io.BytesIO()
    Image.new("RGB", (1, 1)).save(blank, "WEBP")
    for index, image in enumerate(model["images"]):
        image["bufferView"] = add(picture(part(image["bufferView"])) if index in images else blank.getvalue())
        image["mimeType"] = "image/webp"

    accessors = {}
    kept = []

    def keep(index):
        if index not in accessors:
            accessor = dict(model["accessors"][index])
            old = model["bufferViews"][accessor["bufferView"]]
            rest = {k: old[k] for k in ("target", "byteStride") if k in old}
            accessor["bufferView"] = add(part(accessor["bufferView"]), **rest)
            accessors[index] = len(kept)
            kept.append(accessor)
        return accessors[index]

    for mesh in model["meshes"]:
        for primitive in mesh["primitives"]:
            primitive["attributes"] = {k: keep(v) for k, v in primitive["attributes"].items()}
            primitive["indices"] = keep(primitive["indices"])
            for target in primitive.get("targets", []):
                target["POSITION"] = keep(target["POSITION"])
    for skin in model["skins"]:
        if "inverseBindMatrices" in skin:
            skin["inverseBindMatrices"] = keep(skin["inverseBindMatrices"])
    model["accessors"], model["bufferViews"] = kept, views
    while len(out) % 4:
        out.append(0)
    model["buffers"] = [{"byteLength": len(out)}]

    text = json.dumps(model, separators=(",", ":"), ensure_ascii=False).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(text) + 8 + len(out))
    whole += struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(out), b"BIN\0") + bytes(out)
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    # No file name or date inside, so the same model always gives the same file.
    TARGET.write_bytes(gzip.compress(whole, 9, mtime=0))
    print(f"{SOURCE.stat().st_size / 1e6:.1f} MB -> {len(whole) / 1e6:.1f} MB, {TARGET.stat().st_size / 1e6:.2f} MB gzipped")


if __name__ == "__main__":
    main()
