# T1316: Ship select's stats box (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode), #164 follow-ups. |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1256 (ship select), T1262 (ability box), T1280 (Teeny window). |
| **Build/source identity** | local main after 5550737b; installed Steam KH2FM PC exe, selected source validated at every run (source manifest 02). |

## Why

T1256 listed "the ship's picture and turning preview (FUN_1402796c0, FUN_14028ac40)" and "the stats boxes
(FUN_140292940, FUN_140292c10)" as not built. Tracing them corrects both labels:

- FUN_140292940 resets the Teeny window and FUN_140292c10 opens the ability box. Both are already built (T1262,
  T1280).
- FUN_1402796c0 only stores a pointer.
- FUN_14028ac40 is not a 3D preview. It is the stats box: the ship's name and five stats around a chart.

## What the executable does

- FUN_14028ac40 runs on each cursor move and page open (callers FUN_140278cb0, FUN_14027a090, FUN_14027a4f0,
  FUN_14027a2c0), with the cursor cell's first plan.
  - It opens frame 0x38 once, with draw callback FUN_14028a530 (the chart), and name 0x33 once. The name's text is
    FUN_14052f180(plan).
  - It kills the five rows and their figures and makes them again. The rows are 0x213..0x217 (DAT_1405b7c90), at
    prio 0x18 and attached to the frame.
  - The row values are:
    - FUN_14052e5d0 (HP: decogumiparam +4 over both lists, 1 with a block of kind 0x269);
    - FUN_14052dfb0 (attack: decogumiparam +6 for the plain blocks, the block table's +0x14 for the parts);
    - FUN_14052fb30 (+0xa), FUN_14052e1f0 (+0xc) and FUN_14052f960 (+8), each over both lists.
  - With no ship, every value is 0.
- FUN_14028a870 draws a value's figures:
  - its last four decimal digits, leading zeros dropped and at least one kept;
  - the digit records 0x1f7..0x200, or the red ones 0x201..0x20a and the minus 0x20b for a negative value;
  - the pitch is the first digit record's group UiPadding (FUN_140271470 case 0 = FUN_140192de0);
  - the last digit sits at half the count's width (the sign counted), and each further figure one pitch left.
- FUN_14028ab90 feeds the chart:
  - each row's corner is DAT_1405b7cc0 = [0, 1, 4, 3, 2];
  - the value is clamped to that corner's minimum (DAT_1405b7c10: 0, 0, -100, 0, -100) and maximum
    (DAT_1405b7c50, by tier: [600, 600, 100, 100, 300], [800, 800, 150, 150, 600], [1000, 1000, 200, 200, 1000]);
  - the tier is FUN_14027f240: with item 0xab, 1 + (item 0xaa held); without it, (item 0xaa held);
  - a negative minimum shifts both the value and the maximum by it.
- FUN_1402948c0 draws the chart as a seven-point fan. Each corner's radius is
  `min((v + 1) / max, 1) * DAT_1405b1c74 + DAT_1406239e4`.
- FUN_14052f180 makes the name. It matches the plan's +0x90 name (16-bit glyph codes) against an exe table
  (PTR_DAT_1407844a0) and returns texts 0x5486 and up. Other names are returned as they are.

## Changes [Rewrite]

- `gummi::blueprint`: `Block::kind` (+2), `Block::attack` (+0x14), `Deco` / `read_deco` (decogumiparam), and
  `Plan::stats` (the five values in row order).
- `gummi::menu::ship`: `Cell::stats`, the box's records and `stat_figures` (FUN_14028a870's digits and places).
  `pages` takes the deco records.
- `visual::gummi_menu`: `show_stats` on each `lay_ship`. The box closes with ship select.
- `GummiData::deco` is loaded from `gumibattle/decogumiparam.bin` (`world_map::ui`).

## Runs

Private: `kh2-issues-out/pass-20261215/runs`. Command: `KH2RW_GUMMI_KEYS=450:4,520:4,600:1000 wm.sh <tag>
--load-image ships.sav --all-worlds --at 5458,-5300 --decide`.

| Run | Result |
|---|---|
| `st1` | an empty cell shows 0 in every row |
| `st3` | Special Models' first ship shows 1468 under the HP gem (the flight's own HP for plan 37, T1314), 380 by the gun and a red -23 by the thruster |

## Checks

- rustfmt --check on the changed files: PASS.
- cargo clippy -p gummi -p visual --all-targets --no-deps -- -D warnings: PASS.
- cargo build --release -p main --locked: PASS.
- Tests: none added (the suite is kept small); the runs are the check.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [Not built] the chart (FUN_14028a530 → FUN_1402948c0) and the name's text (it stays empty, because the glyph
  table is in the exe).
- What +8, +0xa and +0xc measure is [U]. The thruster row's -23 suggests a speed-like stat that can go negative.
- The frame's and name's prio is taken as 1 [I]: FUN_140252b00's second argument is lost in the decompile.
- The bottom two rows sit under the help window at the capture's frame. How the box's own animation places them
  is not checked.

## Verdict

PASS at run level for the five values and their figures. The chart and the name NOT RUN.

## Next

The chart: a filled five-point fan in the menu's quads, from the tables above.
