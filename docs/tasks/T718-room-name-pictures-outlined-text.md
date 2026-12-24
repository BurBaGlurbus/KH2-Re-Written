# T718 — Room names show the game's own pictures; the exit guide and level-up text are white with a black outline

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba (through the project coordinator): room name titles should be the game's own
room name images instead of grey text; the text shown near a room's exit and the level-up notification should be
white with a black outline. Gate: none advanced. Prerequisites: the area change and exit guide (T097, T114), the
level-up panels (drivefx-02). Build identity: local `main` after `a6780dc9`. Source: the selected Steam KH2FM
build, validated by each run; the install was only read.

Evidence, private and outside the checkout: decompiles in
`%LOCALAPPDATA%\KH2FinalRewrite\research\place-name-20261114\d1`, `d2` (FUN_140168080, FUN_1401684b0,
FUN_14016a900, FUN_14016b3c0, FUN_1403aeed0, FUN_1402ecbd0, FUN_1401501d0); runs and captures in
`%USERPROFILE%\kh2-place-out\` (`before-*` from the build before the change, `after-*` from this one).

## What the exe does

- FUN_140168080 (area 2D init, on entering a different area): when the area object's +0xd0 / +0xd8 (the type 24
  IMGD and type 25 SEQD named `telo` in the localized bar `map/<lang>/<area>.bar`, area-spec §2.1) exist, it starts
  `dk::BILLBOARD_PLACE` (task 20000) through FUN_14016a900(obj, 20000, seqd, image, group, 0, 0); group 1 when
  game mode DAT_140716750 is 1 or 2 and FUN_1402ecbd0(world) (world 4 and story flag 0x108b), else 0. The sprite
  dies when its group stops playing (FUN_14016b3c0). Only an area with no picture falls back to
  `dk::BILLBOARD_PLACE_M`, the 120-frame text. Every tt area tried, and hb09, has `telo` plus its `US_<area>_bar0.dds`.
- The exit guide (FUN_140168350) draws with FUN_1403aeed0(font 2, text, 256, 384, 0x80ffffff, 0, anchor 4). Font 2
  is the outline type (camp-text §1.3): before each glyph 8 black copies at half alpha, at (±2,0), (0,±2),
  (±22/16, ±22/16) px. Colour 0xff is 2.0 in 0x80 units, which lifts the grey HD system-font texels to white; the
  rewrite drew 1.0, hence grey.
- The level-up panels draw in font 1 (title, level) and font 0 (lines) at 0x80e5e5e5 (drivefx2 §1).

## Change

- `room_area::PlaceBanner`, `place_banner`: the area's `telo` sheet through `hud::load` (picture group as above,
  the game-mode test taken as met [I]), played one frame per tick outside transitions and dropped when the group
  finishes; the text banner stays for an area without one. The opening room and every area change use it, and
  `area_load` logs a `place_banner` event.
- `room_hud`: the picture draws at the frame origin; the text banner and the exit guide draw white (0x80ffffff)
  in font 2's outline (`sprite_player::TEXT_WHITE`, `outline_glyphs`).
- `level_up`: title, level and both lines white in font 2's outline. This is burba's order, not the exe (font 0/1,
  0xe5e5e5); do not "fix" it back.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo build --locked --release -p main` | PASS |
| `cargo clippy --locked -p main -p visual --release -- -D warnings` | FAIL outside this change: one error in `drive_room.rs`, another session's uncommitted edit; none in the files this task changed |
| area-tt06-walk run, ticks 60..1500: tt06, tt03 and tt37 show their pictures (one group, play count 1, gone after it ends); "???" exit guide white with outline | PASS |
| `--growth-tour` arena run: panels' text white with outline | PASS |
| Hollow Bastion group 1 after flag 0x108b; other languages than us | NOT RUN |
| Unit tests | NOT RUN (none covers this; owner's two-test rule) |

Verdict: PASS for the pictures in Twilight Town and the white outlined text. Uncertainty: DAT_140716750's
meaning; the picture's draw priority against message windows is kept as the old banner's place. Next: check an
area with no `telo` (the text fallback) and Hollow Bastion's second group.
