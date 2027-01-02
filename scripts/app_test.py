#!/usr/bin/env python3
"""Runs the built app with nobody at the keyboard and reports what worked.

    python scripts/app_test.py --exe path/to/stage-app.exe --out test-results [--speech]

Every check must pass: the CI machine has been seen to support them all. On Linux, set COMPANION_FAKE_VOICE=1.
Needs a debug build (the scripted steps are ignored by release builds). `--speech` downloads whisper.cpp and its
model with the app's own download button, so that speech recognition is tried on a generated voice.
"""

import argparse
import ctypes
import json
import os
import pathlib
import shutil
import struct
import subprocess
import sys
import time

WINDOWS = os.name == "nt"
MODEL = pathlib.Path(__file__).resolve().parent.parent / "characters" / "koharu" / "model.vrm"


def small_clip():
    """A one-second animation that lifts her left arm."""
    floats = [0, 1, *[0, 0, 0.5646, 0.8253] * 2]
    data = struct.pack(f"<{len(floats)}f", *floats)
    description = {
        "asset": {"version": "2.0"},
        "extensionsUsed": ["VRMC_vrm_animation"],
        "extensions": {"VRMC_vrm_animation": {"specVersion": "1.0", "humanoid": {"humanBones": {
            "hips": {"node": 0}, "leftUpperArm": {"node": 1}}}}},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "hips", "translation": [0, 1, 0], "children": [1]},
                  {"name": "leftUpperArm", "translation": [0.2, 0.4, 0]}],
        "animations": [{"channels": [{"sampler": 0, "target": {"node": 1, "path": "rotation"}}],
                        "samplers": [{"input": 0, "output": 1}]}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 2, "type": "SCALAR", "min": [0], "max": [1]},
            {"bufferView": 1, "componentType": 5126, "count": 2, "type": "VEC4"}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 8},
                        {"buffer": 0, "byteOffset": 8, "byteLength": 32}],
        "buffers": [{"byteLength": len(data)}],
    }
    text = json.dumps(description).encode()
    text += b" " * (-len(text) % 4)
    body = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(data), b"BIN\0") + data
    return struct.pack("<4sII", b"glTF", 2, 12 + len(body)) + body


def press_talk_key():
    """Holds Ctrl+Alt+Space for two seconds, as a person would."""
    if not WINDOWS:
        keys = ["ctrl", "alt", "space"]
        subprocess.run(["xdotool", *sum((["keydown", k] for k in keys), [])], check=False)
        time.sleep(2)
        subprocess.run(["xdotool", *sum((["keyup", k] for k in reversed(keys)), [])], check=False)
        return
    press = ctypes.windll.user32.keybd_event
    keys = [0x11, 0x12, 0x20]  # Ctrl, Alt, Space
    for key in keys:
        press(key, 0, 0, 0)
    time.sleep(2)
    for key in reversed(keys):
        press(key, 0, 2, 0)  # 2 = key up


def touch_mouse():
    """She only speaks to someone who is there, and Windows knows that from the mouse and the keys."""
    if WINDOWS:
        for step in (3, -3):
            ctypes.windll.user32.mouse_event(1, step, step, 0, 0)  # 1 = moved


def screenshot(path):
    try:
        from PIL import ImageGrab

        ImageGrab.grab().save(path)
    except Exception as error:  # a picture is a bonus, never a reason to fail
        print(f"no screenshot: {error}")


def notepad_is_running():
    listing = subprocess.run(["tasklist"], capture_output=True, text=True, errors="replace").stdout
    return "notepad.exe" in listing.lower()


def wait_for(app, ready, seconds):
    """Waits until `ready()` is true. Gives up after `seconds`, or when the app has ended."""
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline and app.poll() is None:
        if ready():
            return True
        time.sleep(0.5)
    return ready()


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--exe", required=True)
    args.add_argument("--out", required=True)
    args.add_argument("--speech", action="store_true")
    args = args.parse_args()

    out = pathlib.Path(args.out).resolve()
    data = out / "data"
    data.mkdir(parents=True, exist_ok=True)

    # A character file that starts right and then ends too early, as a broken-off download would.
    broken = out / "broken.vrm"
    broken.write_bytes(MODEL.read_bytes()[:100_000])

    # The same as her look from an earlier day: she has to start as Koharu all the same.
    shutil.copy(broken, data / "character.vrm")

    clip = out / "dance.test.vrma"
    clip.write_bytes(small_clip())

    # An untidy folder. The files are made to look an hour old: she leaves alone what may still be downloading.
    untidy = out / "untidy" / "Stuff"
    shutil.rmtree(untidy, ignore_errors=True)
    untidy.mkdir(parents=True)
    old = time.time() - 3600
    loose = ["cat.png", "dog.jpg", "song.mp3", "letter.pdf", "notes.txt", "photos.zip"]
    for name in loose:
        (untidy / name).write_text(name, encoding="utf-8")
        os.utime(untidy / name, (old, old))
    if WINDOWS:
        subprocess.run(["powershell", "-NoProfile", "-Command", "Set-Clipboard -Value 'a copied line'"], check=False)

    steps = [
        "wait 15",
        "say what's 15% of 1200",
        "wait 3",
        "say add milk to my list",
        "wait 3",
        "say what's on my list",
        "wait 3",
        "say set a 5 minute timer",
        "wait 3",
        "say I have a math exam tomorrow",
        "wait 3",
        "say open notepad",
        "wait 5",
        # She fills the screen until it is ticked off.
        "say hide",
        "wait 4",
        "say come out",
        "wait 3",
        "say sit on the window",
        "wait 4",
        "say get down",
        "wait 3",
        "say set a 5 second timer for tea",
        "wait 16",
        "answer",
        "wait 6",
        "say when I say tea break, add biscuits to my list and set a 9 minute timer",
        "wait 3",
        "say tea break",
        "wait 4",
        f"drop {untidy}",
        "wait 3",
        "say yes",
        "wait 4",
        "yes",
        "wait 4",
        f"drop {untidy / 'Documents' / 'notes.txt'}",
        "wait 3",
        "say summarize it",
        "wait 3",
        "say put them back",
        "wait 4",
        "copied",
    ]
    steps += [f"drop {broken}", "wait 5", f"drop {MODEL}", "wait 20", f"drop {clip}", "wait 5"]
    if args.speech:
        steps += ["getspeech", "echo Add oranges to my list.", "wait 5", "echo Set a timer for ten minutes.", "wait 5"]
    (out / "script.txt").write_text("\n".join(steps), encoding="utf-8")

    env = dict(
        os.environ,
        COMPANION_LOG="1",
        # Only used where there is no Windows clipboard.
        COMPANION_FAKE_CLIPBOARD="a copied line",
        # Only used where there is no list of windows.
        COMPANION_FAKE_WINDOWS="100,220,560,700",
        COMPANION_DATA_DIR=str(data),
        COMPANION_SCRIPT=str(out / "script.txt"),
        # Only in case this script dies: it closes the app itself, once the steps are done.
        COMPANION_AUTOQUIT_SECS="800",
    )
    log_path = out / "app.log"
    had_notepad = WINDOWS and notepad_is_running()
    notepad_opened = False

    def logged(words):
        return words in log_path.read_text(encoding="utf-8", errors="replace")

    # The machine can be many times slower than usual, so wait for things to happen, not for a time.
    with open(log_path, "wb") as log:
        app = subprocess.Popen([args.exe], env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            touch_mouse()
            time.sleep(5)
            screenshot(out / "0-intro.png")
            touch_mouse()
            time.sleep(9)
            screenshot(out / "1-started.png")
            if WINDOWS and not had_notepad:
                notepad_opened = wait_for(app, notepad_is_running, 90)
            screenshot(out / "2-after-commands.png")
            touch_mouse()
            if wait_for(app, lambda: logged("something is due: timer"), 90):
                time.sleep(4)
                screenshot(out / "2b-something-is-due.png")
            if WINDOWS:
                if notepad_opened:
                    subprocess.run(["taskkill", "/IM", "notepad.exe", "/F"], capture_output=True)
            # The download, two recognitions of up to a minute each (PATIENCE in listen.rs), and the steps before them.
            if not wait_for(app, lambda: logged("[selftest] finished"), 480):
                print("the scripted steps did not finish")
            press_talk_key()
            wait_for(app, lambda: logged("[talk] key down"), 10)
            time.sleep(3)
            screenshot(out / "3-after-talk-key.png")
        finally:
            if app.poll() is None:
                app.kill()
                app.wait()

    text = log_path.read_text(encoding="utf-8", errors="replace")
    low = text.lower()
    # (what, passed)
    checks = [
        ("the app started", "[engine] started" in text),
        ("it did not crash", "panicked" not in text),
        ("no picture went wrong", "[renderer] error" not in text),
        ("the intro played, or was skipped for lack of a graphics card",
         "[startup] intro playing" in text or "intro skipped: no graphics card" in text),
        ("startup finished cleanly", "[startup] finished" in text and "ran out of time" not in text),
        ("a sum was answered", "that's 180" in low),
        ("a list item was added", "milk" in low and "to your list" in low),
        ("a timer was set", "set a 5 minute timer\" ->" in low),
        ("her window drew a speech bubble", "[renderer] says:" in text),
        ("the Windows voice spoke", "[voice] speaking" in text),
        ("the talk key reached the app", "[talk] key down" in text),
    ]
    checks += [
        ("she introduced herself", "of her own accord: [happy] Hi! I'm Koharu" in text),
        ("she took note of an exam", "cheering for you" in low or "remember your math exam" in low),
        ("she filled the screen for a timer", "[renderer] something is due: timer" in text),
        ("she knocked", "[voice] knocking" in text),
        ("she went back once it was answered",
         "[engine] due answered" in text and "[renderer] back in her place" in text),
        ("she can see which program is in front", "[engine] sees which program is in front" in text),
        ("a broken character file was refused", "isn\u2019t a working vrm file" in low),
        ("a broken look at the start was swapped for her own",
         "model could not be loaded" in text and "the character file was not used" in text
         and "she cannot be shown" not in text),
        ("another character was put on", text.count("[renderer] character: ") >= 2),
        ("a dropped animation was learned", "[renderer] clip loaded: dance.test" in text),
        ("no page asked for something that is not there", "not found" not in low),
    ]
    checks += [
        ("a routine did both its things", "biscuits\u201d to your list. timer set" in low),
        ("she asked before moving files", "sort 6 files into folders. shall i?" in low),
        ("she sorted them once allowed", "all tidy! i sorted 6 files" in low),
        ("she put them all back", "back where it was" in low and sorted(p.name for p in untidy.iterdir()) == sorted(loose)),
        ("without an AI she says so", "i need an ai for that" in low),
        # On Windows there may be no window of a fitting size.
        ("she hid behind a window when asked",
         '"hide": behind' in low or (WINDOWS and "no window here i can hide behind" in low)),
        ("she sat down on a window when asked",
         '"sit on the window": perch' in low or (WINDOWS and "no window i can sit on" in low)),
        ("she can read the clipboard", '[selftest] copied: some("a copied line")' in low),
    ]
    if WINDOWS:
        checks.append(("Notepad really opened", notepad_opened))
    if args.speech:
        checks += [
            ("the app downloaded its speech files", "[selftest] speech files are ready" in text),
            ("speech recognition heard the list item", any("oranges" in l and "to your list" in l for l in low.splitlines())),
            ("speech recognition heard the timer", any("[selftest] heard" in l and "timer" in l.lower() for l in text.splitlines())),
        ]

    lines = ["### App test", ""]
    for what, passed in checks:
        result = "pass" if passed else "**FAIL**"
        lines.append(f"- {what}: {result}")
    lines_out = text.splitlines()
    notes = [l for before, l in zip([""] + lines_out, lines_out)
             if l.startswith(("warning:", "[selftest]", "[renderer] intro")) or "panicked" in l or "panicked" in before]
    if notes:
        lines += ["", "```", *notes[:40], "```"]
    summary = "\n".join(lines) + "\n"
    (out / "summary.md").write_text(summary, encoding="utf-8")
    print(summary)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as file:
            file.write(summary)
    return 0 if all(passed for _, passed in checks) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.exit(main())
