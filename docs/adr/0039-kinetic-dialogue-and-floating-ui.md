# ADR-0039: Kinetic dialogue and floating UI

Date: 2026-12-31
Status: accepted, not yet checked on Windows.

## Decision

- Her words are drawn as animated letters that appear beside her and fall to the floor or window tops
  (`packages/dialogue`), replacing the subtitle bubble. ADR-0019 expected SDF text and window avoidance; this does
  neither.
- An input bar, a hidden history window and one Plans / Memory / Settings panel replace the chat window in daily use.
  They share the design system in `packages/stage/src/floating` (Svelte).
- An AI reply may carry mood tags such as `[happy]`. Only the dialogue sees them; voice, history and memory get the
  plain words. The guide's `*emphasis*` marks are not asked for, because replies have asterisk actions removed.

## Consequences

The old chat page is still in the tree and can be removed once the new windows work on Windows.
