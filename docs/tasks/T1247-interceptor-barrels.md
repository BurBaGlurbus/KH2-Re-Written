# T1247: The Interceptor's barrels (CA03_MS106) play through: Sora takes the scripts' move requests

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1247 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1246 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 68ad7d5d |

## Problem

In Port Royal's CA03_MS106, five barrels (F_CA050) have to be launched. Test
runs counted one to three of them at most. The two on the upper deck never
counted, and Sora kept swinging at one barrel until it blew up.

F_CA050's Launch (reaction command 273) handler works in two stages:
1. It plays capture 252 or 254 on Sora, depending on the side he stands
   on. Thread 260 then walks him round the barrel. Each frame it gives
   him a move request (1:89, `obj_move_request`) of speed 50, falling 10%
   a frame down to 10, toward a point on the barrel's facing axis.
2. When he crosses that axis, or starts within 3° of it, the thread snaps
   him onto it, turns him and plays capture 253 or 255. That is the big
   swing, attack 633.

The barrel counts only when attack 633 hits it. The handler at 890 then
starts `success_reaction`, which adds one to the shared count, sets the
gauge widget and raises signal 130 at five. A swing from the first stage
(attacks 325 to 327) only damages the barrel.

The rewrite kept Sora's move request on his script stand-in and never
moved him with it. The barrel thread waited at the side, the first-stage
capture ended, and the thread gave up when Sora's capture token changed.
The count rose only when Sora happened to stand within 3° of the axis.

## Exe reading

FUN_1403b89a0 adds the move request (+0xa58 heading, +0xa64 speed, set by
FUN_1403b9a70) times the frame time to the movement. It adds the outside
pull (FUN_1403f9130) in the same sum, before collision. It treats Sora's
object like every other object.

## Change

- `source/main/src/test_room/enemy_script.rs`: after each script step, a
  move request on Sora's stand-in goes to the host as `sora_request`, and
  the stand-in's request is cleared.
- `source/main/src/test_room/boss.rs` (`requests`): the scripts' requests
  on Sora are added to the tick's pull (`Player::push`), heading × speed ×
  the frame time (1 at 60 fps). They go through his collision with the rest
  of his move.
- `source/main/src/test_room/reaction_command.rs` [Tour aid]:
  `KH2RW_TOUR_RC_ROTATE=<ticks>`. Every that many ticks, while Sora stands
  free, he moves on to the next actor of the same objentry row as an owner
  of `KH2RW_TOUR_RC_SHAPE`'s command. The shape aid then takes that actor's
  turn, so each of several alike barrels gets one.

## Evidence

Run q355h: step 355 (census row 356), 6000 ticks, with
`KH2RW_TOUR_RC_ROTATE=150 KH2RW_TOUR_RC_SHAPE=273 KH2RW_TOUR_DEFEAT=99999:30`
and Launch pressed every 10 ticks from tick 150.

| Tick | Event |
|---|---|
| 391 | Attack 633 hits barrel 24 |
| 524 | Attack 633 hits barrel 25 |
| 827 | Attack 633 hits barrel 26 (upper deck) |
| 993 | Attack 633 hits barrel 27 (upper deck) |
| 1133 | Attack 633 hits barrel 23 |
| 1135 | `mission_end` code 7 ("Clear explosives from the Interceptor" bonus) |
| 1200 | Mission counts read 44444 (logged every 300 ticks) |
| 1276 | `mission_clear` |

Before the change, run q355g (same build plus the aid, without this fix)
counted none of the five. Sora took 325 to 327 swings at barrel 23 until it
blew up. The runs and logs are kept in private storage.

## Checks

- `cargo clippy -p main --all-targets --locked -- -D warnings` on
  281dc84a with T1246 and this change, in a clean worktree: PASS.
- `rustfmt --check` on the three changed files: PASS.
- `cargo test`: NOT RUN (the suite is trimmed; no test covers this).
- Other scripts that send Sora move requests: no other room was rerun.
  NOT RUN.
- Play by a person: NOT RUN.

## Uncertainty

- [I] The request is applied as part of Sora's next move through his own
  controller's solver. The exe runs it in the same FUN_1403b89a0 sum. The
  order within the sum and the air case were not compared.
- [I] Every script that calls 1:89 on Sora now moves him. Only F_CA050 was
  run.
- [U] Whether a real player's repeated presses restart the first stage, as
  the aid's presses every 10 ticks may, was not checked against the game.

## Verdict

PASS for the test run of step 355. P11 is not advanced.

## Next

HB24_CONFINE_3.
