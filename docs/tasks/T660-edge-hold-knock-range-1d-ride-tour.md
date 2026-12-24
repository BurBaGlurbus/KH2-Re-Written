# T660 — Sora refuses edges while knocked back or in range 0x1d; the edge hold seen in a run

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, round 3 of batch A of burba's parallel issue threads (burba: "keep working"). Issue #155
(FUN_1403bab20's other terms, the rider edge hold in a run, an enemy on a moving mesh) and #53 (no change this round).
Gate: development of object movement in the test room; no final gate is inferred. Prerequisites: T641 (Sora's ride and
the rider branch), T652, T628 (members on meshes, on `main`). Build identity: branch `issues-a-53-155` rebased onto
local `main` `e79759fc` (T641 `74bcb374`, T652 `9b7f046a`), package 0.1.2, own target folder. Source: the selected
Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless, read-only project copy
`ghidra-kh2-ia1`.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-a-20261113\` (`out\f6c8.txt`
every instruction on `+0x6c8`, `out\fd30.txt` on `+0xd30`, `out\r10.txt`, `out\d10`: FUN_1403d2da0, FUN_1403d4570,
FUN_1403d4960). FUN_1403bab20 and FUN_1403b9090 are T597's decompiles. Runs under
`%USERPROFILE%\kh2-issues-out\issues-a-20261113\` (`r3-*`).

## What the executable does

- **FUN_1403bab20 for the body itself.** Besides the rider branch (T641), an object refuses edges when its motion has
  range 0x1d (`+0x18c` bit 23), or when it is a battle object (`+0x6c8` bit 1) whose knock-slide speed `+0xd30` is
  above 0, or when FUN_1403b5dc0 reads its objentry type as 0xf (never for the leader).
- **Sora is a battle object.** `+0x6c8` bit 1 is set by FUN_1403d2da0, the battle-object constructor, whose callers
  include FUN_1403d5840 (Sora's class setup, the one that gives him collision class 0). `+0xd24..+0xd30` is the
  knock-slide: FUN_1403d4960 starts it (from the hit reaction FUN_1403d2fe0 and the player's own routines), and
  FUN_1403d4570, called from FUN_1403b89a0 before the solve, moves by it and decays it (a speed under the threshold
  ends it). The rewrite's `Player::knock` is that slide. So a knocked-back Sora refuses edges.
- **A refused probe ends the slide.** When the probe finds no floor, FUN_1403b9090 keeps only the ride and, for a
  battle object, clears `+0xd24..+0xd30`.

## Changes

- `player::World::collide_riding` takes `refuse_edges`; `World::last_edge_refused` answers whether the last solve's
  edge probe refused. `Clip::no_edge` holds range trigger 29 (the room's clip reader fills it). The player tick asks
  for refusal while range 0x1d holds or its knock-slide still runs after this tick's step, and ends the slide when the
  solve refused.
- `MapWorld::collide_riding` probes for the body's own refusal as for the rider branch, and records the answer
  (`RideLog::edge_refused`).
- Tour aid: once `KH2RW_TOUR_RIDE` drops Sora, the enemy-combat tour no longer attacks, casts or guards for him
  (`ride_tour_holds`), so only the ride tour's stick moves him. Logs: `sora_edge_held` for a hold off a ride.
- Not done: the members' own refusal terms (their knock-slide lives in the party-hit controller), the members'
  controller as one solve a tick.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked`, `cargo build --locked --release -p main --features skate3` | PASS (`r3-checks.txt`) |
| `cargo test --locked --no-fail-fast` (`r3-cargo-test2.txt`) | 1759 pass; 1 FAIL: the known wall-clock test `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time` under load, which passes alone (4/4 `frame_limit` tests) |
| Unit tests `player::tests::a_knocked_back_body_refuses_edges_and_a_refused_edge_ends_the_slide`, `area::ride_tests::a_body_that_refuses_edges_stops_at_the_map_edge_too`, the body's own refusal in `a_rider_is_held_at_the_mesh_edge_unless_its_owner_lets_it_off` | PASS |
| Edge hold, lk15 59/59, `--enemy-combat-tour`, `KH2RW_ENEMY_BOSSES=1 KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_RIDE=1800,1,1830 KH2RW_TOUR_END=2000` (`r3-edge-c`) | PASS: exit 0. Sora dropped on the Groundshaker's mesh (1, 1), the owner not letting riders off; pushed forward from 1830 he walks down its back to (-2459, 3205, -973) and is held there, still riding (1, 1), for 139 ticks (`refused` in `sora_rides`). Before the tour aid stopped the tour's attacks (`r2-edge-a`, `-b`) the attacks walked him across the back and no edge was reached |
| Moving mesh, same scene, `KH2RW_TOUR_RIDE=2160,1,2400`, to 2700 (`r3-ride-g`) | PASS: exit 0. 521 ridden ticks (101 in T641's run, which the tour's attacks and placements cut short); standing still he is carried up 5071.9 -> 5095.5 (2179..2187) and down to 4496 by 2223; pushed from 2400 he is held at an edge for 268 ticks |
| Twilight Town sandbox, `area-tt13-01.json`, `KH2RW_SANDBOX=1`, 3000 ticks (`r3-tt13`) | PASS: exit 0, no script faults; Sora is held at an edge twice off any ride (`sora_edge_held` at 236 and 1840, at (-1524, 125, 1103)). No baseline run of `main` was made for comparison |
| hb08 ledge hang (`r3-hang-a`) | PASS: the same records as T652's `r2-hang-f` (hang 351, HEAD anchor, climb 420, fall 449, land 502) |
| An owner letting a rider off, in a run | NOT RUN as a walk-off: the Groundshaker lets riders off only for a few ticks (range 0x26) and Sora was not at an edge then; the unit test covers it |
| An enemy riding a mesh in a run | NOT RUN: lk15's second B_LK120 object dropped onto the first (`r3-enemy-a`, `KH2RW_TOUR_RIDE_BODY=2160,1,a2`) has no map body and stays where it is put; no room found with an ordinary enemy beside a moving mesh |
| Against the installed game | NOT RUN |

`docs/progress/coverage.json` is unchanged: no function became a complete, qualified decompilation and nothing was
compared with the installed game.

## Uncertainty

- Which of Sora's motions carry range 0x1d was not surveyed; the two tt13 holds log no motion.
- The knock-slide refusal follows the trace for `+0x6c8` bit 1 and `+0xd30`; a hand-played knock-back near a ledge was
  not compared with the game.
- The `sora_edge_held` log reads the shared solver's flag after Sora's tick, cleared before it [I].

## Verdict

PASS for the change: Sora refuses edges while knocked back or in range 0x1d, as FUN_1403bab20 says for a battle object,
and a refused probe ends his slide; the rider edge hold is seen stopping Sora on the Groundshaker's back in a run. No
enemy rode a mesh; members keep their controller's multi-solve tick.

## Next

#155: an enemy on a moving mesh (a room with both), the members' refusal terms and their one-solve tick. #53: the
mode 6 follow gate, commands while hanging, dynamic camera-collision objects, Scan on a secondary pool in a run.

## Carried onto main (2026-11-25)

This record's change sat on branch `issues-a-53-155` (commit `8f106245`) and was never merged. The 2026-11-25 issues pass carried it by hand onto main after the T650 splits (the solve in `player::controller::tick`, range 29 in `test_room/clip_poses.rs`, the tour holds in `room_camera.rs` and `room_simulate.rs`). The unit tests were not carried (T706 removed the suite). Checks: clippy on `player` and `main` PASS; the lk15 edge-hold run (`KH2RW_ENEMY_BOSSES=1 KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_END=2000 KH2RW_TOUR_RIDE=1800,1,1830`, `--enemy-combat-tour`) on the carried release build PASS: dropped on the Groundshaker at tick 1800, 181 ridden ticks, 139 of them held at the mesh's edge (the branch's run held 139), no script faults. Logs in `%USERPROFILE%\kh2-issues-out\pass-20261125\`.
