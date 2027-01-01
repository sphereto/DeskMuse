#!/usr/bin/env python3
"""Installs DeskMuse the way a user would, starts it, upgrades it, removes it, and checks what is left behind.

    python scripts/installer_test.py --setup dist-windows/installer/DeskMuse_0.1.0_x64-setup.exe [--out folder]

Changes the account it runs in (it deletes DeskMuse's data at the end), so it refuses to start where DeskMuse has been
used. Meant for a CI machine. On Linux it runs the installer under Wine, where the program itself cannot start, so only
the installing and removing is checked.
"""

import argparse
import os
import pathlib
import subprocess
import sys
import time

WINDOWS = os.name == "nt"
RUN = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run"
UNINSTALL = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\DeskMuse"
AUTOSTART = "DesktopCompanion"
KEY = "DesktopCompanion/api-key"
RUNTIME = ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll", "vcomp140.dll"]

results = []


def check(name, passed):
    results.append((name, bool(passed)))
    print(f"{'pass' if passed else 'FAIL'}: {name}", flush=True)


def command(*args):
    return [str(a) for a in args] if WINDOWS else ["wine", *(str(a) for a in args)]


def run(*args, timeout=180):
    return subprocess.run(command(*args), capture_output=True, text=True, errors="replace", timeout=timeout)


def registry(key, name):
    """The value, or None."""
    found = run("reg", "query", key, "/v", name)
    for line in found.stdout.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and parts[0] == name:
            return parts[2].strip()
    return None


def wait_until(true, seconds=60):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if true():
            return True
        time.sleep(0.5)
    return False


def folders():
    if WINDOWS:
        return pathlib.Path(os.environ["LOCALAPPDATA"]), pathlib.Path(os.environ["APPDATA"])
    run("wineboot", "-u")
    users = pathlib.Path(os.environ["WINEPREFIX"]) / "drive_c" / "users"
    home = next(u for u in users.iterdir() if u.name != "Public")
    return home / "AppData" / "Local", home / "AppData" / "Roaming"


def main():
    options = argparse.ArgumentParser()
    options.add_argument("--setup", type=pathlib.Path, required=True)
    options.add_argument("--out", type=pathlib.Path)
    options = options.parse_args()
    setup = options.setup.resolve()

    local, roaming = folders()
    place = local / "DeskMuse"
    program = place / "DeskMuse.exe"
    data = roaming / "dev.companion.stage"
    shortcut = roaming / "Microsoft" / "Windows" / "Start Menu" / "Programs" / "DeskMuse.lnk"
    if place.exists() or data.exists():
        raise SystemExit(f"DeskMuse has been used here ({place}, {data}); this test would delete it")
    # What the program writes under "Start with Windows".
    inside = str(program) if WINDOWS else run("winepath", "-w", program).stdout.strip()
    autostart = f'"{inside}" --autostart'

    def start(*args):
        return subprocess.Popen(command(program, *args))

    def uninstall(*args):
        run(place / "uninstall.exe", "/S", *args)
        # It works from a copy of itself, so it goes on after this returns.
        return wait_until(lambda: not program.exists() and registry(UNINSTALL, "DisplayVersion") is None)

    # 1. A first install.
    check("the installer finished", run(setup, "/S").returncode == 0)
    check("the program is there", program.is_file())
    check("the licences are there", (place / "THIRD-PARTY-NOTICES.txt").is_file())
    check("the files speech needs are there", all((place / "speech-runtime" / f).is_file() for f in RUNTIME))
    check("Windows lists it", registry(UNINSTALL, "DisplayVersion") == setup.name.split("_")[1])
    check("it is in the Start menu", shortcut.is_file())

    # 2. Starting it, twice.
    first = None
    if WINDOWS:
        first = start()
        check("it started and saved something", wait_until(lambda: (data / "life.json").is_file(), 90))
        time.sleep(15)
        check("it kept running", first.poll() is None)
        second = start()
        check("a second copy ended by itself", wait_until(lambda: second.poll() is not None, 30))
        check("the first one is still there", first.poll() is None)
        if options.out:
            from PIL import ImageGrab
            options.out.mkdir(parents=True, exist_ok=True)
            time.sleep(3)
            ImageGrab.grab().save(options.out / "installed.png")
        run("cmdkey", f"/generic:{KEY}", "/user:test", "/pass:test")
    else:
        data.mkdir(parents=True)
        (data / "life.json").write_text("{}")
    run("reg", "add", RUN, "/v", AUTOSTART, "/d", autostart, "/f")

    # 3. A new version over it, while it runs.
    check("installing over it finished", run(setup, "/S").returncode == 0)
    if first:
        # Being closed by force gives another code, and could lose the last half minute.
        check("it saved and closed when asked", wait_until(lambda: first.poll() is not None, 10) and first.returncode == 0)
        first = start()
        time.sleep(15)
        check("the new one runs", first.poll() is None)
    check("her data is still there", (data / "life.json").is_file())
    check("it still starts with Windows", registry(RUN, AUTOSTART) == autostart)

    # 4. Removing it, but not her memory.
    check("it was removed", uninstall())
    if first:
        check("it closed before being removed", wait_until(lambda: first.poll() is not None, 10) and first.returncode == 0)
    check("nothing is left in its folder", wait_until(lambda: not place.exists(), 15))
    check("it is gone from the Start menu", not shortcut.exists())
    check("it no longer starts with Windows", registry(RUN, AUTOSTART) is None)
    check("her data was kept", (data / "life.json").is_file())

    # 5. Back again, then gone for good.
    run(setup, "/S")
    check("coming back, it starts with Windows again", registry(RUN, AUTOSTART) == autostart)
    if WINDOWS:
        check("the AI key was kept", KEY in run("cmdkey", "/list").stdout)
    check("it was removed with its data", uninstall("/DELETEAPPDATA") and wait_until(lambda: not data.exists(), 15))
    if WINDOWS:
        check("the AI key was forgotten", KEY not in run("cmdkey", "/list").stdout)
    check("no setting was left in Windows", registry(RUN, AUTOSTART) is None)

    text = "### Installer test\n\n" + "".join(f"- {n}: {'pass' if ok else '**FAIL**'}\n" for n, ok in results)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as file:
            file.write(text)
    return 0 if all(ok for _, ok in results) else 1


if __name__ == "__main__":
    sys.exit(main())
