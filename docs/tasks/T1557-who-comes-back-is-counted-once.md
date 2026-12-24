# T1557: an enemy that leaves and comes back is counted once

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1557 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1555, T1556 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after f9f67918 |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/platA` (step 376, before), `runs/platB` (after); routines in `dec6` and `dec8` |

## What was wrong

The fight of step 376 is won when every enemy is down. An enemy that is thrown far off the platform
leaves the room alive and its group makes it again. The room counted it as one more enemy each time,
and set the group's count back to all it had ever made. With everybody beaten the count never reached
zero, so the fight went on with nobody in it until its gauge was full and it was lost.

## What the original does

- FUN_1403ff550 counts a group's enemies when the room loads, before any stands. Their maker
  (FUN_1403fe6f0) adds nothing.
- FUN_1403ffd90, as an enemy goes: one that died was counted down at its death. One that left alive is
  taken off the made list; the count drops for it (FUN_1403fed40) only when its spawn type is 0, 1 or 3.
  A group's enemy (type 2) stays counted, as its group makes it again.

## Change

`units_tick` leaves the count alone for a group's enemy that left alive, and `rejoin_unit` adds nothing
for one its group makes (`source/main/src/test_room/area_enemies.rs`).

## Checks

| Check | Result |
| --- | --- |
| The mission's end | PASS: three enemies left alive and came back; both signals came in the tick the last enemy fell (`runs/platB`). Before, nobody stood for 2700 ticks and it was lost by its gauge (`runs/platA`) |
| Step 376 played again (`runs/platB`) | PASS: won on the first try, in 3420 ticks (the tries of `runs/list7` were all lost) |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (one older unformatted line of `world.rs` left alone) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- A group's enemy that dies, is made again and dies again counts down twice, as in the original's code;
  no fight seen so far does it before its group's end.

## Verdict

PASS at run level for step 376. Play by hand NOT RUN.

## Next task

On through the list (T1527).
