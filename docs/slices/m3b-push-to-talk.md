# M3b: push-to-talk

Status: built. Checked on Linux with a stand-in microphone and speech program, and the microphone code is
type-checked for Windows. Not run on Windows, so no real speech has been recognised yet.

## Set up (once)

Settings → Speech recognition → **Download** (about 150 MB, from GitHub and Hugging Face; see ADR-0040). By hand, put
`whisper-cli.exe` with its DLL files (`whisper-bin-x64.zip`, whisper.cpp v1.9.2) and `ggml-base.en.bin` in
`%APPDATA%\dev.companion.stage\speech`.

## How to use it

Hold the microphone button in the chat window (or focus it and hold Space), speak, and let go. What she heard is
sent like a typed message. One recording is at most 30 seconds. She stops talking while the button is held.

## What to try on Windows

- Say `remind me in two minutes to stretch`: the words appear, and she confirms the reminder.
- Hold, say nothing, let go: nothing is sent.
- Close the chat window while holding: the Windows microphone icon goes away.
- Before setting up the folder: the button says where to download them.

## Privacy

The microphone is open only while the button is held. Recognition runs on this PC and nothing is sent anywhere.
The recording is written to `speech\heard.wav`, read, and deleted. If the app is killed in the middle, that file
can be left behind. What she heard is then treated exactly like typed text, including going to your AI service if
you have connected one.

## Security

The app runs `whisper-cli.exe` from that folder, with fixed arguments and no shell. Put only the official download
there: anything with that name is run.

## Not built yet

The panic hotkey and wake word of ADR-0020.
