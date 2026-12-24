# T401 — The wall push works on real maps

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("fix issues on github until there's no issues"). Issue #164 (the `World::resolve_walls` item). Gate: development of map collision in the test room; no final gate is inferred.
Prerequisites: T219, T346. Build identity: branch `issue-164-walls` from local `main` at `01968ba` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): run `w1` under `%USERPROFILE%\kh2-issues-out\i164\`.

## The problem

`player::World::resolve_walls` pushes a circle out of walls over a vertical span. The test room's triangle world does this, but on a real map (`MapWorld`) it returned the point unchanged, because Sora moves through the map's own solver (`collide`, FUN_1403b9090) and never calls it. Its other callers got no wall at all on a real map:

- `enemy_script`: an attack sphere's wall hit (`HIT_WALL`) and the push for objects without a map body;
- `magic_room` and `party_room`: the stand-in for FUN_1403d0bb0 that ends a spell's centre in a wall;
- `summon`: the free-spot search that keeps a summon's spot clear of walls.

## Changes

- `collision::World::push_walls` [I]: spheres of the caller's radius stacked over the span are pushed out of the class's wall polygons by the exe's face and edge push (FUN_140174640) as an airborne body. Polygons whose normal has |y| of 0.5 or more are floors and are left out, as the triangle world splits them, so the push stays sideways. Up to five passes, as FUN_140175190 retests.
- `MapWorld::resolve_walls` uses it in Sora's collision class.

This is a rewrite helper, not an exe routine: none of these callers is a translation of the exe's own query, and each says so where it is used.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| Unit test `push_walls_moves_a_circle_sideways_out_of_walls_only` (generated collision) | PASS: pushed to r + 0.008 off the wall, z kept; no push in the open, above the wall's top, from the floor, or for a class the wall lacks |
| Real map, sandbox tt area 13 `--enemy-combat-tour`, 3000 ticks, release build (`w1`) | PASS: exit 0, 11 Nobodies in four group spawns ran their scripts with no faults, traded hits with Sora; the wall push's callers ran on the real map without trouble. No log record shows a push itself |
| Against the installed game | NOT RUN |

## Uncertainty

- The floor/wall split at |y| 0.5 and the stacked spheres are rewrite choices [I].
- Callers keep their own stand-in rules; this only gives them walls on a real map.

## Verdict

PASS for the helper and its callers getting walls on real maps.

## Next

The rest of #164.
