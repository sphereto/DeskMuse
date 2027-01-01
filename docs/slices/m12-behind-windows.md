# M12: she looks out from behind your windows

Status: built (ADR-0045). Checked by tests and in the real app on Linux, with made-up windows. Not run on Windows.

## Built

| What | Where |
|---|---|
| Which window sides she can use, and what covers her there | `crates/brain/src/behind.rs` |
| Leaning out, ducking, snapping to a side while she is held | `packages/stage/src/peek.ts` |
| Cutting her picture off | `packages/stage/src/occluder.ts`; for clicks, `Shape::Cut` in `crates/overlay-core` |
| Hide and seek, and hiding while nobody is there | `Hiding` in `apps/stage/src-tauri/src/engine.rs` |
| "hide", "hide and seek", "come out", "I give up" | `hide` in `crates/planner/src/quick.rs` |
| Her lines (`hide.*`) | `characters/koharu/profile/temperaments.json` |

To look at it in a browser tab: `?demo=behind`, `behindRight`, `seek`, `seekRight`.

In the app on Linux, `COMPANION_FAKE_WINDOWS=@file` gives her windows and `COMPANION_FAKE_IDLE_MS=@file` an empty chair.

## What to try on Windows

- Drag her to the left or right side of a window that is not maximized. She is cut off while you still hold her; let go.
- Move that window, slowly and fast. Resize it. Minimize it: she steps out.
- Point at her: she leans out further. Click on the window where she is hidden: the click belongs to the window.
- "Let's play hide and seek" with several windows open. Click her, or wait for her hints.
- Leave the PC for ten minutes with a window open.

## Next

- A clip slot for looking out, which has to work mirrored for the other side.
- Her fingers on the window's edge: they would have to be drawn in front of the cut.
