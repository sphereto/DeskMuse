# ADR-0047: Small things she does to the PC without asking

Status: Accepted
Date: 2027-01-02
Supersedes / Related: ADR-0015, ADR-0016, ADR-0037, ADR-0043

## Context
An assistant should pause the music, lock the PC or open the Bluetooth settings when told to. Asking "are you sure?"
each time would make her slower than doing it by hand.

## Decision
A closed list of actions happens at once, from the user's own typed or spoken words only: media keys, the volume,
locking the screen, a screenshot, showing the desktop, reading the battery, opening one of six personal folders, and
opening one of sixteen pages of the Windows settings. AI replies can never reach them. Nothing on the list closes a
program, deletes anything or can lose work; shutting down, restarting, sleeping and closing apps are left out for that
reason.

## Consequences
A misheard sentence can at worst pause a song, save a picture or lock the screen. A screenshot is saved by Windows
itself under Pictures, and she does not look at it.

## Alternatives
Ask first, as for tidying files (ADR-0043): right for changes that are hard to undo, too slow for these.

## Revisit when
Somebody asks for shutting down or closing apps, which would need her to ask first.
