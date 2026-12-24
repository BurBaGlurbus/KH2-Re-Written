# T1358: `func_area_activate_unit` (#210)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #210; area script services (T1351, T1355-T1357). |
| **Owner** | issues pass 2026-12-16, round 2. |
| **Prerequisites** | the registered spawn sets (`area::Area`, program op 9 = deferred), the world-script host (`test_room::field_tutorial`), and the zone townspeople (`area::Deferred`, `test_room::field_npcs`). |
| **Build/source identity** | local main after T1357; installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

- 1:45 FUN_14042ecb0 passes the string argument to FUN_1403a4d90.
- FUN_1403a4d90 packs up to four characters, stopping at the end of the string, into a word: character k sits at
  bits 8k.
- It then looks for that name in every row of the registered list DAT_142a10010. The list is filled by
  FUN_1403a4e80 with one 16-byte row per spawn point: the name, the flags (bit 1 = deferred, op 9), and the object.
- Each matching row has its bit 1 cleared. Then:
  - an ordinary row goes through FUN_1403ff550 now, which builds its zones and makes its entities;
  - a script row (bit 0) is started by FUN_1403f4a20.
- The one caller is wi00's world script `wi00_rtn`, registered by event program 18 (op 0xa entry 40). Its main thread
  checks progress flags 0x3406, 0x3408, 0x340a and 0x340c. For each it activates one set of a pair: c02_ or c00_,
  d02_ or d01_, f02_ or f01_, g02_ or g01_.
- Those deferred sets each hold one townsperson of type 15 (N_WI020_RTN, N_WI030_RTN, P_WI020_RTN or P_WI030_RTN). They
  stand where the story has got to.

## What changed

- `area::Area`:
  - `activate` now runs FUN_1403ff550 one object at a time (`activate_object` and `object_spawns`).
  - New `activate_unit(name, objentry)` and `deferred_spawns(objentry)`.
- `enemy::traps::gimmick`: 1:45 packs the name and queues it (`world::request_unit_activation`).
- `area::loading` loads the deferred sets' townspeople ahead, as `Deferred` entries that wait for their set (`unit`).
- `test_room::field_npcs` takes the queued names, activates the sets on the area, and stands their townspeople. Zone
  pop-in skips townspeople that wait for a set.
- [U] Other entities of an activated set (enemies, objects) are not made mid-room.

## Runs

- un1: `units-wi00-18.json` (wi00, programs map 1 and event 18), 300 frames.
  - `wi00_rtn` started at tick 2.
  - With no progress flags set, it activated c00_, d01_, f01_ and g01_, and one townsperson stood for each.

## Checks

- `cargo clippy -p area -p enemy -p main --lib --no-deps --locked`: no findings in the changed code.
- `rustfmt --check` on the changed files: PASS.
- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- A comparison with the installed game: NOT RUN.

## Verdict

PASS at run level; NOT RUN against the installed game.
