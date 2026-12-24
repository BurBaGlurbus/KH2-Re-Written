# T712 — Menus fill an ultrawide window with their own art, mirrored

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba's correction to T711: no black bars; the menu should fill the sides nicely. Earlier
correction (T710 → T711): no stretching. Gate: presentation only. Prerequisites: T708, T711. Build identity: local
`main` after `fbab70a6`, package 0.1.2. Source: the selected Steam KH2FM build, validated by each run; the install
was only read.

Evidence (outside the checkout, `%USERPROFILE%\kh2-fullscreen-out`): `--party-camp-tour` with the window resized
live to 2400x1000 and `KH2RW_TOUR_KEYS` through the camp top page, Settings → Graphics, Sound, and Controls →
Keyboard Setup (the Game Settings overlay). `set4` mirrored every edge quad; `set5` only full-width ones; `set6` is
this change.

## Change

- T711's black side bars are gone (`menu_bars` removed).
- `Ui2dFrame::fit_to_picture`: on a view wider than 16:9, a layout quad that reaches the picture's left or right
  edge is continued into that side by its own art mirrored at the edge (`mirrored`): same texels at the same scale,
  flipped, so there is no seam and nothing is scaled. The rest of the layout draws exactly as at 16:9; quads wholly
  outside the picture are still not drawn.
- Which quads: at least 90% of the picture wide in general (backdrops, full-width lines: the Game Settings
  overlay's pattern); the camp's draws (`push_menu`, field and world map camps) down to 15%, because its backdrop
  and bands come in pieces. In `set4`, mirroring narrower art flipped the overlay's title text and keyboard
  picture; the 90% floor keeps them as they are.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p visual -p main --locked -- -D warnings`, rustfmt on the changed files | PASS |
| Camp top page and Settings pages at 2400x1000: header and footer bands and the left backdrop continue into the sides, no flipped text or icons | PASS (captures `set6`) |
| Game Settings overlay at 2400x1000: its pattern fills both sides, title and keyboard picture unchanged | PASS (captures `set6`) |
| Shop, journal, title, world map camp and other menus at 21:9; 32:9 | NOT RUN |
| Unit tests | NOT RUN: the two remaining tests do not cover this |

## Uncertainty

The mirror rule is a heuristic over layout quads, not per-screen art: a camp screen with text or a picture at the
edge of a wide piece would show it flipped in the side, and on the camp's right the field shows, lightly darkened,
where no piece reaches the edge. Very wide windows (sides wider than a piece) are filled only as far as the piece
reaches.

Verdict: PASS for the checked screens. Next: burba's look on his monitor; per-screen fixes if any piece mirrors badly.
