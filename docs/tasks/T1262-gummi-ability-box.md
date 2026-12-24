# T1262: Ship select's ability box (#142, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1262
- Gate: the Gummi menu's screens; no gate moves
- Owner: Claude for burba, 2026-12-11 (issues pass; after T1257)
- Prerequisites: T1256
- Build/source identity: local `main` at `97ab1ec1` plus this change; the release `KH2RW.exe` built from it on
  2026-12-11; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g135`..`g142`
  and a capstone disassembly of FUN_1402929b0's icon loop:
  - FUN_14027a4f0 / FUN_14027a2c0 (the boxes on open);
  - FUN_140278cb0's tail (the boxes after each grid step);
  - FUN_140292ca0, FUN_1402929b0 (ABILITY_DISPWIN and its icons);
  - FUN_14052de60, FUN_14052de00, FUN_140528fb0 (the plan's ability list, blocks by id);
  - FUN_1405294a0 / FUN_1405293d0 (`gumimenu/gumiblockdata.bin` is the table);
  - FUN_140192e40 / FUN_140192e60 (group +0x10 / +0x14);
  - FUN_140292680, FUN_140292940 (the Teeny window, below);
  - FUN_14028d970 (capacity and cost).

  Runs: `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\ship6` (scratch save `ships.sav`, as T1256).

## What the game does

- Ship select opens ABILITY_DISPWIN (0x11b, prio 0x17) once, at its own layout place. On opening, and after every
  grid step, FUN_1402929b0 fills it with the cursor's ship's first plan:
  - the old icons go;
  - the plan's ability list (+0xc count, at most 12; +0xdc's offset; up to the first id below 1) gives one icon
    each;
  - the icon is the block's +0x34 record (ABILITY_ICON*, seq 1), found by id in the block table;
  - the icons are opened at prio 0x18 and attached to the box, two to a row;
  - each sits the icon group's +0x10 across and +0x14 down from the last.
- An empty plan shows none.
- The same refresh keeps a capacity and a cost (FUN_14028d970):
  - the capacity is item 0xae's count x 4 + 8, at most 99;
  - the cost is the sum of the listed blocks' +0xc.

## Built

- `gummi::blueprint::Block::icon` (+0x34) and `Plan::ability_icons`.
- `gummi::menu::ship::Cell::icons` and the box's constants.
- `visual::gummi_menu`:
  - the box and its icons, refreshed in `lay_ship` (open, moves, page turns), closed with ship select;
  - items attached across layout sequences now follow their parent (`Item::anchor`). Until now, an item on another
    sequence was simply not attached.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p visual --all-targets --no-deps -D warnings` | PASS |
| `ship6`: ship select on "Special Models", with the cursor on an empty cell, then on plan 37 | PASS at run level. "Ability Units" box drawn: empty for the empty cell, two icons side by side for plan 37 (its two 0x3f5 blocks) |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [Not built]:
  - the capacity and cost numbers;
  - the Teeny window (FUN_140292680: TINY_WIN_1/2 with TINY_ON/OFF marks, counting plans 1 and 2 against
    FUN_1405293b0's flag DAT_1409ba7bc and the plan's 0x8f blocks);
  - the ships' pictures in the cells (FUN_140279410, FUN_140292260, FUN_1402925d0);
  - the 3D preview (FUN_14028ac40, FUN_14025d5a0).
- The anchored items do not take their parent's alpha.

## Verdict

PASS at run level for the ability box. #142 and #164 stay open for the items above, the ones listed in T1256 and
T1257, and a check against the installed game.

## Next

The capacity and cost numbers, then the cell pictures.
