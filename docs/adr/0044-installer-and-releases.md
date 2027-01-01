# ADR-0044: An unsigned installer for one user, and releases made by hand
Status: Accepted
Date: 2026-12-31
Supersedes / Related: ADR-0026 (settles its deferred points except the code licence); ADR-0031 (she ships with a model that may be
redistributed); ADR-0040.

## Context
Until now trying DeskMuse meant a GitHub account, a zip and a script. The owner has no Windows PC at hand, so a release has
to be buildable and testable by CI alone.

## Decision
- **NSIS, for the signed-in user only**, so it needs no administrator. Tauri builds it; `installer/hooks.nsh` adds ours.
- **She is asked to close first** (`DeskMuse.exe --quit`), before an upgrade or removal, so nothing is lost. Tauri's own way,
  closing by force, is only the fallback.
- **One copy at a time.** Two would overwrite each other's files. Opening it again shows her, or the panel. Runs with
  `COMPANION_DATA_DIR` are exempt.
- **Microsoft's C++ files come along**, for whisper.cpp only: it needs them, and a new PC may lack them. CI machines have
  them, so CI could never have noticed.
- **Removing it** also removes "Start with Windows". Her data stays unless the box is ticked; then the AI key goes too. An
  upgrade that removes the old version first keeps "Start with Windows".
- **No older version over a newer one**, since older code may not read newer files.
- **Licences** of every part are collected at build time and installed as one file.
- **Releases** are started by hand and made as drafts; publishing is the owner's click. The version lives in the app's
  `Cargo.toml` only.
- **Not signed, and no automatic updates.** Signing costs money every month and identity checks. An updater needs a secret
  key that can never be lost. Settings has a button to the releases page instead; the app never checks by itself.

## Consequences
Windows shows "Windows protected your PC" on each new version, which will put some people off. Users update by hand.

## Alternatives
MSI (needs an administrator, or more work, for no gain here); a portable zip (no upgrades, no uninstall); the Microsoft Store
(signs for free, but its review and packaging are a project of their own; worth another look).

## Revisit when
More than a handful of people use it: then signing first, the updater second.
