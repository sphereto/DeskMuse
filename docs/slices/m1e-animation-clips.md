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
| `idle.yawn.vrma` | Every other gesture late at night. Her eyes and mouth are added by the app |
| `reaction.pat.vrma` | When she is pleased (a pat) |
| `reaction.poke.vrma` | When poked |
| `reaction.alert.vrma` | When a reminder or timer is due |
| `gesture.talk.vrma` | While she answers you |
| `sit.edge.vrma` | Loops while she sits on a window. Keep it calm: the app adds stretching, looking down, humming and nodding off on top |
| `sit.floor.vrma` | Loops while she sits on the floor, watching a video with you |
| `sleep.floor.vrma` | Loops while she sleeps (late at night, when you have been away a little) |
| `held.dangle.vrma` | Loops while you hold her |
| `dance.vrma` | Loops while music plays |
| `due.knock.vrma` | When she fills the screen for a reminder, timer or alarm; again every few seconds |

A slot without a file keeps the movement made in code. A file that cannot be read is skipped, and the reason is in the
log (`COMPANION_LOG=1`).

## What is taken from a clip

- Bone rotations, and hip movement (except while sitting or held, where the Stage places her).
- In `sit.floor` and `sleep.floor` the clip's own hip height counts, so she can sit, kneel or lie down. Without hip movement
  in the clip, she is lowered as if sitting.
- Not expressions or eye direction: her face stays driven by what is happening.
- She keeps watching the pointer on top of the clip.
- A one-off clip longer than its reaction plays to its end, unless something else needs her.

## Knocking

The rings on the glass and the shake come when the knuckles in the clip hit. The app finds those moments itself: the hand that
comes furthest forward, each time it stops there and goes back at least 1 cm. Either hand will do.

- Only her head, shoulders and chest are on screen, and the card covers the middle: keep the fist beside her face.
- Two knocks fit the sound, which is not taken from the clip. It is four from the third call on.
- 1.5 to 3 seconds is a good length. She rests between rounds.
- A clip without such a moment still plays, without rings.

## Note on licences

Clips you add are yours to check. Add any that ship with the app to `docs/measurements/asset-ledger.md` first.

## Her arms stay out of her body

`packages/stage/src/body-shape.ts` measures her outline from the model when it loads (trunk, thighs, sleeves). After every
pose, made in code or played from a clip, an arm that would be inside her is swung out at the shoulder, by as little as will
do and eased over a few frames. A clip made on a slimmer body therefore still looks right on her sweater.

- It moves only the upper arms, by 40 degrees at most. Hands may rest on her: about 8 mm of give is allowed.
- It does not keep her hands out of each other, or out of her face. A clip has to get those right itself.
- Seated, her hands lie on her thighs (`LAP` in `vrm.ts`) unless a `sit.edge` clip moves her arms.
- Hair that the model gives no weight gets a little, so it falls when she bows her head.

## Nothing starts and stops all at once

`packages/stage/src/flow.ts` goes over every pose made in code: her head leads, then her chest, her arms, and her hands trail
and settle last. Looking aside, her body joins in a moment after her head. Her hips, legs and feet are left out, or her feet
would slide, and so are holding a picture and knocking, which must be exactly in place. Clips are played as they were made:
put this overlap into them yourself.

## Body language, standing and walking

All of this is made in code and is replaced by a clip for the same moment.

- `packages/stage/src/arms.ts`: places for her hands (in front, behind her back, on her hips, together at her chest, palms up,
  over her mouth, one hand out, on her thighs). The angles were solved for on Koharu, like the ones for sitting.
- `standing.ts`: what she does while she just stands. She changes about every 15 seconds.
- `reactions.ts`: each reaction now has hands and a lean as well as a face. Hands on her hips when she is annoyed, together at
  her chest when she is happy, palms up when she is startled, in front of her when she is upset. When she talks, how long the
  line lasts picks the gesture. A reaction shorter than 0.9 s leaves her arms alone.
- `gait.ts`: the walk. Her standing leg moves back exactly as fast as she walks, so the foot stays where it landed. The heel
  lands first, the toes leave last, her hips turn and dip with each step and her shoulders turn the other way.
- Yawning, a hand covers her mouth. On the floor she kneels with her feet under her. Picked up, her legs paddle.

While she changes how she stands or sits, the Stage draws at the `IDLE` rate; at the resting rate the change would stutter.

## Ways of sitting

`packages/stage/src/sitting.ts` holds four ways of sitting on an edge: knees together with the toes turned in, one foot over the
other with her hands on the edge, both legs to one side, and one leg over the other. She starts with the first and changes
about every 16 seconds: a foot goes up and over, her hands follow, and she glances down at it. Asleep she stays as she is.
A `sit.edge` clip replaces all of this.

Stretching (`idle.stretch` in `idle.ts`) draws her hands in, pushes them up until they meet above her head, pulls to one side,
and comes down by the outside. Over a `sit.edge` clip it borrows her arms and gives them back.
