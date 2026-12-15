# T1340: Gummi menus' pad mode 4: Triangle toggles EX, L1/R1 turn ship pages (#164)

- Gate: #164 (follow-up list: "The EX toggle's physical button").
- Owner: issues pass 2026-12-15.
- Prerequisites: T1256-T1280 (mission and ship select).
- Build/source identity: local main after 02e0d2af; installed Steam KH2FM PC exe.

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
- A run pressing Triangle on mission select: NOT RUN.
- Compared with the installed game: NOT RUN.

## Uncertainty

- The EX prompt's button glyph is not traced.

## Verdict

PASS at build level; NOT RUN in a run.

## Next

The EX prompt's glyph; a run with Triangle on a level with an unlocked EX record.
