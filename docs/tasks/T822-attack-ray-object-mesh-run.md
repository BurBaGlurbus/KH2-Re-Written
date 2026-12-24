# T822 — A run with Sora's attacks on the Groundshaker's meshes (#156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T822 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 9) |
| **Prerequisites** | T641/T670 (the ride), T401 (wall hits), the object meshes' attack line (`area::MapWorld::attack_line`) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125d` |

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\lk15-atk`, `lk15-ap`.

## What the original does

FUN_140171090, the attack ray, tests the objects' collision meshes before the map with collision class 4: polygons with attribute bit 7. An attack row with its environment bit sparks and recoils where the ray crosses one (FUN_1403d0bb0, T401).

## Changes

- `RoomWorld::attack_hit_mesh` gives the object mesh the attack line crossed (0: the map). A wall hit carries it (`wall_hit::Contact::mesh`), and the `wall_hit` log event names it (`mesh`).
- `MapWorld::collider_attack_polygons` counts each object mesh's class-4 polygons. The `object_colliders` log event gives them (`attack_polygons`).
- Tour aid: `KH2RW_TOUR_RIDE_ATTACK=<n>`. Once the ride tour has dropped Sora (`KH2RW_TOUR_RIDE`), he attacks every n ticks where he stands.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo build --release -p main` | PASS |
| lk15 (`issues-i37-lk15.json`, `--enemy-combat-tour`, `KH2RW_ENEMY_BOSSES=1 KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_RIDE=1800,1,1830`) | The Groundshaker's two meshes carry 120 and 116 attack polygons. |
| Same with `KH2RW_TOUR_RIDE_ATTACK=20 KH2RW_TOUR_END=2000` | Sora rides from 1839 and attacks four times on its back (Attack 6 and 4 at 1860, 1900, 1960, 1980). No swing crossed an attack polygon: no `wall_hit`. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] Whether the installed game sparks on the Groundshaker's back for these swings. The ray is cast against its meshes, and the swings stayed above them.
- A swing that reaches down (an attack row with a reach) or one against its legs was not tried.

## Verdict

PASS for the run: Sora's attack line is tested against the object meshes he rides, and the logs show it. No crossing happened in this run.

## Next

#156: a swing with a reach on the Groundshaker; the other open items in #156.
