# Design rules

For every window the app draws. `tokens.css` holds the values; `ui/` holds the parts; `design.test.ts` enforces the
first rule.

## Rules
1. **No raw values.** Colours, font sizes, weights and corner radii come from `tokens.css`. If one is missing, add a
   token there with its dark value; do not write it in a component.
2. **Reuse before you draw.** Look in `ui/` first. A new part goes in `ui/` if a second screen could use it.
3. **One font:** Manrope (`--font`), bundled in `public/fonts`. Menus drawn by Windows keep the system font.
4. **Space in steps of 4** (`--space-*`). 16 around a window's content, 12 between cards.
5. **One primary button** per group of actions. On a row, only the one action people
   use most stays in sight; the rest go in its `Menu` (the three dots). What takes something away is marked `danger`:
   red, last, under a line. If it cannot be undone it also asks once more (`confirm`).
6. **Switch for a setting, Checkbox for a list item.** A switch applies at once, unless it sits in a form with Save.
7. **Related things share a Card**, one item per Row. Highlight a card only for what needs attention now.
8. **Accessible by default:** every icon button has a label, every field a label, focus is always visible, text keeps
   4.5:1 contrast in both themes, motion stops under reduced motion.
9. **Character-neutral:** no character's name or colours in the interface.
10. **Plain words.** Sentence case, short, say what happened and what to do.

## Tokens
| Group | Tokens | Values |
|---|---|---|
| Text | `--text-xs sm md lg xl` | 11, 12, 14, 16, 18 |
| Weight | `--weight-body medium bold title` | 500, 600, 700, 800 |
| Space | `--space-1 … 5` | 4, 8, 12, 16, 20 |
| Radius | `--radius-check segment control card bubble pill` | 6, 10, 12, 14, 18, full |
| Size | `--size-icon-button control row row-tall header bar` | 36, 40, 40, 52, 64, 52 |

| Colour | Use | Light | Dark |
|---|---|---|---|
| `--color-paper` | window background | #f6f7fa | #15161c |
| `--color-card` | cards, headers, bar | #ffffff | #1e2028 |
| `--color-ink` | text | #15161c | #eef0f5 |
| `--color-muted` | secondary text | #596072 | #a0a7b8 |
| `--color-line` | borders, dividers | #e6e8ef | #31343f |
| `--color-track` | tab rail, hover | #eceef3 | #292c36 |
| `--color-accent` | primary action, focus | #3f66a6 | #93b4e6 |
| `--color-on-accent` | text on accent | #ffffff | #11131a |
| `--color-accent-soft` | your messages, due reminder | #e8eef8 | #26344d |
| `--color-danger-soft` | behind a destructive menu item | #fbecea | #3b2628 |
| `--color-danger` | errors, destructive | #a8362f | #f08b83 |

## Parts (`ui/`)
| Part | For |
|---|---|
| `Header` | top of a window: title or tabs, and Close |
| `Tabs` | switching pages within a window |
| `Page` | scrolling body, with an optional fixed action bar |
| `Card`, `Row` | grouped content |
| `Button` | `primary`, `secondary`, `quiet` |
| `IconButton`, `Icon` | actions shown as a picture |
| `Menu` | the three dots: every other action on a row, a card or a window |
| `Switch`, `Checkbox` | on/off, ticked off |

Text boxes and drop-downs use `class="field"`.

## A new window
Import `base.css` in its entry file, start with `Header`, put content in `Page` and `Card`, add it to
`vite.config.ts` and to the capability file.

## The character menu

`Wheel.svelte` is the right-click menu; `wheel.ts` holds its items, geometry and the four looks (frosted ring, the
default; side arc; halo; compact card). The look is chosen in Settings. Keep six actions at most on the first ring
and put rarer ones on More (the card shows them all). Every action needs a name and an icon from `ui/icons.ts`.
The frost blurs only what is drawn in the same window.
