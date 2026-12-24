# T711 — Menus drawn as they are on ultrawide, in a black 16:9 frame

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba's correction to T710: widening to ultrawide must not change menus or HUDs at
all, nor add a stretching effect. Gate: presentation only. Prerequisites: T708, T710. Build identity: local `main`
after `800d94ff`, package 0.1.2. Source: the selected Steam KH2FM build, validated by each run; the install was
only read.

Evidence (outside the checkout, `%USERPROFILE%\kh2-fullscreen-out\set3`): `--party-camp-tour` with the window
resized live to 2400x1000 and `KH2RW_TOUR_KEYS` through the top page, Settings → Graphics, Sound, and Controls →
Keyboard Setup (the Game Settings overlay).

## Change

- T710's edge continuation (each layout quad at the picture's edge smeared out to the window's edge) is gone; the
  2D layout draws exactly as at 16:9. Quads wholly outside the 16:9 picture (art parked off screen) are still not
  drawn (`Ui2dFrame::fit_to_picture`).
- `Ui2dFrame::menu_bars`: set each frame while a full-screen menu is up (the field camp and its shop, journal,
  world menu and save screens, the game-over screen, the world map camp, the Game Settings overlay). On a view wider
  than 16:9 the sides are then drawn black over everything, so the menu sits in a clean 16:9 frame. In play the
  field still fills the width with the HUD unchanged in the centre.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p visual -p main --locked -- -D warnings`, rustfmt on the changed files | PASS |
| Camp top page, Settings pages and the Game Settings overlay at 2400x1000: unstretched, black sides | PASS (captures `set3`) |
| World map camp, title and cutscene pause at 21:9 | NOT RUN |
| Unit tests | NOT RUN: the two remaining tests do not cover this |

Verdict: PASS for the checked screens. Next: burba's check on his monitor.
