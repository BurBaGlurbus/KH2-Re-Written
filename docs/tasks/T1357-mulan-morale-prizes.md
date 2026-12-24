# T1357: `obj_scatter_prize_mu`, the Land of Dragons morale prizes (#210)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #210; mission script services (T1351, T1355, T1356). |
| **Owner** | issues pass 2026-12-16, round 2. |
| **Prerequisites** | the pool prizes (`test_room::struggle_orbs`: Space Paranoids, Mushroom XIII, Phil's training), the mission OBJ_DAMAGE hand-off (`ScriptBrain::mission_damage`). |
| **Build/source identity** | local main after T1356; installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

- 1:226 FUN_14042c990 takes `(object, value)`. It finds the object's place (FUN_1403b5cb0) and calls FUN_140414220.
- FUN_140414220 does nothing unless a `PRIZE_MU` object is up (DAT_142aea388, set by its constructor FUN_1404141c0,
  objentry 0x5c4, class 4).
  - For each of three groups, largest first, it makes `trunc(value * share / worth)` prizes (FUN_1403dc950).
  - Each group's prizes are then taken off the value.
  - Worth, from 0x1405cff18: 2.0, 0.5 and 0.1.
  - Share, from 0x1405d0448: 0.9, 0.9 and 1.0.
  - Templates are at 0x1405cfee8: centres 40.3, 27.9 and 18.6, with the Struggle's sounds 0x29 and 0x2a.
- Pickup is vtable slot 44, FUN_140414170. It calls FUN_1403dc650(prize, worth of its group, 0), which in turn calls
  FUN_1403fb3a0, so the mission's gauge 0 gains the worth.
- The callers are mission scripts: MU01_MS102, MU01_MS103C, MU02_MS103A/B, MU03_MS104 and MU09_MS108.
  - MU01_MS102's OBJ_DAMAGE (trigger 6) works on a struck object of part 1 (Sora) or part 15.
  - It computes value = damage / max HP × 25 for part 1, or × 100 for part 15.
  - When the hit is no cure, it takes the value off gauge 0 (4:9) and scatters prizes of that value at the struck
    object.
  - So Sora's morale falls when he is hit, and he can win some back by picking up what fell.
- `PRIZE_MU` is placed in mu01 b_40/b_42, mu02 b_41/b_45, mu03 b_40 and mu09 b_40. The census tool
  `spawn_point_census` now also lists prize objects.

## What changed

- `enemy::traps::service`: 1:226 forwards `obj_scatter_prize_mu`.
- `test_room::enemy_script`:
  - The script brain keeps `(value, place)`.
  - Services aimed at Sora's stand-in now get Sora's position.
  - A mission tick records where the player is.
- `test_room::boss` gives the mission's prizes to `struggle_orbs::mulan_spawn`. `enemy_battle_hits` does the same for
  an enemy script's prizes.
- `test_room::struggle_orbs`:
  - Adds `OrbModel::Mulan` with the groups, the 900-tick life, and pickup into gauge 0 while the mission runs.
  - The room notes whether it holds a `PRIZE_MU`.
- `drive_room`, `drive_fx` and `room_load` load and draw `obj/PRIZE_MU.mdlx`'s sprites.

## Runs

- mu1, mu70, mu68 (`mulan-mu01-67/70/68.json`, mu01 programs 29 plus 67/70/68, `KH2RW_AREA_ENEMIES=1`): MU01_MS101,
  MS103C and MS102 start.
- mu68d, MS102 for 1500 frames with `KH2RW_TOUR_PRIZES=1`:
  - The hits on Sora made 10 scatters of value 2.5. Each scatter made one prize of 2.0 and five of 0.1.
  - The model loaded and 12 quads were drawn.
  - 10 pickups each gave the gauge 2.5 back, so the gauge went from 77.5 back to 80.
- Earlier runs mu68b and mu68c had no scatter, because the player stand-in had no position; that is now fixed.

## Checks

- `cargo clippy -p enemy -p main --lib --no-deps --locked`: no findings in the changed code.
- `rustfmt --check` on the changed files: PASS.
- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- A comparison with the installed game: NOT RUN.

## Uncertainty

- [I] A struck object of part 15 is taken as the member the script names. No member hit was seen in the runs.
- [I] FUN_1403ba720's Sora state test at pickup uses the Struggle's free test, as the other pools do.

## Verdict

PASS at run level; NOT RUN against the installed game.
