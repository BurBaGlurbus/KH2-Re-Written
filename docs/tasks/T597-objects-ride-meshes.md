# T597 — Enemies and party members ride object meshes; the rider's edge refusal and floor snap

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #155 (the rest of FUN_1403b9090 and the
per-object update). Gate: development of object movement in the test room; no final gate is inferred.
Prerequisites: T264 / T289 (land and leave), T418 (edge refusal), T421 / T422 (object meshes, Sora's ride), T501 (the
ride's vertical carry). Build identity: detached worktree from local `main` `331f1d2e`, package 0.1.2. Source: the
selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a project
copy of its own.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t597\`
(`out\d1`: FUN_14040a0a0, FUN_140409e70, FUN_140409f30, FUN_1403b9090, FUN_1403b89a0, FUN_14016fec0, FUN_1403c8a40;
`out\d2`: FUN_1403bab20, FUN_1403bac10, FUN_1403b4ce0, FUN_1403b6f20, FUN_1403ba750, FUN_140409f60, FUN_140409fc0,
FUN_1403ba970; `out\dd1.txt`, `out\dd2.txt` constants; `out\f6c8.txt` the instruction search for +0x6c8 bit 15),
FUN_14041a210 in `research\drive-magic-20261026\g\range\`, FUN_1403b7a80 in `research\issues-20261106\out\d20\`.
Runs and check logs under `%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t597\`.

## Which open items were already done

Item by item from the brief, checked against local `main` before work:

1. The land branch (vt+0x58 FUN_1403b7890, script event 0xe, act event 2) and the leave branch (event 0xd, act event 1,
   the capped velocity) are on `main` since T264 / T289 (`Sysobj::land`, `range_land`, `land_on_range`,
   `leave_ground`, `finish_leave`). Only the leave velocity's source was off (see below).
2. FUN_1403c8a40's ranges at once: not done, not taken here.
3. Riding: Sora only (T421, T501). Taken here.
4. Map bodies for ordinary enemies under the script brain: done in T262 (`enemy_combat::map_body`, objentry types
   3/4/12/13/21).
5. vt+0x38 and +0xaac: traced in T413 (+0xaac's fade is never started, the boss wrapper's attack slots and +0xd34);
   FUN_1403c7300's slot fade is T592. Nothing left to port that this task found.

## What the executable does

- **One move a tick for every object.** FUN_1403b89a0 builds the tick's move (velocity, root, knock-back, requests),
  takes the push (+0xa48) and, when obj+0x9d8 names a ridden object, FUN_14040a0a0's displacement; it then calls
  FUN_1403b9090(obj, move, push, ride). The same routine runs for Sora, the members and enemies.
- **FUN_14040a0a0.** The ride carries the body by its mesh's change from the previous placement to the current one,
  and turns it by the angle the world +z direction turns through (FUN_1403b7a80: heading +0x68c and wished heading
  +0x7a8, unless +0x9b8 bit 3).
- **FUN_1403b9090 with a ride.** CB+0x84 (obj+0x754) is DAT_14074b064 (30) while obj+0x9d8 is set, else 0: the solve's
  floor contact test reaches 30 further. A grounded move is turned into the floor plane first and the ride is added
  after, unturned; an airborne move adds it as is. An object that refuses edges probes the lengthened move plus the
  ride; with no floor there only the ride is kept. After the solve FUN_140409f30 clears obj+0x9d8 and, for a move
  outside the air query whose floor collision world (CB+0x78) is an object's mesh, FUN_140409e70 records that object
  and mesh. The ridden object's +0x7b8 bit 6 takes the rider's.
- **FUN_1403bab20's rider branch.** An object riding an object whose motion has no range 0x26 (`+0x18c` bit 28) and
  whose `+0x6c8` bit 15 is clear refuses edges. The only direct setter of bit 15 is FUN_14041a210, the class objentry
  type 0xd builds.
- **The leave velocity.** The leave branch's velocity +0x20 is param_2, the object's own move (before the edge
  refusal, the push and the ride), normalised and scaled to min(length / frame time, 8); the frame time
  (DAT_140717480) reads 1.0.
- **Carried objects.** FUN_1403b89a0's branch for an object attached to another (FUN_1403da520) clears obj+0x9d8.

## Changes

- `enemy::env`: `Riding` (owner and mesh), `Ride` (carry, turn, `lets_off`), `Carry` and `RIDE_SNAP`. `Env::collide`
  takes the carry and snap; `MapMove::floor_mesh` names the mesh the floor came from; `Env::ride` answers FUN_14040a0a0.
- `Sysobj`: `riding` (obj+0x9d8). `end_tick` takes the ride first (carry, turn of heading and wished heading; dropped
  when the host no longer has the mesh, cleared for an attached object). The carry goes into the tick's first move
  after the floor projection; a tick that moved nothing still makes one solve with the carry alone. The edge probe and
  the solve get the snap; the rider branch joins `refuses_edges`; the leave velocity uses the own move.
  `class_flag::TYPE_13` is set for objentry type 0xd.
- `MapWorld`: `ride_on` (any owner and mesh), `body_move_riding` (carry after the projection, the snap, the floor's
  mesh), `ride_body` (one carry solve for a body that moves through the player solver), `set_lets_riders_off`, kept
  per owner each placement from its script brain's range 0x26 and type-13 bit. Sora's solve gets the 30 snap while he
  rides.
- Script enemies ride through `BrainEnv::collide` / `ride`; a change logs `enemy_rides`.
- Party members keep their own `riding`. Before a member's tick the solver's ride is set to the member's, the member is
  carried and turned (`ride_body`), and after it the solver's ride becomes the member's; a change logs `member_rides`.
  Sora's ride is still saved and restored around the members as before.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked`, `cargo build --locked --release -p main` | PASS |
| `cargo test --locked` (`cargo-test.txt`) | PASS, every suite; the known wall-clock test `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time` passed this time |
| Unit tests `a_grounded_move_onto_a_mesh_rides_it_next_tick`, `a_rider_refuses_the_mesh_edge_unless_its_object_lets_it_off`, `stepping_off_a_ridden_mesh_falls_with_the_own_move_only` (generated lift env), `area::ride_tests::a_body_on_an_object_mesh_names_it_and_rides_its_move` (generated floor and mesh through the real solver) | PASS |
| Groundshaker fight, lk area 15 programs 59/59, `--enemy-combat-tour`, `KH2RW_ENEMY_BOSSES=1 KH2RW_AREA_ENEMIES=1`, 2000 ticks, release (`lk15-b`) | PASS: exit 0, B_LK120 placed, both objects' two meshes joined and followed their bones, no script faults, verdict pass. Nobody stood on a mesh, so no `enemy_rides` / `member_rides` / `sora_rides` record |
| Sandbox tt area 13, `KH2RW_SANDBOX=1`, 3000 ticks, release (`tt13-a`) | PASS: exit 0, 16 actors, party targeting and 4380 body pushes logged, no script faults (no meshes there: the ride code runs with nothing to ride) |
| Run `lk15-a` (without `KH2RW_AREA_ENEMIES`) | Not the intended scene: it ran the default arena; kept only as a smoke run (exit 0) |
| An enemy or member standing on and riding a mesh in a run | NOT RUN |
| Before/after position comparison on the same tour | NOT RUN (no baseline build of `331f1d2e`) |
| Against the installed game | NOT RUN |

`docs/progress/coverage.json` is unchanged: no function became a complete, qualified decompilation and nothing was
compared with the installed game.

## Uncertainty

- The members' carry is a solve of its own before the controller's moves [I]: their controller makes several solver
  calls a tick rather than FUN_1403b89a0's one move, and it has no FUN_1403bab20, so members don't refuse a mesh's
  edges. Members also still share Sora's floor normal (T422).
- Sora gets the snap only. His carry still goes into his push, so it is turned into the floor plane with his move
  rather than added after it, and his controller has no FUN_1403bab20 rider branch.
- A script object that moves more than once a tick (knock-back, the move request) takes the carry on the first move
  and the last solve decides what it rides [I]; the exe has one solve.
- The ridden object's +0x7b8 bit 6 (copied from the rider) has no reader traced; left out.
- `lets_riders_off` is updated when the owner's meshes are placed, after its own tick; a rider updating earlier in
  the same tick reads the last tick's flags [I] (the order was already approximate, T421).
- `+0x6c8` bit 15: only the direct `OR` in FUN_14041a210 was found; a setter that builds the word another way would
  be missed.
- FUN_1403bac10 (+0x9b8 bit 3, which skips the turn) is set only for a carried object here, which never rides.

## Verdict

PASS for the change: script enemies and party members ride object meshes (carry, turn, snap) and riders refuse the
mesh's edges as FUN_1403bab20 says, in unit tests through the real solver. Riding hasn't been seen in a run; nothing is
compared with the installed game.

## Next

#155: FUN_1403c8a40's ranges at a motion's start (check reaction offers stay the same in a tour); Sora's carry after
the floor projection and his rider edge refusal; a run that puts a body on a mesh (a lift gimmick or the
Groundshaker's back).
