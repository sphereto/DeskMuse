# ADR-0042: She fills the screen when something is due, and notices which app is in front
Status: Accepted
Date: 2026-12-31
Related: ADR-0041 (she knows you), ADR-0036 (desktop mate), ADR-0037 (opening apps).

## Context
A reminder from a small figure in the corner is easy to miss, and the owner asked for the opposite: she disappears, then
comes back huge. The owner also wants her to share what happens on the screen, without wandering about by herself.

## Decision
- **When something is due** she vanishes, comes up in front of everything, knocks on the glass and says it. Only the card
  with "Done" and "5 more minutes" takes clicks; every other click still reaches the program behind her. Unanswered, she
  goes back after a minute. Never over a full-screen app: she shows it once that is closed.
- **An alarm is its own kind** ("wake me up at 7"). It calls every minute, up to ten times, a little louder each time.
  It knocks even while her voice is muted, because it was asked for. It cannot wake a PC that is asleep, and she says so.
- **She may know which program is in front, by its file alone.** Never the window's title, its contents or an address. It
  is reduced to game, video, work or other at once; the name is not kept, written to the log or given to an AI.
- From that: a word at the start of a game and after a long one, a break after about 100 minutes of work, sitting down
  for a video, no questions during work or a video. Late at night she gets heavy eyes and, when nobody is at the PC,
  falls asleep until she is touched or spoken to.
- Both have a switch in the settings, on by default. The limits of ADR-0041 hold.

## Consequences
A video or a game in a browser looks like any browser, so she does not notice it. Knowing would take the title, which
often says more than anyone wants to share.

## Alternatives
- Reading window titles: see above.
- A Windows notification: what every other app does.
- Pulling at the mouse pointer: takes control away from someone who may be about to click.

## Revisit when
She has been lived with for two weeks: is she too much in the way?
