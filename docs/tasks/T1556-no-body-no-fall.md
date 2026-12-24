# T1556: what has no body for the map does not fall

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1556 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1233, T1555 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after f9f67918 |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list7` (step 376, before), `runs/platA` and `runs/platB` (after); routines in `dec6` and `dec8` |

## What was wrong

The platform of step 376 hangs in the air in the original. In the rewrite it fell to the room's floor
at the start of the fight, 225 units down. Whoever stood on it went back and forth between the
platform and the floor.

## What the original does

- FUN_1403b3200 gives an object a body for the map from its model's first collision shape of kind 0 or
  4 and marks it (+0x9b8 bit 0). It does so for every type of object.
- FUN_1403b9090 asks FUN_1403ba940 first. An object without that mark, or one that is carried, only
  moves by what it is told to: no solve, no floor, no fall.
- FUN_1403df930 builds types 8 and 14 with FUN_140419640, which sets collision class 1. Type 23
  (FUN_14041a800) starts as an enemy does (FUN_140411700).

The platform's model has no such shape. T1233 found the same for the warning beams of Space Paranoids
and held them up by another mark, that they fly; the platform does not have it.

## Change

- `Sysobj::bodyless`, set from the model, is what keeps an object from leaving the ground
  (`sysobj/air.rs`, `enemy_script.rs`, `enemy_battle.rs`). It takes the place of T1233's test.
- `map_body` (`enemy_combat.rs`) also gives types 8, 14 and 23 the body their model has.

## Checks

| Check | Result |
| --- | --- |
| The platform through the fight | PASS: stays where the script hangs it and tilts about that place (`runs/platA`); it lay 225 lower before |
| Step 376 played again (`runs/platB`) | PASS: won on the first try, in 3420 ticks (the tries of `runs/list7` were all lost) |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (one older unformatted line of `world.rs` left alone) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- An object without a body that a script throws still lands on the room's floor in the rewrite.
- Types 10, 15 to 20 and 24 have other constructors and keep the host's movement.

## Verdict

PASS at run level for step 376. Play by hand NOT RUN.

## Next task

On through the list (T1527).
