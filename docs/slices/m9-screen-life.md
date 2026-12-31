# M9: she shares your screen

Status: M9a built. Checked by tests and in the real app on Linux. Not run on Windows.

## M9a. Built (ADR-0042)

- **Something is due:** she vanishes, fills the screen, knocks and says it. `packages/stage/src/loom.ts` has the timing,
  `cards.ts` the buttons, `engine.rs` decides when. "Done", "I'm up", "5 more minutes" work as buttons, typed or spoken.
- **Alarms:** "wake me up at 7", "set an alarm for 6:15". They call every minute and get louder.
- **Which app is in front:** `crates/heart/src/screen.rs` has the lists of programs and what she says about them.
- **Night:** `packages/stage/src/around.ts`.
- **Muted:** she holds up a sign for a few seconds.

To look at it in a browser tab: `?due=tea`, `?due=&kind=alarm&times=3`, `?muted=1`, `?doing=video`, `?late=1&away=1`.

## Next

- Clips would replace the movements made in code: a slot for knocking, one for sleeping, one for a yawn.
- Peeking out from behind a window. She is always in front, so it needs her picture cut off at the window's edge.
- **The assistant half:** summaries of dropped text and files, one request that does several things, and permission
  prompts with a log before she may change anything.

## What to try on Windows

- "Set a 10 second timer for tea" while typing somewhere: the typing must go on undisturbed.
- The same during a full-screen game: nothing until it is closed, then she comes.
- "Wake me up in 2 minutes" with her voice muted: she still knocks.
- Start a game from Steam in a window; close it after half an hour.
- Leave her alone after midnight for five minutes, then pat her.
