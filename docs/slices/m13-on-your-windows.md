# M13: she sits on your windows

Status: built (ADR-0046). Checked by tests and in the real app on Linux, with made-up windows. Not run on Windows.

## Built

| What | Where |
|---|---|
| Sitting down, riding, moving over, losing and regaining the seat | `crates/brain/src/sitting.rs` |
| Which edges can be sat on | `crates/brain/src/surfaces.rs` (slice 3c) |
| Sitting down while she is still held | `packages/stage/src/seat.ts` |
| "sit on my window", "get down" | `sit` in `crates/planner/src/quick.rs` |
| Her lines (`sit.*`) | `characters/koharu/profile/temperaments.json` |

The clip is `sit.edge`. Without one she sits and swings her legs in code. To look at it in a browser tab: `?demo=perch`.

## What to try on Windows

- Drag her so that a window's top edge crosses her legs. She sits down in your hand; let go.
- Move, resize and minimize that window. Switch to another one that covers her, and back.
- Click a browser tab or the title bar right behind her legs: the click belongs to the window.
- Poke her, pat her and talk to her while she sits. Let a timer run out.
- "Sit on my window" with a window near the top of the screen: she says there is no room.

## What she does up there

Every 8 to 18 seconds, one of these; the code is `IdleDirector` in `packages/stage/src/idle.ts`.

| Where | What |
|---|---|
| On a window | Looks down into it, hums (with notes, no sound), swings her legs, stretches, looks around, tilts her head |
| Behind one | Looks in at the window, looks around, tilts her head |
| Either, late at night | Yawns every other time. She nods off once the PC has been left alone for a few minutes, until she is touched or talked to |

- While a video program is in front she watches the window she sits on.
- She does not hum while music plays, while the user works or late at night. With the pointer near she watches that.
- In hide and seek she keeps still.
- These are added on top of a `sit.edge` clip, so the clip only has to be a calm loop.

To look at one in a browser tab, held half way: `?demo=perch&idle=hum` (or `look_down`, `kick`, `stretch`), `?demo=behind&idle=look_in`.
Asleep: `?demo=perch&late=1&away=1`. Watching: `?demo=perch&doing=video`.
