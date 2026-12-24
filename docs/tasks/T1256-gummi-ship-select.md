# T1256: The Gummi menu's ship select, and the chosen ship flown (#142, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1256
- Gate: the Gummi menu's screens; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass; coordinator's brief: ship select after #208)
- Prerequisites: T1157 (the Gummi menu's top and mission select), T1241, T1252
- Build/source identity: local `main` at `5b3644a2` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g120`..`g130`
  and the earlier `issues-20261102\gummi142` decompiles:
  - FUN_14027a4f0 (open), FUN_14024f2c0 (frame), FUN_140279800 (page items), FUN_140278cb0 (grid), FUN_140278810
    (cell usable), FUN_140279d60 (scroll bar), FUN_14027a090 / FUN_140278610 (page turn, title slide),
    FUN_140279ce0 (title), FUN_14024f5d0 / FUN_14024f620 (pages, custom ships), FUN_1402437f0 (plans to slots);
  - FUN_14024e9e0 / FUN_14024ee90 / FUN_140276640 / FUN_140276610 (mission select's banner);
  - the pad table at 0x1405c38c0 (mode 4, set by FUN_14039b580(4) at 0x14024e984 and 0x14024f111).

  Runs: `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\ship1`, `ship2`, `ship3` (scratch save `ships.sav`:
  the Gummi menu save with blueprint items 0xb4, 0xb5, 0xd2 and 0xd3 set to 1).

## What the game does

- Mission select's decide (FUN_14024e9e0) closes the course banner and opens ship select (layout scenes 20, 21).
- Three pages (FUN_14024f5d0):
  - page 0: the 18 custom ships of the save (+0x160, 0x710 apart, used when +0x55a0 is 1);
  - page 1: the planinfo rows of kind 1 whose item is held;
  - page 2: the rows of kind 0 whose item is held.
- A cell is marked "no entry" (FUN_140278810) when it has no first plan, or off page 1 when its blocks are not held.
  The mission's own requirements (FUN_14026b100) are [U], taken as passing.
- The grid (FUN_140278cb0): three columns, at least three rows, three in view from the top row; moves repeat, wraps
  only on a fresh press. Sounds: move 0xf3689, decide 0xf368a, cancel 0xf368b, refused 0xf368c, page 0xf36ed.
- The page's items (FUN_140279800): tab 0x1c+p (prio 0x10, text left-aligned: the cell's name), frame 0x23c+p,
  scroll bar 0x23f+3p..0x241+3p, the cursor 0x20 at prio 0x15, a "no entry" mark 0x24a (prio 0x14) on each unusable
  cell in view. The pitch is the tab group's field 1.
- L1 / R1 (pad mode 4: raw 0x400 / 0x800 to 0x1000 / 0x2000) turn the page: the L/R prompt 0x1c1 plays 0x1c2 or
  0x1c3, the title slides (0x27..0x2c), the old page closes and the new one opens on its first cell.
- Decide copies the cell's plans 0..2 into the flight's slots (FUN_1402437f0) and goes to the last check (scene
  29); cancel goes back to mission select (scenes 18, 17), which opens the banner again (0x1c5).

## Built

- `gummi::blueprint`: `PlanInfo::rows`, `PlanInfo::plan` public, `Plan::is_empty`.
- `gummi::menu::ship`: the pages, cells, `Grid::step` (FUN_140278cb0) and the item and sound constants.
- `visual::gummi_menu`: `Screen::Ship` with the page items, cursor, marks, scroll bar, page turns, decide and
  cancel; `Choice::Fly` carries the ship. [Rewrite] When no page has a ship to fly (the rewrite's own test saves),
  mission select's decide flies straight away, as before.
- `visual::controller::MODE_GUMMI_MENU` (mode 4); the world map reads the pad with it while the Gummi menu is up.
- The world map hands the chosen ship's first plan to the flight (`--plan`), and the flight builds that plan's
  body and parts (`gummi_flight::body::load`).

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p visual -p main --all-targets --no-deps -D warnings` | PASS |
| `ship1`: mission select → ship select, moves, refusals on "no entry" cells, L1/R1 page turns, decide | PASS at run level. The chosen ship (`Plans([37, -1, -1])`) reaches `gummi_flight_start` |
| `ship2`: cancel back to mission select, the banner again, ship select again | PASS at run level. Cursor drawn over the cells |
| `ship3`: route 1 flight with `--plan 37`, captures at 660 and 900 | PASS at run level. That plan's body is built (2060 triangles, 10 of 10 parts), not the Highwind |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The help line keeps mission select's text; what the game shows there on ship select is not traced.
- [Not built] The ship's picture and turning preview (FUN_1402796c0, FUN_14028ac40), the stats boxes
  (FUN_140292940, FUN_140292c10), the NEW marks (0x24c/0x24d), the scroll bar's middle scaling, the Teeny ship
  screen (page 0 with item 0xac), the last check before the flight, and custom ships' plans (they fly the default
  ship).
- The pause menu's and the result's Retry fly the default ship: the world map that hands the flight over is a new
  one, and the plan is not handed back.
- Which of the three slots the flight builds is taken as the first [I].

## Verdict

PASS at run level for ship select's pages, grid, page turns, decide and cancel, and the chosen plan's ship in the
flight. #142 and #164 stay open for the items above and a check against the installed game.

## Next

The ship's preview and stats boxes on ship select, then the last check screen.
