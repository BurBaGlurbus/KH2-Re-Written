# T1280: Ship select's "new" marks and Teeny window (#142, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1280
- Gate: the Gummi menu's screens; no gate moves
- Owner: Claude for burba, 2026-12-13 (issues pass; after T1262)
- Prerequisites: T1256, T1262
- Build/source identity: local `main` at `6e7df79f` plus this change; the release `KH2RW.exe` built from the working
  tree on 2026-12-13; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261213\out` (`d1`..`d7`,
  `r1`, `r2`, `f1`, `a1`):
  - FUN_14028d970, FUN_14028dfb0, FUN_140292b10, FUN_140292950, FUN_1402929a0 and a displacement search for the
    ability box's +0x68 / +0x6c (the capacity and cost);
  - FUN_14027a740 cases 2 and 4, FUN_140279410, FUN_140279720, FUN_140278810, FUN_140278520, FUN_140278560,
    FUN_140279800's end, FUN_140278cb0's tail, FUN_1402922f0, FUN_1402924f0, FUN_140292540 (the "new" marks);
  - FUN_140292680 and its disassembly, FUN_140292830, FUN_1402928b0, FUN_140292940, FUN_1405293b0, FUN_14027a2c0
    (the Teeny window);
  - FUN_140292190, FUN_1402923f0, FUN_140292220, FUN_140292590, FUN_140247b80, FUN_1402471f0, FUN_140247ee0 (the
    cells' pictures, not built).

  Runs: `%USERPROFILE%\kh2-issues-out\pass-20261213\runs\new1`, `teeny1`, `new2`, `teeny2`. Scratch saves:
  `ships.sav` (copied from the 12-10 pass), and `ships_teeny.sav`, the same with item 0xac set to 1 and its
  checksum redone.

## What the game does

- **Capacity and cost.** Ship select's ability box fills a capacity and cost record (FUN_14028d970) on every
  refresh. Nothing on ship select reads it: no instruction touches the box's +0x68 / +0x6c, and the box's own
  routines don't either. The only screen that prints it is the Garage's ability editor (FUN_14028dfb0, "%d/%d" on
  items 0x11c / 0x11e). Nothing to build on ship select.
- **"New" marks.** Each blueprint plan has a state byte at save +0x55a0+0xbe+plan id:
  - when ship select fills its pages (FUN_14027a740 cases 2 and 4: kind-1 rows, then kind-0 rows), an owned row
    at 0 becomes 1, and a row at 3 becomes 4;
  - when a cell comes into view (FUN_140279410 → FUN_140279720), 1 becomes 2; 1 and 2 show BODYSELECT_NEW
    (0x24c), 3 shows BODYSELECT_NEW_HIST (0x24d);
  - after the page opens and after every grid step (FUN_140279800's end, FUN_140278cb0's tail), the cursor's cell at
    2 becomes 3 and its mark turns to 0x24d.

  The mark is the cell's second item (FUN_1402922f0: prio 0x16, at the cell's place). Saved ships (-1) have none.
  The game writes these bytes into the save it holds.
- **Teeny window** (FUN_140292680; FUN_140292940 forces it on open):
  - none for an empty ship;
  - else the cell's Teeny ships (one with a second plan, two with a third), at most the slots left: FUN_1405293b0 (2
    when its flag is set) less the ship's Teeny-slot abilities (item 0x8f);
  - the result is clamped to 2 with `cmova`, an unsigned compare, so slots left below zero show two marks;
  - on a change of count, the old window and marks go at once. TINY_WIN_1 (0x20c) or TINY_WIN_2 (0x20d) opens at
    prio 0x1a with that many marks. The window's flags are all set, so each mark is TINY_ON (0x20f). Each is
    attached to the window, one mark's width (group field 1) left of the last, at y 0.
  - It closes with ship select (FUN_1402928b0).

## Built

- `gummi::menu::ship::PlanStates` (read, fill, shown, cursor, write), `Cell::plan`, the mark constants.
- `gummi::menu::ship::teeny_marks` and `Cell::teeny`.
- `gummi::blueprint::teeny_slots` / `teeny_used`, now shared with `buildable`.
- `visual::gummi_menu`:
  - ship select runs the fill on open, the marks with the cells in view, and the cursor rule after every lay-out;
  - `take_plan_states` hands changed states to the host;
  - `show_teeny` builds the window.
- `main` world map: `ship_pages` also reads the states. After each menu tick, changed states go into both save
  images (the Gummi save and the field image), resealed, with a `gummi_plan_states` log line.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files); `cargo clippy -p gummi -p visual --all-targets --locked --no-deps -D warnings` | PASS |
| `cargo clippy -p main --locked --no-deps -D warnings` | FAIL, not this change: two lints in other sessions' uncommitted files (`test_room/room_simulate.rs:838`, `world_map/made.rs:211`); none in the files touched here |
| `new2` (`ships.sav`): opening ship select, then a page turn to Sample Blueprints, then a step right | PASS at run level. States 0→1 for plans 7, 8, 37, 38 on open. On the blueprint page, 7→2 and 8 (cursor) →3, then 7→3 after the step. Both cells show the faded NEW at tick 700. Special Models then puts 37 (cursor) at 3 and 38 at 2 |
| `new2`: Teeny window on Special Models' first ship (plan 37: two slot abilities, no item 0xac) | PASS at run level. TINY_WIN_2 with two TINY_ON marks (the unsigned clamp); drawn at its layout place, partly under the help bar |
| `teeny2` (`ships_teeny.sav`, item 0xac held): the same ship | PASS at run level: no window (2 slots less 2 used) |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] FUN_1405293b0's flag DAT_1409ba7bc is taken as item 0xac's count, as `buildable` already did. It has no direct
  writer in the exe.
- [I] FUN_14024f5d0 is taken to fill the pages in order 0, 2, 4, so kind 1 is walked before kind 0.
- The rewrite rebuilds all nine cells' marks on a scroll. The game rebuilds only the cells newly in view. The marks
  and states come out the same, because both rules are idempotent for a cell already shown.
- [Not built] the cells' ship pictures. Each cell has a GUMISHIPSPRITE: the plan's ship rendered off screen into a
  256x256 slot by an async task (FUN_140247b80 / FUN_1402471f0). It is drawn at 64x64 on the cell (FUN_140247ee0),
  tinted 0x80808080, or 0x80404040 for "no entry". The world map's Gummi menu draws only 2D quads, so this needs an
  off-screen ship render first.
- The 3D preview, custom ships and Retry's ship remain as in T1256 / T1257.
- The task index (`docs/tasks/README.md`) has another session's uncommitted edits, so this record is not indexed yet.

## Verdict

PASS at run level for the "new" marks and the Teeny window; the capacity and cost are settled as not shown on ship
select. #142 and #164 stay open for the cell pictures, the 3D preview, the T1256 / T1257 items and a check against
the installed game.

## Next

The cells' pictures: an off-screen render of a plan's ship body (`gummi_flight::body`), which the world map's Gummi
menu can draw as a quad.
