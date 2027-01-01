# ADR-0045: She looks out from behind windows
Status: Accepted
Date: 2027-01-01
Related: ADR-0042 (she shares the screen), ADR-0036 (desktop mate), ADR-0007 (the overlay window).

## Context
She is drawn on one transparent window in front of everything, so she can never really be behind another one. The owner wants
her to peek out from behind windows, without the wandering about that was switched off.

## Decision
- **She only looks as if she were behind.** Where the window (and every window in front of it) covers her, her picture is cut
  off and clicks go to the window. Her words, the cards and the close-up are never cut.
- **She goes there for three reasons:** the user lets go of her at a window's side, the user asks ("hide", "let's play hide
  and seek"), or nobody has been at the PC for ten minutes. In the last case she greets them from there and goes back to
  the place she was given. That one falls under the switch "Notice what I'm doing".
- **She is never lost.** If the window closes, or another one covers the spot, she steps out in front.
- Only the rectangles of windows are used, as for sitting on them. No titles, no contents.

## Consequences
A window that is being moved quickly runs ahead of her by up to a twentieth of a second. A maximized window has no side to look out from.
Rounded window corners are treated as square.

## Alternatives
- Really placing her window behind another: everything she draws would go with it, and Windows reorders windows all the time.
- Staying hidden while something covers her: a companion who cannot be found is worse than one who steps forward.
- Pulling herself behind whichever window the user opens over her: too much moving about without being asked.

## Revisit when
She has been used on a real desktop with many windows: does stepping out happen too often?
