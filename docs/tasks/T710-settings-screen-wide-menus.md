# T710 — A Settings screen under Config, more Graphics options, menus across ultrawide

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba's request after T708: some menus are cut on ultrawide; add more to the graphics
settings; instead of extra pages on Config, a new Settings entry below Config holding every setting, the Game
Settings overlay's (opened with X / Square / Esc) included. Gate: presentation and PC conveniences only; no gameplay
gate moves. Prerequisites: T708, T521 (the Game Settings overlay). Build identity: local `main` after `ddf68331`,
package 0.1.2. Source: the selected Steam KH2FM build, validated by each run; the install was only read.

Evidence (outside the checkout, `%USERPROFILE%\kh2-fullscreen-out`): `--party-camp-tour` runs with the window
resized live to 2400x1000, before (`camp1`) and after (`set1`, `set2`); the after runs drive the camp with
`KH2RW_TOUR_KEYS` through the top page, Settings (each page with R2), Config, and Settings → Controls → Keyboard
Setup.

## Cause of the cut menus

On a view wider than 16:9 (T708) the 2D layout keeps its 16:9 proportions in the centre, but the camp's bands and
panels are drawn to the 16:9 edges only, so they stopped short with the field showing beside them.

## Change

- `Ui2dFrame::reach_edges` (run by the 2D layer's `present`): on a wide view, a layout quad at least 15% of the
  picture wide that reaches the picture's left or right edge is continued to the view's edge with its outermost
  texel column (one texel in, so atlas neighbours are never sampled); quads wholly outside the picture are not
  drawn. Draws placed for the view (`full_screen`, `full_view`, `fill`, the new `push_fitted`) are left alone;
  event movies use `push_fitted` and stay 16:9. Narrow edge pieces are not continued (a glow smeared across the
  side painted it solid).
- Camp entry 8, Settings (`pause_menu::SETTINGS_ENTRY`, the rewrite's own text), after Config. Config now shows only
  the exe's page; Settings shows the pages Graphics, Sound, Controls and Other with L2/R2 and takes Decide (as Right,
  or the action row).
- Graphics: Display, Window Size (new; 1280x720 to 3840x2160, applied in Window mode at start and on change), Wide
  Screens (new; Fill or 16:9 bars on ultrawide), Frame Rate, Custom Limit, Resolution, Anti-Aliasing, Brightness,
  Display Brightness and Colorblind Filter with its strength (from the overlay), Motion Smoothing.
- Controls: Confirm Button, Button Icons, Mouse Sensitivity (shown 1.0 to 5.0 as the overlay does), Camera Speed
  (moved from Other), Keyboard Setup (opens the overlay on its Keyboard page: layout and Key Configuration).
- `Settings::bound` (not saved) carries the controls' table; `game_settings::sync_controls` makes the controls follow
  Confirm and Sensitivity changed from the camp, as the overlay's own changes do.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p visual -p main --locked -- -D warnings`, rustfmt on the changed files | PASS |
| Camp at 2400x1000: bands and panels reach both sides; top page lists Settings under Config; Settings pages Graphics, Sound, Controls, Other; Config shows its eight rows only | PASS (captures `set1`) |
| Keyboard Setup opens the overlay on Keyboard (`game_settings_open` at tick 1221) | PASS (captures `set2`) |
| Changing Window Size, Wide Screens, Confirm or Sensitivity from the camp in a live run | NOT RUN |
| World map camp: its Keyboard Setup row does nothing there (no overlay host hooked) | NOT RUN, known gap |
| Shop, journal, title and world map menus at 21:9 | NOT RUN |
| Unit tests | NOT RUN: the two remaining tests do not cover this |

## Uncertainty

Continuing edge columns suits flat bands and translucent panels; art with detail at its edge is smeared at the
sides. Sliding panels that cross the edge get a strip while they move. Before You Stream and Quit Game stay on the
overlay only.

Verdict: PASS for the checked screens. Next: burba's check; hook the world map camp's Keyboard Setup row.
