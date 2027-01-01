#!/usr/bin/env python3
"""Checks that the built app does not keep the computer busy when nothing is going on.

    python scripts/load_test.py --exe path/to/stage-app.exe --out load-results

She is left alone standing, sitting on a window, hiding behind it, and while a full-screen app is in front. The pointer
rests in the middle of the screen, near her, as it does while someone reads.

The CI machines have no graphics card, so the processor draws her there, and how much that takes says little about a real
PC. It is shown but never fails the test. What is checked means the same on every machine: how many pictures a second
she asks for, how busy the app itself is without its browser part, and that all of it stops behind a full-screen app.

Needs a debug build (the scripted steps are ignored by release builds).
"""

import argparse
import ctypes
import json
import os
import pathlib
import re
import subprocess
import sys
import time

WINDOWS = os.name == "nt"
# A window in the middle of the desktop, with room above it to sit and beside it to look out.
LEFT, TOP, WIDTH, HEIGHT = 120, 300, 520, 330
WINDOW = f"""
import tkinter
root = tkinter.Tk()
root.title("A window")
root.geometry("{WIDTH}x{HEIGHT}+{LEFT}+{TOP}")
root.attributes("-topmost", True)
root.mainloop()
"""

# Left alone she draws 15 a second, and 30 while she stretches or looks around (presets.ts, `medium`).
MOST_WANTED = 25
# Percent of one processor core.
MOST_ENGINE = 25
MOST_COVERED = 15

STEPS = """
wait 25
say mute yourself
wait 50
mark standing
wait 30
mark -
say sit on my window
wait 45
mark sitting
wait 30
mark -
say hide
wait 45
mark hiding
wait 30
mark -
cover
wait 5
mark covered
wait 15
mark -
uncover
wait 2
mark back
wait 12
mark -
"""


def processes():
    """{pid: (parent, seconds of processor time so far)}"""
    if WINDOWS:
        command = ("Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,KernelModeTime,UserModeTime"
                   " | ConvertTo-Json -Compress")
        out = subprocess.run(["powershell", "-NoProfile", "-Command", command], capture_output=True, text=True).stdout
        return {p["ProcessId"]: (p["ParentProcessId"], ((p["KernelModeTime"] or 0) + (p["UserModeTime"] or 0)) / 1e7)
                for p in json.loads(out)}
    found = {}
    tick = os.sysconf("SC_CLK_TCK")
    for stat in pathlib.Path("/proc").glob("[0-9]*/stat"):
        try:
            fields = stat.read_text().rpartition(")")[2].split()
        except OSError:
            continue  # it ended meanwhile
        found[int(stat.parent.name)] = (int(fields[1]), (int(fields[11]) + int(fields[12])) / tick)
    return found


def usage(pid):
    """(when, seconds used by the app itself, seconds used by it and everything it started)"""
    now, all_of_them = time.monotonic(), processes()
    family = {pid}
    while True:
        more = {p for p, (parent, _) in all_of_them.items() if parent in family} - family
        if not more:
            break
        family |= more
    return now, all_of_them[pid][1], sum(all_of_them[p][1] for p in family if p in all_of_them)


def rest_pointer():
    """Linux test screens start with it there."""
    if WINDOWS:
        metrics = ctypes.windll.user32.GetSystemMetrics
        ctypes.windll.user32.SetCursorPos(metrics(0) // 2, metrics(1) // 2)


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--exe", required=True)
    args.add_argument("--out", required=True)
    args = args.parse_args()

    out = pathlib.Path(args.out).resolve()
    (out / "data").mkdir(parents=True, exist_ok=True)
    (out / "script.txt").write_text(STEPS.strip(), encoding="utf-8")
    env = dict(
        os.environ,
        COMPANION_LOG="1",
        COMPANION_DATA_DIR=str(out / "data"),
        COMPANION_SCRIPT=str(out / "script.txt"),
        COMPANION_QUALITY="medium",
        # Longer than the engine waits before it first looks around.
        COMPANION_SLOW_START="9",
        COMPANION_AUTOQUIT_SECS="600",
        COMPANION_FAKE_WINDOWS=f"{LEFT},{TOP},{LEFT + WIDTH},{TOP + HEIGHT}",  # not used on Windows
    )
    log_path = out / "load.log"
    window = subprocess.Popen([sys.executable, "-c", WINDOW]) if WINDOWS else None
    phases = {}  # name: (log lines, engine percent, everything percent)
    with open(log_path, "wb") as log:
        app = subprocess.Popen([args.exe], env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            rest_pointer()
            name, since, start, seen, lines = "-", None, 0, 0, []
            deadline = time.monotonic() + 580
            while time.monotonic() < deadline and app.poll() is None and "finished" not in name:
                time.sleep(0.25)
                # Only whole lines: the last one may still be being written.
                lines = log_path.read_bytes().decode("utf-8", "replace").split("\n")[:-1]
                for number in range(seen, len(lines)):
                    if not lines[number].startswith(("[selftest] mark ", "[selftest] finished")):
                        continue
                    now = usage(app.pid)
                    if name != "-":
                        took = now[0] - since[0]
                        phases[name] = (lines[start:number], *(100 * (b - a) / took for a, b in zip(since[1:], now[1:])))
                    name, since, start = lines[number].split()[-1], now, number
                seen = len(lines)
        finally:
            for process in (app, window):
                if process and process.poll() is None:
                    process.kill()
                    process.wait()

    text = "\n".join(lines)
    checks = [
        ("it did not crash", "panicked" not in text),
        ("no picture went wrong", "[renderer] error" not in text),
        ("she sat on the window", '"sit on my window": Perch' in text),
        ("she hid behind the window", '"hide": Behind' in text),
    ]
    table = ["| | pictures a second: wanted | drawn | ms each | the app itself | with its browser part |", "|---|---|---|---|---|---|"]
    for name in ("standing", "sitting", "hiding", "covered", "back"):
        if name not in phases:
            checks.append((f"{name}: measured", False))
            continue
        within, engine, everything = phases[name]
        reports = [[float(n) for n in re.findall(r"[\d.]+", l)] for l in within if l.startswith("[renderer] drawing: ")]
        wanted, drawn, each = (sum(r[i] for r in reports) / len(reports) for i in range(3)) if reports else (0, 0, 0)
        table.append(f"| {name} | {wanted:.1f} | {drawn:.1f} | {each:.1f} | {engine:.1f}% | {everything:.1f}% |")
        if name == "covered":
            checks += [("covered: she stopped drawing", not reports),
                       (f"covered: everything together stayed under {MOST_COVERED}% of a core", everything < MOST_COVERED)]
        elif name == "back":
            checks.append(("back: she is drawn again", bool(reports)))
        else:
            checks += [
                (f"{name}: she asked for at most {MOST_WANTED} pictures a second", bool(reports) and wanted <= MOST_WANTED),
                (f"{name}: she drew no more than she asked for", drawn <= wanted * 1.15 + 1),
                (f"{name}: the app itself stayed under {MOST_ENGINE}% of a core", engine < MOST_ENGINE),
            ]

    summary = ["### Load test", "", *table, "", "Percent of one processor core. Without a graphics card, drawing is part of it.", ""]
    summary += [f"- {what}: {'pass' if passed else '**FAIL**'}" for what, passed in checks]
    if not all(passed for _, passed in checks):
        notes = [l for before, l in zip([""] + lines, lines) if l.startswith(("[renderer] error", "[windows]", "[engine]", "[selftest]", "warning:")) or "panicked" in l or "panicked" in before]
        summary += ["", "```", *(l[:200] for l in notes[-40:]), "```"]
    summary = "\n".join(summary) + "\n"
    (out / "summary.md").write_text(summary, encoding="utf-8")
    print(summary)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as file:
            file.write(summary)
    return 0 if all(passed for _, passed in checks) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.exit(main())
