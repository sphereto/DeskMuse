#!/usr/bin/env python3
"""Runs the built app with nobody at the keyboard and reports what worked.

    python scripts/app_test.py --exe path/to/stage-app.exe --out test-results [--speech]

Every check must pass: the CI machine has been seen to support them all. On Linux, set COMPANION_FAKE_VOICE=1.
Needs a debug build (the scripted steps are ignored by release builds). `--speech` downloads whisper.cpp and its
model, so that speech recognition is tried on a generated voice.
"""

import argparse
import ctypes
import hashlib
import io
import os
import pathlib
import subprocess
import sys
import time
import urllib.request
import zipfile

WINDOWS = os.name == "nt"
WHISPER = "https://github.com/ggml-org/whisper.cpp/releases/download/v1.9.2/whisper-bin-x64.zip"
WHISPER_SHA256 = "49dcc16de826f20bd53d44f947a1ae49dfa81f86cad67a64d80820cb192d674a"
MODEL = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin"
MODEL_SHA1 = "137c40403d78fd54d454da0f9bd998f78703390c"  # published in whisper.cpp's models/README.md


def download(url, algorithm, expected):
    with urllib.request.urlopen(url, timeout=300) as response:
        data = response.read()
    actual = hashlib.new(algorithm, data).hexdigest()
    if actual != expected:
        raise RuntimeError(f"{url} has checksum {actual}, expected {expected}")
    return data


def fetch_speech(folder):
    folder.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(download(WHISPER, "sha256", WHISPER_SHA256))) as archive:
        for name in archive.namelist():
            if name.endswith((".exe", ".dll")):
                (folder / pathlib.PurePosixPath(name).name).write_bytes(archive.read(name))
    (folder / "ggml-base.en.bin").write_bytes(download(MODEL, "sha1", MODEL_SHA1))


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

    speech_problem = "not asked for"
    if args.speech:
        try:
            fetch_speech(data / "speech")
            speech_problem = None
        except Exception as error:
            speech_problem = str(error)
            print(f"speech files: {error}")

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
        "say open notepad",
        "wait 5",
    ]
    if speech_problem is None:
        steps += ["echo Add oranges to my list.", "wait 5", "echo Set a timer for ten minutes.", "wait 5"]
    (out / "script.txt").write_text("\n".join(steps), encoding="utf-8")

    env = dict(
        os.environ,
        COMPANION_LOG="1",
        COMPANION_DATA_DIR=str(data),
        COMPANION_SCRIPT=str(out / "script.txt"),
        # Only in case this script dies: it closes the app itself, once the steps are done.
        COMPANION_AUTOQUIT_SECS="600",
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
            time.sleep(5)
            screenshot(out / "0-intro.png")
            time.sleep(9)
            screenshot(out / "1-started.png")
            if WINDOWS and not had_notepad:
                notepad_opened = wait_for(app, notepad_is_running, 90)
            else:
                time.sleep(23)
            screenshot(out / "2-after-commands.png")
            if WINDOWS:
                if notepad_opened:
                    subprocess.run(["taskkill", "/IM", "notepad.exe", "/F"], capture_output=True)
            # Two recognitions of up to a minute each (PATIENCE in listen.rs), and the steps before them.
            if not wait_for(app, lambda: logged("[selftest] finished"), 240):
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
    if WINDOWS:
        checks.append(("Notepad really opened", notepad_opened))
    if speech_problem is None:
        checks += [
            ("speech recognition heard the list item", any("oranges" in l and "to your list" in l for l in low.splitlines())),
            ("speech recognition heard the timer", any("[selftest] heard" in l and "timer" in l.lower() for l in text.splitlines())),
        ]

    lines = ["### App test", ""]
    for what, passed in checks:
        result = "pass" if passed else "**FAIL**"
        lines.append(f"- {what}: {result}")
    if speech_problem is not None:
        lines.append(f"- speech recognition: skipped ({speech_problem})")
    notes = [l for l in text.splitlines() if l.startswith(("warning:", "[selftest]", "[renderer] intro")) or "panicked" in l]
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
