# DeskMuse branding and startup

Status: built. Checked on Linux. Not yet run on Windows.

- The app is **DeskMuse**, "your virtual companion". The default character is **Koharu** (`characters/koharu`).
- The internal ID stays `dev.companion.stage`, so settings, memory and speech files are kept.
- A small **loading window** follows the real loading steps and closes as soon as they are done (at least half a
  second).
- Then the **sky glitch intro** (`packages/stage/public/intro.html`, made from the supplied loading screen). It is
  only for looks. The loading window goes and the intro takes the whole screen at once; clicking or pressing a key twice skips it. It does not play when Windows starts the app (`--autostart`), over a
  full-screen app, without a graphics card (`COMPANION_FORCE_INTRO=1` overrides this), or with
  `COMPANION_NO_INTRO=1`. CI machines have no graphics card, so CI does not check how the intro looks.
- The name and tagline use Outfit Light; the app's text uses Manrope (both SIL Open Font License, bundled with their
  licences in `packages/stage/public/`).

Not done yet: logo and app icon.
