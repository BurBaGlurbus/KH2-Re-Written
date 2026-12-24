# T454 — Olympus Coliseum: the cup menus, Phil's training menu, score records

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba in the project thread (issue #175). Gate: development of the field in the test room; no final gate is inferred.
Prerequisites: T453 (the world screens' framework). Build identity: local `main` after `3cca7c6` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only
read. Plain Ghidra 12.1.4 headless on read-only project copies (no MCP).

Private evidence (outside the checkout): `research\coliseum175-20261107\coliseum-spec.md`, its decompiles (`d\menu`, `d\c1`..`d\c7`), the he ARDs, mission listings (`msn\dis`), `rounds.txt` and
`spawns-he09.txt`.

## What the executable does

Rows 0 to 2 of the world menu-task table are the Coliseum's. Phil raises 0x46 (`he_ft.2ld`: Practice and Maniac; Yes answers 0x2e or 0x2f). The registrar raises 0x59 and Hades 0x16; both open the cup list
(`he_co.2ld`, or `he_co2.2ld` with the Paradox tables when the open signal is 0x16, FUN_14030cc50). A cup is listed only when its menu flag is set. Once a cup is cleared (record state 3), or the Hades Paradox
Cup has passed round 10, Left and Right pick the starting round (by 10 for Hades). Yes jumps to the cup's battle program in he09 with the starting round as the entrance (FUN_14030a3b0 → FUN_14039fbc0 →
FUN_140152990). The rounds are he09's "if entrance == n" blocks with their missions. The mission scripts keep the cup's record at save+0x3db4 through the score natives (FUN_140437c80 never lowers a state and
keeps the better value).

## Changes

- `visual::world_menu`: `HE_FT`, `HE_CO` and `HE_CO2` on the row template (0x1405baf40.., 0x1405bb040..0x1405bb230), Practice's hide rule, the starting-round selector, and Yes's jump.
- `test_room::world_menu_room`: the records read from the save; the jump handed to the field.
- `area::AreaSource::program_jump` (FUN_14039fbc0) and the gate handler's jump for it.
- `enemy::traps::mission`: 4:35 `score_type`, 4:36 `score_score`, 4:37 `score_update` (FUN_140437c80), 4:38 `score_get`, and 4:42 `struggle_increment` (FUN_140406bf0, for #174), over records the host loads
  from and stores to the save around each mission step (`boss::mission_tick`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt`; `cargo clippy -p enemy -p main` on HEAD with these files | PASS for these files (other sessions' `crowd.rs` / `drive_fx.rs` fail `manual_is_multiple_of` on HEAD) |
| `cargo test -p enemy` (3 new tests) and `-p visual` (world screens) | PASS |
| A cup chosen and its first round entered in the room | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- The selector's "From Round N" text and the record panel (Round N / High Score, medal) are not drawn.
- The camp detour (list button −6) is not built.
- The round flow is not carried out: `trap_area_set_next_entrance` (1:299) and the he09 entries' kind 3 jump to the next round, the world work counters (score, combo, double score), the end-of-cup
  ceremony in he13 and its gifts, and the repeat-clear menu 0x1a are open.
- `PRIZE_COLOSSEUM`'s scoring (FUN_140414b50) and the round banner (event op 0x50, `sa::ROUND_NUMBER`) are not built.

## Verdict

PARTIAL: the menus and the records are in; the rounds after the first are not.

## Next

The next-entrance native and kind 3 jumps; the world work; PRIZE_COLOSSEUM; the banner.
