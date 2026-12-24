# T1271: TT12_WORK_BOX's test run no longer depends on exact ticks

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1271 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1243, T1258 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after dcc29478 |

## Problem

The T1243 recipe for Day 5's running bag (TT12_WORK_BOX) chased the bag
only until a fixed tick (`KH2RW_TOUR_CHASE=F_TT110:150:2:381`). It also
pressed Jump at one fixed tick (`KH2RW_RC_PRESS=381`). T1258 found that
it failed on its own build too, because the tick the room settles shifts
with machine load.

## Change (test aids only, no game rule)

- `KH2RW_RC_PRESS=*` (`reaction_command.rs`) takes an offered object
  command at every tick it is offered. With `KH2RW_TOUR_RC_SHAPE=507`
  that is the bag's Jump only, which it offers again each time it throws
  Sora off.
- `KH2RW_TOUR_CHASE` (`area_enemies.rs`) leaves Sora alone while he:
  - is in the air;
  - rides the bag (a captured motion, `boss::is_capture_clip`);
  - is hurt.

  So no `until` tick has to fit the ride. The hurt case came from run
  t118b:
  1. The aid kept Sora 150 units from the bag while the bag stood beside
     an F_TT100.
  2. Its attack (group 259) hit him every 60 ticks, each time he got up.
  3. He lost all his HP: GAMEOVER, MISTERY_A_LOSE.

## Evidence

Private run folder (`kh2-story-flags-out/runs`), step 118 of the current
walk (TT12_WORK_BOX), 4000 frames.

The recipe was `KH2RW_TOUR_CHASE=F_TT110:150:2 KH2RW_RC_PRESS=*
KH2RW_TOUR_RC_SHAPE=507`.

| Run | Build | Result |
| --- | --- | --- |
| t118a | air/ride check only | Jump at 291; GAUGEMIN and end 7 at 1350; MISTERY_A_END at 2350 |
| t118b | air/ride check only | lost: hit by F_TT100 every 60 ticks from 475 while held beside the bag; GAMEOVER at 896 |
| t118c | this change | GAUGEMIN and end 7 at 1391; MISTERY_A_END |
| t118d | this change | GAUGEMIN and end 7 at 1375; MISTERY_A_END |

## Checks

| Check | Result |
| --- | --- |
| rustfmt on the changed files | PASS |
| `cargo clippy -p main --no-deps --all-targets --locked -- -D warnings` | PASS |
| `cargo test` | NOT RUN (owner's rule; test aids only) |
| Play by a person | NOT RUN |

## Uncertainty

- Two wins in two runs with this change; a longer series was not run.
- F_TT100's hits on a Sora who has just got up were not compared with the
  installed game. A player who stands there is hit the same way; whether
  the exe gives him time to get away first is not traced.

## Verdict

PASS for the test runs: the running bag ends without tick-exact aids.
P11 is not advanced.

## Next

The Port Royal ship-stage flags on the walk, then the Struggle replays'
flags (STRUGGLE_ON2/3), which TT04_MS00 sets through a work variable.
