# ADR-0046: She sits on windows without gravity
Status: Accepted
Date: 2027-01-01
Related: ADR-0036 (she stays put), ADR-0045 (behind windows)

## Context
Sitting on a window's top edge came with falling: only with the gravity setting on, which is off by default, did she land on
one. Hiding behind a window showed a better way: she shows where she will go while she is still held.

## Decision
- **Held with a window's top edge across her legs she sits down on it**, and stays when let go. Elsewhere she stays where she
  is put, as before. Asked to ("sit on my window"), she takes the front-most window and keeps off its buttons.
- **A seat that is gone is waited for.** Covered or closed for more than 0.6 s, she gets up on the spot. When the same window's
  edge is free again and nobody has moved her, she sits down again. People switch windows all day; otherwise every switch
  would cost her the seat. With gravity on she falls, as before.
- **She reacts without getting up** to pokes, pats and talk.
- **Clicks below the edge belong to the window**, so her legs never block its title bar or tabs.

## Consequences
She cannot be left standing with a window's top edge across her legs, unless the window is opened or moved there afterwards.
Windows close to the top of the screen offer no seat, because her head would not fit; at her usual size that is 170 px.

## Alternatives
- Turning gravity on by default: then she could not be put in the middle of the screen.
- Staying seated in the air while another window covers the edge: it looks like a mistake.

## Revisit when
She has been used on a small laptop screen, where most windows start near the top.
