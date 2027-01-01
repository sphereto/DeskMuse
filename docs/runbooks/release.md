# Making a release

Everything runs on GitHub, so a phone is enough.

1. **Raise the version** in `apps/stage/src-tauri/Cargo.toml` (`version = "0.1.0"`) and in the `stage-app` entry of the
   `Cargo.lock` beside it. Not needed for the very first release. Push to `main` and wait for CI to pass.
2. **Make the draft.** On GitHub: Actions, "release", Run workflow. It builds the installer, tries it, and makes a draft.
3. **Look at it.** Releases, the draft. Install it on a real PC if you can: `../slices/m11-installer.md` lists what to try.
4. **Publish** with the button on the draft. Until then only people with write access can see it. It is marked as a pre-release.

Before the first release, re-check her model's page (`../measurements/asset-ledger.md`): its terms may have changed.

## If something is wrong
- *"exists already"*: delete the old draft, or raise the version.
- *A bad release is out*: delete it or mark it in its notes, then publish a higher version. The installer refuses to put an
  older version over a newer one, so going back means uninstalling first (without ticking the box that deletes the data).

## On your own Windows PC
`./scripts/package-installer.ps1` puts the installer in `dist-windows/installer`. It needs Visual Studio's C++ tools and Python.
