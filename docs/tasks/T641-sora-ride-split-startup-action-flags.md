# T641 — Sora's ride apart from his push, the rider's edge refusal in the player solver, the start-up actions' flags

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator (batch A of burba's parallel issue threads). Issues #155 (the
rest of FUN_1403b9090: Sora's ride, the members' rider branch, +0x7b8 bit 6, a run on a moving mesh) and #53 (the
four actions built at start-up). Gate: development of object movement and the follow camera in the test room; no
final gate is inferred. Prerequisites: T421 / T501 / T597 (object meshes and riding), T593 / T594 (zoom lock, camera
mode 6, the ledge hang). Build identity: worktree branch `issues-a-53-155` from local `main` `f5010fa7`, package
0.1.2, own target folder. Source: the selected Steam KH2FM build, validated each run; the install was only read.
Plain Ghidra 12.1.4 headless on a read-only project copy of its own.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-a-20261113\` (`t641-notes.md`;
`out\d1`: the four start-up initialisers and their constructors, FUN_1403a8e90, FUN_1403b58c0, FUN_14040b6c0,
FUN_1403d6560, FUN_1403bfa40; `out\f7b8.txt`: every instruction on `+0x7b8`; `out\d2`..`d4`: its users, FUN_1402beba0,
FUN_1402c31c0; `fc8*.txt`: the searches for that effect word). The decompiles of FUN_1403b9090, FUN_1403bab20,
FUN_140409e70 / FUN_140409f30 are T597's (`research\issues-pass-20261111b\t597\out`). Runs and check logs under
`%USERPROFILE%\kh2-issues-out\issues-a-20261113\`.

## What the executable does

- **The ride is FUN_1403b9090's own argument.** FUN_1403b89a0 hands it the object's move (param_2), the push (+0xa48)
  and the ride (FUN_14040a0a0's displacement) apart. A grounded move: move + push is turned into the floor plane,
  keeping its length; an object that refuses edges (FUN_1403bab20) probes that, lengthened by 0.2 x its body radius
  (DAT_14074b060), plus the ride, and with no floor there keeps only the ride; otherwise the ride is added after the
  projection, unturned. The leave branch's velocity is param_2 alone.
- **FUN_1403b9090 runs every tick.** A body that stands still still makes its solve; on an object's mesh that solve
  is what names the mesh ridden (FUN_140409e70), so a landing (an air query, which names nothing) rides from the next
  tick.
- **The four actions built at start-up.** Table entries 0x1e, 0x22, 0x23, 0x24 point at data-segment objects the
  start-up initialisers build, each writing the whole flag word: 0x1e `Ti::ACTION_PO_JUMP_PLAYER` (FUN_140029b60 ->
  FUN_140554ba0, 0x100 | 0x800), 0x22 `Ti::ACTION_PO_JUMP_TIGGER` and 0x23 `Ti::ACTION_PO_JUMP_ROO` (FUN_140029bc0 /
  FUN_140029b80 -> FUN_140554b60, 0x100), 0x24 `Ts::ACTION_TT_BALL_BLOW` (FUN_140029cf0 -> FUN_14053adc0, 0x100 |
  0x81). None has the zoom lock (0x8).
- **+0x7b8 bit 6.** Set on the object the camera follows when it is in the player chain (FUN_1401765c0,
  FUN_140176910), and copied from it to what it rides (FUN_1403b9090), its weapon (FUN_1403efa60) and attached
  objects (FUN_1403d9fe0, FUN_140422fd0); FUN_140409f30 clears it on the ridden object when the rider leaves. Its one
  reader is FUN_1402c5f70, the update of an effect attached to an object's bone, which passes `(+0x7b8 & 0x140) != 0`
  to the effect (FUN_1402beba0 -> FUN_1402c31c0, the effect's word +0xc8). That word's reader was not found.

## Changes

- `player::World::collide_riding` (FUN_1403b9090 with its ride argument; the default adds the carry to the move) and
  `World::last_floor_on_object`. `Player::ride_carry` holds the next tick's carry apart from `push`; the tick passes
  it to `collide_riding`, counts it in the head bump, and solves a still body whose last solve stood on an object's
  mesh. A walk-off's velocity is the own move, without the push or the ride.
- `MapWorld::collide_riding`: the carry joins after the floor projection; FUN_1403bab20's rider branch (the probe and
  "only the ride is kept") for whatever body moves through the player solver while it names a ridden mesh, which is
  Sora and, with T597's solver ride swap, the party members. `MapWorld::lets_riders_off`.
- The test room hands Sora's carry over as `ride_carry` (no longer through `push`).
- `player_class::action::FLAGS` is complete (64 words, no unknowns).
- Logs and a tour aid: `sora_rides` now carries the riding mesh, the solve (`RideSolve`: start, end, projected move,
  lets-off, refused, no floor) and whether Sora is in the air; `object_colliders_switch` records each
  `obj_disable_occ` / `obj_enable_occ`; `KH2RW_TOUR_RIDE=<tick>,<actor>[,<stick from>]` drops Sora 60 above the middle
  of an actor's largest floor polygon (`MapWorld::collider_floor_point`).
- The map world's ride state (what the player solver rides, whether its last floor was a mesh, the logged solve) is one
  boxed `RideLog`: the map world is a variant of the room's world, which clippy's large-variant limit holds at its size.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked`, `cargo build --locked --release -p main --features skate3` | PASS (checks2.txt) |
| `cargo test --locked` (`cargo-test.txt`) | PASS: 1714 tests in every suite, none failed (the wall-clock isual::frame_limit tests passed this time) |
| Unit tests `area::ride_tests::a_rising_mesh_carries_a_standing_rider_up`, `a_rider_is_held_at_the_mesh_edge_unless_its_owner_lets_it_off` (generated floor and mesh through the real solver), `player::tests::a_still_body_on_an_object_mesh_is_solved_every_tick_with_its_carry`, the start-up flags in `the_carpet_ride_and_the_merman_float_hold_the_camera_zoom` | PASS |
| Groundshaker, lk area 15 programs 59/59, `--enemy-combat-tour`, `KH2RW_ENEMY_BOSSES=1 KH2RW_AREA_ENEMIES=1`, `KH2RW_TOUR_RIDE=2160,1,2400`, 2700 ticks, release (`lk15-ride-g`, repeated on the final build as `lk15-ride-h` with the same records) | PASS: exit 0. Sora lands on actor 1's mesh 1; 101 `sora_rides` ticks (68 on (1, 1), 32 on actor 2's (2, 1)). Standing still, he is carried up 5129 -> 5150 (2180..2187, carry up to +3.2 a tick) and down to 4656 by 2224 (about -25 a tick), the ridden mesh named every tick. The owner let riders off for 6 ticks (range 0x26), not for the other 95 |
| Earlier runs of the same scene (`lk15-ride-a`..`f`) | `a` showed the bug fixed here: Sora landed on the mesh and never rode (a still body made no solve). `b`..`e`: rides from the tick after the landing; B_LK120's script switches all its meshes off at tick 170/171 and on at 1785 and 2144, and Sora falls when they go off |
| Ledge hang regression, hb08 `t594-hb08-hang.json`, `KH2RW_TOUR_HANG=875,1000,910,3.14159,330,420`, `--autoplay --frames 508` (`hang-hb08b`) | PASS: the same events as T594's run, tick for tick: hang at 351 on polygon 371 at (875, 850, 940), camera mode 6 at 360 / 390, climb at 420, fall at 449 (y 1050), land at 502. Exit code 1 only because no capture was asked for (autoplay is done when its captures are) |
| An edge refusal in a run | NOT RUN as such: the one `refused` tick (2280) came after something outside the solver moved Sora's start to (-82, 98.6, -125) while the ride still named (2, 1) (not `boss_sora_placed`; cause not found) |
| A member or an enemy riding in a run | NOT RUN: no `member_rides` / `enemy_rides` record in these runs |
| Before/after on the same tour | NOT RUN (no baseline build of `f5010fa7` in this target) |
| Against the installed game | NOT RUN |

`docs/progress/coverage.json` is unchanged: no function became a complete, qualified decompilation and nothing was
compared with the installed game.

## Uncertainty

- FUN_1403bab20's other terms (range 0x1d, a battle object's knock-back, objentry type 0xf) are not applied to Sora
  or the members [U: whether Sora's class sets +0x6c8 bit 1 was not read].
- The members' carry is still a solve of its own before their controller's moves (T597); only their own grounded
  moves get the rider branch, through the shared solver.
- The edge probe and the solve use Sora's map body for every body of the player solver, as T422 already did.
- `last_floor_on_object` is the shared solver's last answer, read right after the call; a body whose move took
  another path that tick keeps the older answer [I].
- +0x7b8 bit 6 is not modelled: its only reader feeds an effect word whose use is unknown.
- The start-up flags come from the constructors as decompiled; no later writer of an action object's flag word was
  found by T593's operand search.

## Verdict

PASS for the change: Sora's ride is FUN_1403b9090's separate argument (after the projection, outside the walk-off
velocity), a still body on an object's mesh is solved every tick, the rider branch of FUN_1403bab20 holds Sora and the
members to a mesh's edges, and the four start-up actions have their flag words. A run shows Sora riding a moving mesh
up and down. The edge refusal, a member or enemy riding, and the game itself were not seen in a run.

## Next

#155: FUN_1403c8a40's ranges at a motion's start (a tour must show reaction offers stay the same); a run where an
enemy or a member stands on a mesh; the reader of the effect word FUN_1402c31c0 writes. #53: the mode 6 gate (three
globals to map), mode 6's HEAD-shape anchor, Port Royal's scattered medals, the other mission widgets' slots,
dynamic camera-collision objects, Scan on a secondary pool in a run.

## Carried onto main (2026-11-25)

This record's change sat on branch `issues-a-53-155` (commit `8ef4dfb3`) and was never merged. The 2026-11-25 issues pass carried it by hand onto main after the T650 splits: the solve change is in `player::controller::tick`, the room's half in `test_room/room_area.rs`, `room_camera.rs` and `room_simulate.rs`. The unit tests above were not carried, because T706 removed the suite. Checks for the carried change: `cargo check -p main` and clippy PASS; the lk15 run was NOT RUN again.
