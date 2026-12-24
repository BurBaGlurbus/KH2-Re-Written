# T1246: Minnie's escorts (DC02_MS100, DC00_MS101) play through: a move request adds to the walk clip's root motion

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1246 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1215, T1244 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 281dc84a |

## Problem

Disney Castle's two escort missions never finished in test runs. Sora
calls Queen Minnie with Call Over (reaction command 391) and she walks
toward him. Each call moved her only about 90 to 200 units, so she never
reached the goal zone. The goal zones are tag 417 in dc02 and tag 269 in
dc00.

Minnie is N_DC010_BTL. The Call Over handler starts the act `move_chase`.
That act loops for 150 to 240 frames and steers toward the target record
(2:23 → 1:120), which is Sora. It stops when she is within
0.8 × work[+48] of him. work[+48] is 220 in the mode Call Over uses, so
she stops about 176 units from him.

Each frame the act's step routine does three things:
- turns her with 1:80;
- plays the walk motion with 1:12;
- probes the ground ahead with 1:119.

The walk clip carries her forward by root motion, 5 units a tick. A
trace showed a move request of speed 1 along her facing. In the
rewrite's ground step, any request replaced the root motion, so she
walked 1 unit a tick.

## Exe reading

FUN_1403b89a0 is the per-tick physics routine. Every sample, the ground
mode's step is the vtable +0x40 entry. For YS::ACTION_IDLE that is
FUN_140422350: the request's direction times its speed. The routine keeps
that step at +0xb98, then adds:
- the motion root's change, FUN_1403b7ca0;
- the other movement terms.

So the request and the root motion add up. Neither replaces the other.

## Change

- `source/game/enemy/src/sysobj/frame.rs`, ground branch: the movement
  wished for is the move request (when its speed is above 0) plus the
  root step turned by the yaw. Before, it was one or the other.
- `source/main/src/test_room/area_enemies.rs` [Tour aid]: while
  `KH2RW_TOUR_LEAD` is set, the combat tour no longer moves Sora to the
  nearest enemy. That move put him back beside Minnie and ended each
  `move_chase` within 0.8 × 220 of him.

## Evidence

All runs used `stepc.sh` with `KH2RW_AREA_ENEMIES=1`,
`KH2RW_TOUR_DEFEAT=300:60`, and Call Over pressed every 20 ticks.

| Run | Mission | Lead | Result |
|---|---|---|---|
| t306j, 6000 ticks | step 306, DC02_MS100 | `N_DC010_BTL:417:700:60` | Minnie walks from x −3790 to x 365. `mission_end` code 7 at tick 2116, `mission_clear` at 2387. |
| t309a, 6000 ticks | step 309, DC00_MS101 | `N_DC010_BTL:269:700:60` | `mission_end` code 7 ("Escort Queen Minnie" bonus) at tick 2656, `mission_clear` at 2927. |

Earlier runs show the cause:
- t306d, before the root-motion change: about 90 units per call.
- t306c and t306i, debug builds: speed-1 request over a 5/tick root step.
  The target was Sora, placed back beside her by the tour.

The runs and logs are kept in private storage.

## Checks

- `cargo clippy -p main -p enemy --all-targets --locked -- -D warnings` on
  281dc84a plus this change in a clean worktree: PASS.
- `cargo fmt --all --check`: the two changed files are clean. Other files
  on that base have formatting diffs that were already there.
- `cargo test`: NOT RUN (the suite is trimmed; no test covers this step).
- Other enemies that set a move request while a walk clip moves them now
  move faster, as the exe does: no other room was rerun. NOT RUN.
- Play by a person: NOT RUN.

## Uncertainty

- [I] The request of speed 1 comes from the script's step routine. Which
  call writes it was not pinned down. The change follows the exe's sum
  whatever the source.
- [U] The air branch and the other movement terms of FUN_1403b89a0
  (+0xa58, +0x690, FUN_1403f9130) were not compared.
- [I] The lead aid stands in for a player who walks ahead and calls. The
  Call Over range is 300 to 2000.

## Verdict

PASS for test runs of steps 306 and 309. P11 is not advanced.

## Next

The Interceptor barrels (CA03_MS106).
