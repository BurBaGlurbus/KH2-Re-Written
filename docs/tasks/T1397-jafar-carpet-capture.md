# T1397: Jafar's Roll Up and Spin Burst hold Sora on the carpet (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #190 (boss reaction commands traced but never taken in a fight). |
| **Owner** | #190 thread 2026-12-19, through the project's coordinator. |
| **Prerequisites** | T1396; the carpet ride (`carpet_room`, `minigame::agrabah::carpet`); the boss capture path (`boss.rs`, `obj_motion_capture` 1:29). |
| **Build/source identity** | local main at ee43beb5 (worktree `wt/issue-190`); the installed Steam KH2FM PC packages, selected source validated at each run. The install was only read. |

## Question

Jafar's script (`B_AL020`) offers Roll Up (640) and, from its capture, Spin Burst (641). Both grab the field carpet
(`N_AL010_BTL`, objentry 0x168, found with `obj_search_by_entry` 360), attach it to Sora (`obj_attach`, 1:18), play
the carpet's motions 151 and 152 and capture Sora in Jafar's slots 252 and 253. A hook on Sora (L3360) detaches the
carpet when the capture ends, restarts its motion 0 and puts it back in its idle mode (6:62, CARPETOBJ 0x13). Was this
offered and taken in his fight, and did the carpet come back under Sora?

## Finding

The first run (jr1) offered and took Roll Up, but Sora dropped out of the capture after two ticks and fell for the rest
of the run. Jafar's script places Sora at his own height (`obj_set_pos`); the controller then ran its ground mode on
him, and the capture clip's root motion met no floor under him, so the walk-off rule (FUN_1403b9090's mode) sent him to
Fall. The carpet ride meanwhile kept writing its own rider place back over the script's.

In the exe the rider is in the carpet's own physics mode (10), and a capture (FUN_1403c6cc0) changes only his motion,
not his mode (decompiled privately). So the capture plays on the ride's place, and the ground mode's move and walk-off
never run.

## Change

- `player::Player::ride_held`: while a ride's own mode places Sora, the controller plays his motion but skips its own
  move solve (move, gravity, walk-off). `controller/tick.rs` checks it before the collide step.
- `carpet_room`: sets `ride_held` while Sora wears the carpet, and keeps the place it put him last tick; a place set
  since by someone else (the boss's `obj_set_pos` as it grabs him) becomes the ride's place from then on.

## Steps

All runs: the area-enemies combat tour on a private test-room config for al05 (Jafar's fight, program 62),
`KH2RW_TOUR_ACTS=body_break KH2RW_TOUR_RC_SHAPE=640 KH2RW_TOUR_SORA_HP=999` (the sweep starts the act that enables
Roll Up's shape group 10; the shape aid stands Sora in its shape).

1. jr3: `KH2RW_TOUR_ACT_SWEEP=300`, 1000 ticks.
2. jr6: `KH2RW_TOUR_ACT_SWEEP=600`, 1150 ticks, shots at 700, 850, 1000, 1100.

## Result

| Tick (jr6) | What happened |
|---|---|
| 300 | sweep starts `body_break` (motion 241): group 10 on |
| 342 | Roll Up 640 offered and taken; carpet motion 151; Sora captured (252), placed at Jafar |
| 517 | Spin Burst 641 offered (capture 252's range 20) and taken; carpet motion 152; capture 253 |
| 600 | checkpoint: carpet at Sora's place (x/z within 8 units), still motion 152 |
| 674 | capture ends; Sora Idle on the ride |
| 675 | Jafar's hook runs: `obj_carpet_obj_idle` (6:62) logged |
| 676 | carpet motion 0 |
| 900 | checkpoint: carpet on Sora's x/z, 16 units from his height, motion 0 |
| 940, 1115 | the next `body_break` gives Roll Up and Spin Burst again, the same way |

The 850 shot shows Sora standing on the carpet after the return. jr3 (sweep every 300) showed the same pair twice.

## Checks

- `cargo fmt --all --check`: my files clean; the check reports a pre-existing diff in `test_room/summon.rs` (not
  touched here).
- `cargo clippy -p player -p main --no-deps --all-targets --locked -- -D warnings`: `player` clean; `main` fails on
  three pre-existing lints in files this change does not touch (`boss.rs:59`, `reaction_command.rs:566`,
  `world_map/made.rs:222`). The full workspace clippy also fails on pre-existing lints in `data` and `creator`.
- Tests: NOT RUN (the project keeps its suite small; nothing here is covered by the two kept tests).

## Uncertainty

- The capture camera looks away from Sora in the shots taken during the capture; the camera was not checked.
- The carpet's height offset from Sora after the return (16) differs from the ride's start (32); the drawn offset of the
  ride was not compared with the exe.
- Only Roll Up and Spin Burst from a forced `body_break` were run; Jafar's own path to them (motion 16 from frame 36)
  was not reached in these runs.

## Verdict

PASS for the offer, the take, the carpet's motions and its return under Sora in Jafar's fight (runs jr3, jr6).

## Next

Merge (B_EX400): the finisher on one twin while the other reels.
