# First day on a real Windows PC

About an hour for parts 1 to 4. They are in order of what would hurt most if it is broken, so stop wherever you like.
Nobody has tried these by hand yet; what the robots on GitHub already try on Windows is at the end.

**When something is wrong,** write down the number, what you saw, and copy the text from the console window. A
photo or a short video from your phone is enough for anything that moves.

## Get it

1. On GitHub: Actions, **ci**, the newest green run on `main`, download **DeskMuse-test-windows**. Unzip it.
2. Right-click `run-stage.ps1`, **Run with PowerShell**. Keep the black console window: that is the log.
3. "Windows protected your PC" is expected. **More info**, then **Run anyway**.

The green outline is only in the test build. It shows where she can be clicked.

## 1. She must not get in your way (10 minutes)

If any of these fail, stop and report: nothing else matters as much.

- [ ] 1.1 She appears at the bottom right within about ten seconds, with nothing but her: no black or white box.
- [ ] 1.2 Click the desktop, a window and the taskbar right beside her. They respond as if she were not there.
- [ ] 1.3 Type in Notepad for a minute. She never takes the keyboard.
- [ ] 1.4 Drag her somewhere else. She stays there, and is there again after quitting (tray icon) and starting.
- [ ] 1.5 Put a browser in full screen (F11). She hides, and comes back after.
- [ ] 1.6 Right-click her and try each menu item.
- [ ] 1.7 Task Manager, after five quiet minutes: write down the CPU and memory of the app and its WebView2 processes.

## 2. Reminders must reach you (10 minutes)

- [ ] 2.1 `set a 10 second timer for tea`, then keep typing elsewhere. She knocks, and your typing is not disturbed.
- [ ] 2.2 `remind me in 2 minutes to stretch`, then quit her, wait three minutes and start her: she tells you that you missed it.
- [ ] 2.3 `remnd me tommorow at 9 to call mom`: she says back tomorrow, 9:00 AM. Then `cancel that`.
- [ ] 2.4 `wake me up in 2 minutes` with her voice muted: she still knocks.
- [ ] 2.5 Right-click, Plans: what you set is there.

## 3. She hears and speaks (10 minutes)

- [ ] 3.1 `what's on my list`: you hear her, and her mouth moves roughly in time. Is the voice good enough to live with?
- [ ] 3.2 Settings, Speech recognition, **Download** (about 150 MB).
- [ ] 3.3 Hold **Ctrl+Alt+Space** with another program in front, say "remind me in two minutes to stretch", let go.
- [ ] 3.4 Hold it and say nothing: nothing is sent, and the Windows microphone icon goes away.

## 4. She controls the PC (10 minutes)

Play a song first, and save your work before 4.4.

- [ ] 4.1 `pause the music`, `play the music`, `next song`. Try Spotify and a browser.
- [ ] 4.2 `pause the music` again when nothing plays: she says so, and nothing starts.
- [ ] 4.3 `set the volume to 30`, `volume up`, `mute the sound`.
- [ ] 4.4 `take a screenshot` (look in Pictures, Screenshots), `show the desktop`, `lock my pc`.
- [ ] 4.5 `open bluetooth settings`, `open my downloads`, `open notepad`, `how's my battery`.
- [ ] 4.6 `what time is it in Tokyo?`, then `and in London?`. Then `10 miles in km`, `20% off 50`.
- [ ] 4.7 `remember that my passport is in the blue drawer`, restart her, `where is my passport?`.

## 5. She is alive (15 minutes)

- [ ] 5.1 Pat her, poke her, double-click her. Watch a full minute without touching her: does anything look broken?
- [ ] 5.2 Drag her so a window's top edge crosses her legs: she sits. Move, resize and minimize that window.
- [ ] 5.3 Drag her to the side of a window that is not maximized: she hides behind it and peeks out. Move the window.
- [ ] 5.4 `let's play hide and seek` with a few windows open.
- [ ] 5.5 Play music: she dances within a few seconds, and stops when you pause.
- [ ] 5.6 Watch her words appear, fall and land.

## 6. Files (5 minutes)

- [ ] 6.1 Drop a photo on her and compress it. The copy is the right way up.
- [ ] 6.2 `tidy my downloads`: she asks first. Say yes, look, then `put them back`. Try it on files you can spare.

## 7. The installer, on another day

- [ ] 7.1 Download the installer **through the browser**, install it, and turn on **Start with Windows**.
- [ ] 7.2 Restart the PC: she appears by herself.
- [ ] 7.3 Install again over it: your reminders are still there.
- [ ] 7.4 Uninstall from Windows Settings.

Making the installer and the first release is in `../runbooks/release.md`.

## Then just live with her for a day

The question no test answers: after three hours, do you still want her on your screen? Write down every time she annoyed
you and every time she made you smile. That list decides what is built next.

## What GitHub's Windows machine already tries

Each push to `main`: she starts and does not crash, a sum, a list item and a timer work, a speech bubble is drawn, the
Windows voice speaks, the talk key arrives, Notepad opens, and recorded speech is recognised. It has no graphics card,
no microphone and no speakers, and nobody looks at her.

More to try for each feature is under "What to try on Windows" in `../slices/`.
