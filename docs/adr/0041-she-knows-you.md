# ADR-0041: She remembers what is ahead of you, and may speak first
Status: Accepted
Date: 2026-12-31
Related: ADR-0036 (desktop mate), ADR-0013 (memory). Replaces one rule of ADR-0036: that she speaks unprompted only for something the user asked for.

## Context
ADR-0036 made her presentable but silent. The owner now wants her to feel highly alive. What makes a character feel alive
is less that she moves by herself than that she knows you: she remembers tomorrow's exam and asks how it went. Companion
apps also show the danger: many of them answer a goodbye with guilt.

## Decision
- **She may speak first, for a reason about the user:** a greeting on the first use of a day or after an hour away, a
  question about something the user said was coming up, a special day, a late night. A switch turns all of it off.
- **Limits:** 20 minutes between two of these, never into a conversation or over a full-screen app, only with somebody at
  the PC, each question once and not later than three days after.
- **Closeness is the number of days spent together.** It cannot be hurried and never goes down. There are no points, no
  streaks, no decay and no jealousy, and no line may make the user feel guilty for being away. The AI is told the same.
- **Temperaments** (sweet, tsundere, kuudere, dandere, genki) change her words and the AI's instructions, never what she
  can do or how reliable she is.
- Everything works by rule on the PC. With an AI, its answer is used and it is told what is coming up (not while
  remembering is off).

## Consequences
`crates/heart` holds all of it; the life simulation stays off. Rules miss oddly worded plans, which is better than asking
about something that never was.

## Alternatives
- An affection score: easy to farm, and a falling one punishes people for having a life.
- Letting an AI decide when to speak: costs money around the clock and cannot be tested.

## Revisit when
She has been lived with for two weeks: too quiet, or too much?
