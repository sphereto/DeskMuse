#!/usr/bin/env python3
"""Writes the licences of everything inside the installed program into one text file.

    python scripts/notices.py path/to/THIRD-PARTY-NOTICES.txt

Reads what is already on disk: run it after `cargo fetch` (or a build) and `pnpm install`. Fails if a part has neither a
licence file nor a licence name, so nothing slips through.
"""

import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
APP = ROOT / "apps" / "stage" / "src-tauri" / "Cargo.toml"
WEB = ROOT / "packages" / "stage"
TARGET = "x86_64-pc-windows-msvc"
# Compiled into the pages although they are listed as development tools.
WEB_EXTRA = ["svelte"]
LICENCE_FILE = re.compile(r"^(licen[cs]e|copying|notice|unlicense|copyright)", re.IGNORECASE)

OWN_WORDS = """\
DeskMuse contains the work of many other people. Their names and licences follow.

Koharu's model: "FREE 3" by AnimeFreak, from VRoid Hub
(https://hub.vroid.com/en/characters/1068688385771703078/models/6328890032716575923).

Speech runtime (the speech-runtime folder): Microsoft Visual C++ Redistributable files, (c) Microsoft Corporation,
distributed under the Microsoft Visual Studio licence terms.

Weather data: Open-Meteo.com, CC BY 4.0.
"""


def texts_in(folder):
    """The licence files directly in a package's folder."""
    files = sorted(f for f in folder.iterdir() if f.is_file() and LICENCE_FILE.match(f.name))
    return [f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip() for f in files]


def rust_parts():
    command = ["cargo", "metadata", "--locked", "--format-version=1", "--filter-platform", TARGET,
               "--manifest-path", str(APP)]
    data = json.loads(subprocess.run(command, check=True, capture_output=True, encoding="utf-8").stdout)
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    # Only what ends up in the program: not build scripts' tools, not tests.
    seen, waiting = set(), [data["resolve"]["root"]]
    while waiting:
        current = waiting.pop()
        if current in seen:
            continue
        seen.add(current)
        waiting += [d["pkg"] for d in nodes[current]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for package in (packages[i] for i in seen):
        if package["source"] is None:
            continue  # ours
        folder = pathlib.Path(package["manifest_path"]).parent
        by = ", ".join(package["authors"]) or package["repository"] or ""
        yield package["name"], package["version"], package["license"], by, texts_in(folder)


def web_parts():
    def read(folder):
        return json.loads((folder / "package.json").read_text(encoding="utf-8"))

    def find(name, folder):
        for place in [folder, *folder.parents]:
            if (place / "node_modules" / name / "package.json").is_file():
                return (place / "node_modules" / name).resolve()
        raise SystemExit(f"{name} is not installed; run pnpm install first")

    seen = set()
    waiting = [(name, WEB) for name in [*read(WEB)["dependencies"], *WEB_EXTRA]]
    while waiting:
        name, wanted_by = waiting.pop()
        folder = find(name, wanted_by)
        if folder in seen:
            continue
        seen.add(folder)
        package = read(folder)
        waiting += [(d, folder) for d in package.get("dependencies", {})]
        if "node_modules" in folder.parts:  # otherwise ours
            author = package.get("author") or ""
            by = author if isinstance(author, str) else author.get("name", "")
            yield name, package["version"], package.get("license"), by, texts_in(folder)


def font_parts():
    for file in sorted((WEB / "public").glob("*.LICENSE.txt")):
        name = file.name.split(".")[0].capitalize()
        yield f"{name} (font)", "", "OFL-1.1", "", [file.read_text(encoding="utf-8").strip()]


def main():
    out = pathlib.Path(sys.argv[1])
    parts = sorted({(*part, tuple(texts)) for source in (rust_parts, web_parts, font_parts) for *part, texts in source()},
                   key=lambda part: (part[0].lower(), part[1]))
    unknown = [f"{n} {v}" for n, v, licence, _, texts in parts if not licence and not texts]
    if unknown:
        raise SystemExit("no licence found for: " + ", ".join(unknown))

    # The same text is printed once, with everyone it belongs to above it.
    by_text = {}
    for name, version, _, _, texts in parts:
        for text in texts:
            by_text.setdefault(text, []).append(f"{name} {version}".strip())
    line = "=" * 80
    pieces = [OWN_WORDS, "Parts and their licences:\n"]
    for name, version, licence, by, texts in parts:
        # Some packages forgot to include the file; then at least say whose work it is.
        whose = f", by {by}" if by and not texts else ""
        pieces.append(f"  {name} {version}: {licence or 'see below'}{whose}")
    for text, names in by_text.items():
        pieces.append(f"\n{line}\n{', '.join(names)}\n{line}\n\n{text}")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(pieces) + "\n", encoding="utf-8", newline="\r\n")
    print(f"{out}: {len(parts)} parts, {len(by_text)} licence texts")


if __name__ == "__main__":
    main()
