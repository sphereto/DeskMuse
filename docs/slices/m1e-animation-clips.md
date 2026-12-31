# M1e: animation clips

Status: built. Checked on Linux with a tiny generated clip: unit tests on a 1.0 model and the built-in 0.x model, and
the real app under a virtual display. No real clip has been tried yet. Not run on Windows.

## How to use it

Drop `.vrma` files, named after the slot, onto her. She keeps a copy and plays the last one once, straight away. The
folder is shown in Settings → Model, pricing and advanced → Animation clips.

Several clips for one slot: add a name after a dot (`dance.salsa.vrma`, `idle.stand.a.vrma`). She picks a different one
each time, and moves a loop on to another after a full pass.

**Clips that ship with her** go in `characters/koharu/animations/` and are built into the app. If the user fills a
slot, their clips are used there instead of hers.

| File | When it plays |
|---|---|
| `idle.stand.vrma` | Loops while she stands |
| `idle.look_around`, `idle.shift_weight`, `idle.stretch`, `idle.tilt_head` | Replaces that gesture; lasts as long as the clip |
| `reaction.pat.vrma` | When she is pleased (a pat) |
| `reaction.poke.vrma` | When poked |
| `reaction.alert.vrma` | When a reminder or timer is due |
| `gesture.talk.vrma` | While she answers you |
| `sit.edge.vrma` | Loops while she sits on a window |
| `held.dangle.vrma` | Loops while you hold her |
| `dance.vrma` | Loops while music plays |

A slot without a file keeps the movement made in code. A file that cannot be read is skipped, and the reason is in the
log (`COMPANION_LOG=1`).

## What is taken from a clip

- Bone rotations, and hip movement (except while sitting or held, where the Stage places her).
- Not expressions or eye direction: her face stays driven by what is happening.
- She keeps watching the pointer on top of the clip.
- A one-off clip longer than its reaction plays to its end, unless something else needs her.

## Note on licences

Clips you add are yours to check. Add any that ship with the app to `docs/measurements/asset-ledger.md` first.
