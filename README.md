<img src="docs/brand/banner.png" alt="DeskMuse, your virtual companion" width="100%" />

Koharu lives on your Windows desktop. She talks and listens, keeps your reminders and lists, and helps with small everyday things.

> **Early version.** Expect rough edges.

## What she can do

| Ask her | She will |
|---|---|
| “what time is it?”, “what is 18 × 24?” | Tell you the time or do the sum |
| “remind me to stretch in 20 minutes” | Remind you |
| “don't let me forget to call mum after dinner” | Work out the time, and say it back |
| “wake me up at 7” | Knock on your screen until you're up (leave the PC on and awake) |
| “timer 5 minutes tea”, “how long is left?” | Run a timer and say what's left |
| “what's on my list?” | Read your list and reminders |
| “open notepad”, “open youtube.com” | Open the app or the site |
| “when I say study time, open notepad and set a timer for 25 minutes” | Remember it, and do both when you say “study time” |
| “tidy my downloads” | Sort the files into folders once you say yes, and put them back if you ask |
| Drop a document on her: “summarize it” | Read it and tell you what matters (needs an AI) |
| “volume up”, “mute the sound” | Change your PC's volume |
| “pause the music”, “next song” | Control what's playing |
| “lock my PC”, “take a screenshot”, “open Bluetooth settings” | Do it |
| “remember that my passport is in the blue drawer” | Tell you when you ask “where is my passport?” |
| “what time is it in Tokyo?”, then “and in London?” | Tell you both |
| “how many days until Christmas?”, “10 miles in km”, “20% off 50” | Work it out |

Type to her, or hold **Ctrl+Alt+Space** and speak. Chatting with an AI model is optional: Anthropic, or an OpenAI-style service such as a local Ollama.

## Try it

Get the newest `DeskMuse_…_x64-setup.exe` from [Releases](../../releases) and open it. It needs Windows 10 (22H2) or 11, and no administrator rights. Windows will warn that it doesn't know the file, because it isn't signed yet: choose **More info**, then **Run anyway**.

**No release there yet, or want the newest test build?**

1. Open the [Actions tab](../../actions/workflows/ci.yml) and pick a recent successful **ci** run on `main`.
2. Download **DeskMuse-test-windows** (needs a GitHub account).
3. Unzip it and run `run-stage.ps1`.

Speaking to her needs a one-time [speech recognition download](docs/slices/m3b-push-to-talk.md).

## Privacy

- The quick commands above are handled on your PC.
- A document or copied text goes to an AI service only after you say yes to it.
- She notices whether a game, a video player or a work app is in front, from the program's file only, never its title or contents. That stays on your PC, and Settings turns it off.
- Speech is turned into text on your PC.
- Weather sends your city to Open-Meteo, only when you ask.
- If you turn on an AI service, your chats go to that service.

## Build from source

See the [local development guide](docs/guides/local-dev.md). `./scripts/check.ps1` runs the checks.

## Credits and licence

- Koharu's model: “FREE 3” by AnimeFreak, from VRoid Hub, under [its own terms](docs/measurements/asset-ledger.md).
- Fonts: Outfit and Manrope, SIL Open Font License.
- Weather data: Open-Meteo.com, CC BY 4.0.
- No licence has been chosen for the code yet, so all rights are reserved.
