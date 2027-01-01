# M11: the installer and first release

Status: built. Installing, upgrading and removing were tried under Wine, where the program itself cannot start. The program's
side (one copy, `--quit`) was tried on Linux. The first CI run is the first real Windows try. No release has been made yet.

## Built (ADR-0044)

| Part | Where |
|---|---|
| Installer settings, laid over the normal ones | `apps/stage/src-tauri/tauri.installer.conf.json` |
| Our steps and pictures | `apps/stage/src-tauri/installer/` |
| One copy, `--quit`, `--forget-key`, the About section | `apps/stage/src-tauri/src/launch.rs` |
| Building it, licences, trying it | `scripts/package-installer.ps1`, `notices.py`, `installer_test.py` |
| CI: when installing changed, and weekly | `.github/workflows/installer.yml` |
| Making a draft release | `.github/workflows/release.yml`, `../runbooks/release.md` |

## Not covered by CI

- A PC without WebView2 (the installer downloads it) or without Microsoft's C++ files.
- The installer's windows: CI installs silently.
- Windows 10. CI runs a Windows Server version.

## What to try on Windows

- Download through a browser, so that the "protected your PC" window really appears.
- Turn on "Start with Windows", install over it, restart the PC.
- Hold-to-talk after the speech download, on a PC that has no developer tools.
- Uninstall from Windows Settings, with and without the box for deleting data.

## Next

- Signing, then updates from inside the app, once people use it.
