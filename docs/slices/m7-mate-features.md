# M7: dancing, your own character, graphics

Status: built. Checked in the real app on Linux with pretend music and dropped files, and by tests. The Windows parts
(music, battery, download) are type-checked for Windows only.

Ideas come from Mate Engine and Desktop Mate. Everything here is our own code: Mate Engine's license forbids selling
or monetizing work based on it, and its sounds, models and animations are not ours to use.

## Dancing (`voice::beat`, `platform-win/music.rs`, `stage/dance.ts`)

She dances while a media player says it is playing and the PC is making sound. Settings → Character → Dance to music.

- **The sound is never recorded.** Windows is asked only whether a player is playing and how loud it is right now, 100
  times a second. The song's name is not read.
- A steady beat (75 to 150 a minute) sets her speed. Without one, as with a podcast, she only sways gently.
- She stops for anything else: being held, poked, talking, holding a picture. Sitting on a window she only moves her
  upper body.
- Nothing is measured while the setting is off, she is hidden, or a full-screen app is in front.
- A `dance` animation clip replaces the movement made in code. Clips play at their own speed, not on the beat.

## Your own character (`character.rs`)

Drop a `.vrm` file (up to 300 MB) onto her. It is checked, copied next to the settings and put on at once. If it cannot be shown she changes
back by herself, also at the next start. Settings → Character → Change back to Koharu.

Whether you may use a model is up to its license. `COMPANION_VRM` (it was `COMPANION_MODEL`, which also names the AI
model) still picks a file for one run.

## Graphics

Settings → Character → Graphics. See `../architecture/graphics-presets.md`.

## Speech download

Settings → Speech recognition → Download. See ADR-0040 and `m3b-push-to-talk.md`.

## What to try on Windows

- Play a song in Spotify and in a browser: she starts within a few seconds and stops when you pause.
- Watch a video with only talking: she sways at most.
- Plug in headphones while music plays: she keeps dancing.
- Pull the power cable: she draws less often within a second or two.

## Left out on purpose

Several characters at once, a food system, Minecraft and Discord links, workshop and mod tools, bloom. They cost a lot
of upkeep or battery and do not make her a better companion.
