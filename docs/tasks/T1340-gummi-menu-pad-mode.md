# T1340: Gummi menus' pad mode 4: Triangle toggles EX, L1/R1 turn ship pages (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #164 (follow-up list: "The EX toggle's physical button"). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1256-T1280 (mission and ship select). |
| **Build/source identity** | local main after 02e0d2af; installed Steam KH2FM PC exe. |

## What the executable does

- Every Gummi menu screen (top, mission select, ship select, last check) calls FUN_14039b580(4) and so sets pad
  mode 4. FUN_14039c720 ORs a mode table on top of the base table 0x1405c3420. Mode 4's table is 0x1405c38c0
  (pointer list 0x140749600).
- In that table, raw Triangle (0x1000) gives logical 0x10000. Mission select's EX toggle tests that bit
  (`BT RDX,0x10` at 0x14024ead2). Raw L1 (0x400) gives 0x1000 and raw R1 (0x800) gives 0x2000, which are ship
  select's page turns.

## What changed

- `world_map::gummi_run::menu_pad` turns the World Map pad's L1, R1 and Triangle into mode 4's bits before the
  Gummi menu ticks. Until now no button reached the EX toggle or the page turns; only the tour aid's raw bits did.

## Checks

- cargo build --release -p main --locked: PASS.
- A run pressing Triangle on mission select: PASS (2026-12-16, run `mx1`, below).
- Compared with the installed game: NOT RUN.

## Uncertainty

- The EX prompt's button glyph is not traced.

## Run (2026-12-16)

- Tour aid `KH2RW_GUMMI_PAD=<tick>:<World Map pad bits>,...` added: the bits go through `menu_pad` as a real
  press does (`KH2RW_GUMMI_KEYS` keeps passing the menus' own bits).
- Save: the run folder's `ships.sav` with every EX record's +0x1e set and the checksum resealed (`mkex.py`, private).
- Run `mx1`: World Map at 5458,-5300 with `--decide`; decide at 450 (mission select), Triangle (0x400) at 520,
  decide at 600 (ship select), L1 (0x200) at 680, R1 (0x100) at 760.
  - 520: sound 997110 (0xf36f6, the EX toggle) and the EX plate on the mission banner (capture 560).
  - 680: the page sound 997101 and Original Blueprints (page 0) turned to Special Models (page 1), the left tab's
    page (capture 700). 760: back to Original Blueprints (capture 790), as table 0x1405b6c40 has it.
- Ship select keeps mission select's help text ("Select a Mission Level to fly."): the help setter FUN_1402437b0 is
  called only by mission select (0x1904, FUN_14024ed50, FUN_14024ee90) and the top menu's rows, so the exe keeps it
  too.

## Verdict

PASS at build and unattended-run level; NOT RUN against the game.

## Next

The EX prompt's glyph; a run with Triangle on a level with an unlocked EX record.
