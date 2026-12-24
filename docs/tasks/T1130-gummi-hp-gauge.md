# T1130 — Gummi flight HUD: the HP gauge and its circle masks (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: Gummi flight presentation only; no gate moves. Prerequisites: T903 (the flight HUD's medal gauge and score on
`sprite.bar`), the ship's HP (`gummi::ship::Hp`). Build identity: local `main` at `a4e0f5b9` plus this change, Rust
1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's
uncommitted edits were in the working tree; this change touches none of their files). Source: the selected Steam
KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g142h1\` .. `g142h5\`, `g142v\`, `g142c_*.txt`, `g142d.txt`, `g142r*.txt`:
FUN_140236360, FUN_140235cd0, FUN_140235a10, FUN_140235610, FUN_140241d10, FUN_140241d70, FUN_1402422d0,
FUN_1402425c0 and the constants they read); the runs `%USERPROFILE%\kh2-issues-out\gummi-20261126\gau1`, `gau2`
(route 1, level 1, autoplay).

## What was left

#142, from T903's list: the HP gauge (gb::MENU_GAUGE), whose two bars are cut by a draw callback the 2D layer had
no way to draw.

## What the game does

- MENU_GAUGE's set-up (FUN_140236360) makes its parts on SEQD 3 of `gumibattle/sprite/<lang>/sprite.bar`: three
  frame parts (groups 0x21, 0x27, 0x2a, each then 0x22, 0x28, 0x2b) shifted 85 right; the ring (0x14); two masks
  (gb::CIRCLE_MASK objects with a draw callback); the bars 0x16 and 0x17, each flagged 0x10 (FUN_1401f40a0) and
  made after its mask; and parts this change does not build (see Uncertainty).
- Its frame (FUN_140235cd0): the ring shows 0x18 while the HP is low (FUN_140226260), else 0x14. The ring, bars and
  masks sit at the second frame part's place plus 0x55. The mask before 0x17 covers (1 − hp/max) · 360°; the one
  before 0x16 covers a share (+0x194, 0 at the start) that then eases toward that by 0.1 a frame, so 0x16 trails a
  hit. All parts fade to 0.3 at 0.05 a tick while the ship is in the bottom-right corner (field x > 120, y > 70) and
  back to 1 when it leaves.
- The mask (FUN_140241d70) writes depth and no colour: its square (side 100, FUN_140241d10) at 16000
  (FUN_1402422d0), then eight triangles from the centre at 48000 (FUN_1402425c0). The cover starts at the square's
  left middle and turns counter-clockwise on screen, eighth by eighth (45°), each eighth's edge point moving along
  the square's side by fmod(angle, 45)/45, cut to an integer. The test is then GREATER, so the flagged bar shows
  only where the cover is not.

## Changes

- `visual::circle_mask`: `CircleMask` (centre, side, degrees) and the convex pieces it leaves visible (the bands
  around the square and the uncovered triangle of each eighth, FUN_1402425c0's points); `clip` cuts a triangle to a
  piece.
- `visual::overlay`: `Ui2dFrame::push_masked`; the mesh builder cuts a masked draw's quads to the visible pieces,
  with their texture and colour carried exactly (no stencil needed).
- `visual::gummi_hud`: the gauge (frame parts, ring, two masked bars, trailing share, fade); `FlightHud::draw` gives
  each bar its mask. `gummi_flight::hud` passes the ship's HP and low flag and draws masked bars with
  `push_masked`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Route 1-1 on autoplay (`gau2`), captures at 1100, 1212, 1240, 6800, 8200 | PASS. At 1100 (177/177) the ring is full; at 1212, seven ticks after a 10-point hit, the bar is cut from the left middle downward with the trailing bar's red piece still showing; at 1240 the trailing bar has caught up; at 6800 (107/177) and 8200 (87/177) the cover reaches past the bottom and right. The medal gauge and score draw as before |
| An earlier run (`gau1`) with the ring 85 units further right | FAIL, fixed: the context here already holds the frame's shift |
| The low-HP ring (0x18) | NOT RUN: the run never fell below 30% |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Not built: the row of 0x1b parts (one per FUN_1401f8140(·, 4), lit 0x1a by a count), the SEQD 2 part
  (FUN_1401ffad0), the 0x1d part and its text (FUN_140225e00), and the second frame part's groups 0x23..0x25
  (FUN_1401ffdb0, the ship's +0x140c bit 1, not traced).
- The bars are taken to lie behind the cover's depth and in front of the square's (FUN_1401f3f30's last argument,
  2000, was not traced to a depth); the captures match that reading.
- Outside the mask's square the bars are drawn (the depth there is the frame's clear).

## Verdict

PASS for the change: the HP gauge shows the ship's HP and trails each hit.

## Next task

#142: MENU_RANK, MENU_ITEM, the gauge's remaining parts.
