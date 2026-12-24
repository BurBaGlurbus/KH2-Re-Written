# T1329: `obj_levelup_unit` steps a spawn unit's wave; `func_history_clear_enemy` gives the units back their counts

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (F_CA060 in ca02/ca12; F_WI390 and F_WI390_RTN in wi02; B_EX240 in eh26-eh28). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | the area's spawn units (`area::Area`, `area_enemies`), the made list (`area::defeat_memory`). |
| **Build/source identity** | local main after 67e2a1eb; installed Steam KH2FM PC exe. |

## What the executable does

- A unit (0x58 bytes at DAT_142ae8130, DAT_142ae9738 of them) keeps +0x24, the ordinary enemies (objentry types 4
  and 0x15) still out, and +0x28, how many it made. Each make (FUN_1403ff550 at the load, FUN_1403ff780,
  FUN_1403ff510) raises +0x28 and sets +0x24 to it; FUN_1403fed40 lowers +0x24 alone when one goes down.
- `func_history_clear_enemy` (1:44, FUN_14042eca0, a jump to FUN_1403fe290): every unit's +0x24 takes its +0x28,
  and the made list's current slot (DAT_142ae6680, the pointer at DAT_142ae5e60 +0x820) gets area -1, stamp 0 and
  its 256 serials cleared.
- `obj_levelup_unit` (1:291, FUN_14042dc10): the calling object's unit (+0x9e8 of its sysobj), when set and not
  disabled (+4 bit 0), runs FUN_1403ffe40 and FUN_1403fe320(unit, 0).
  - FUN_1403ffe40: below 200 the wave (+0x2c) rises by one. When the point's +0x23 is set and reached, each
    entity of spawn type 2 whose required count is at least +0x24, listed (FUN_1403f5900) and not alive
    (FUN_1403b41e0), is taken off the list (FUN_1403f5cd0), and the wave goes back to +0x24.
  - FUN_1403fe320 with no zone object: a group point (case 1) makes its group (FUN_1403fe6f0); a streaming point
    (case 8) streams (FUN_1404000a0); an exit point (case 0) does nothing without one.

## Before

Both traps were forwarded services nothing answered. The rewrite raised a unit's count by one per make, so a make
after a defeat in the same unit left the count lower than the exe's.

## Changes [Rewrite]

- `enemy` traps 1:44 and 1:291 queue their requests (`World::history_clears`, `World::unit_level_ups`).
- `area::Area::level_up` and `DefeatMemory::clear_current`.
- `area_enemies`: each unit's made count (+0x28); a make sets the count still out to it; the scripts' clears and
  level-ups are applied to the room.

## Runs

| Run | Result |
|---|---|
| `wi1` (wi02 program 52, 2400 ticks, `KH2RW_AREA_ENEMIES=1`) | F_WI390 placed and running; the M_EX550_WI group made and beaten, its unit raising 3 (point 36) and the area 2 at tick 1411 (no run before the change to compare), so counting a make from +0x28 keeps the ordinary flow. F_WI390 did not call 1:44 in the run. |

## Checks

- cargo check -p main --locked: PASS. cargo clippy -p enemy -p area --no-deps -- -D warnings: PASS (the run also
  lists three findings in `main` files this change does not touch). rustfmt --check on the changed files: PASS.
- The clear (1:44) and the level-up (1:291) running in a room: NOT RUN (neither was reached).
- Compared with the installed game: NOT RUN.

## Uncertainty

- FUN_1403fe320's other cases for a level-up (3's signal, 6's pop-in, 10's rail) are not built.
- F_CA060's points in ca02 are exit points (kind 1) with no type-2 entities, so its level-up only steps the wave.

## Verdict

PASS at build level and for the units' ordinary counting; the two traps' effects NOT RUN.

## Next

Reach F_WI390's call in wi02 (what Sora does there to make it clear the history) and B_EX240's in eh26-eh28.
