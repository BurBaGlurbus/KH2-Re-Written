# T628 — Party members stand on and ride object meshes in a run; a tour aid that drops a body on a mesh

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #155 (the rest of the per-object
update: riding object meshes). Gate: development of object movement in the test room; no final gate is inferred.
Prerequisites: T421 / T422 (object meshes), T597 (enemies and members ride). T641 (unmerged branch
`issues-a-53-155`, `03664827`) took Sora's side of #155 at the same time: his ride apart from his push, the rider's
edge refusal in the player solver, and the trace of the ridden object's +0x7b8 bit 6; nothing of that is redone or
touched here. Build identity: detached worktree from local `main` `a8a40764`, package 0.1.2. Source: the selected
Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t628\t628-notes.md`
(no new Ghidra run: T597's decompiles of FUN_1403b89a0, FUN_1403b9090, FUN_14040a0a0, FUN_140409e70 in
`research\issues-pass-20261111b\t597\out\d1`). Runs, the census and the check logs under
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t628\` (`colobj.txt`, `f-placements.txt`, `b-placements.txt`,
`sets-*.txt`, `run.sh`, `offers.py`, `runs\lk15-b1..b4` with `.jsonl`, `.out`, `.err`; `cargo-test.txt`).

## Where a body meets a moving mesh

The census of the installed archives (`collision_objects`, `boss_placements`, `ard_sets`) lists 21 objects with
meshes. The field gimmicks (F_HB050/060/140 lifts in hb22/hb23, F_TR080..100 in tr02, F_EH050/060/110, F_TT000,
F_WI360, F_BB120) only take part as objects in boss fights here, and none of their rooms places ordinary enemies next
to them. The bosses with meshes are B_LK120 (lk15), B_HE100 (he18), B_MU120/130 (mu08), B_EX180/340 (eh23). No room
puts an enemy or a member on a moving mesh on its own, so the run uses a tour aid on the Groundshaker (lk15), whose two
B_LK120 objects carry floor-only meshes that move with its bones (T641 used the same scene for Sora).

## What the executable does

- FUN_1403b89a0 runs FUN_1403b9090 for every object every tick, members included: whether a member stands is that
  solve's answer, and FUN_14016fec0 takes the highest floor among the objects' meshes (FUN_140163750) before the map's.
  A grounded solve whose floor is a mesh names it ridden (FUN_140409f30, FUN_140409e70); next tick FUN_14040a0a0
  carries the body by the mesh's change and turns it.

## What was wrong for the members

The members' controller asks a floor ray whether it stands (`Follower::airborne`, its fall after a special), and that
ray saw only the map. A member on a mesh above the map's floor was taken to be in the air: it fell through the
controller's air branch every tick (air queries name nothing ridden), and a still member made no solve at all, so it
never rode. Run `lk15-b2` shows it: the member lands on the mesh, follows it down only by falling onto it each tick,
and is named ridden for one tick in 340.

## Changes

- `test_room::member_floor` (new): the members' view of the world. Its floor is `MapWorld::floor_with_meshes`: the
  map's floor ray and the same ray on every switched-on mesh, the highest winning; the meshes' rays start 1 higher,
  since a body carried onto a moving mesh can sit a hair under its surface [I]. `stands_on_mesh` tells a member on a
  mesh. The members' `Scene` gets this world; with no meshes it answers as before.
- `MapWorld::stand_body`: a member standing on a mesh with no ride yet makes one grounded solve of nothing, which names
  the mesh ridden (the exe's solve every tick); from the next tick T597's carry (`ride_body`) takes it.
- `test_room::ride_tour` (new, tour aid): `KH2RW_TOUR_RIDE_BODY=<tick>,<actor>,<m<member>|a<actor>>` drops a member
  or a script actor 60 above the middle of the actor's largest upward floor polygon on that tick, then logs it for 150
  ticks (`tour_ride_drop`, `tour_ride_probe`: position, ridden mesh, the map's floor and the floor with meshes).
- Log: `member_carried` each tick a member is carried (feet before and after, the turn, CB+0x84's 30).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked`, `cargo build --locked --release -p main` | PASS |
| `cargo test --locked` (`cargo-test.txt`) | PASS, every suite, none failed |
| Unit tests `member_floor::tests::a_member_on_a_raised_mesh_stands_names_it_and_rides_it` (generated floor and mesh through the real solver), `ride_tour::tests::the_drop_names_a_member_or_an_actor` | PASS |
| Groundshaker, lk area 15 programs 59/59, `--enemy-combat-tour`, `KH2RW_ENEMY_BOSSES=1 KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_RC_MASH=1 KH2RW_TOUR_RIDE_BODY=2160,1,m0`, 2500 ticks, release, after (`lk15-b4`) | PASS: exit 0. The member P_LK000 is dropped on actor 1's mesh 1 at 2160, lands, is named ridden at 2187 and rides to the end of the run: 312 `member_carried` ticks, on (1,1), then (2,1) at 2248, (1,1) at 2317, (2,1) at 2380, (2,0) at 2405 as he walks after Sora. Standing on the descending mesh he is carried from y 5096 to 3431 between 2187 and 2248 (up to 219 a tick), each solve with the 30 snap. The turn was 0 throughout (the meshes didn't turn) |
| Same scene before the member changes (`lk15-b2`; `lk15-b1` with the tour aid's first polygon pick) | `b2`: lands, falls onto the mesh each tick, ridden 1 tick. `b1`: dropped beside the mesh and fell to the map's floor (the aid then picked polygons regardless of facing; fixed) |
| Intermediate build (`lk15-b3`, before the 1-higher mesh rays) | Rode 2192..2202, then lost the mesh when the carried feet sat under its surface; flickered 2333..2454. Fixed in `b4` |
| Reaction offers, `lk15-b2` against `lk15-b4` | Identical (16 records: offers, takes and executions of 495, tick for tick) |
| An enemy riding in a run | NOT RUN: no room has an enemy beside a moving mesh; the aid can drop one (`a<id>`) but lk15 has only the two B_LK120 objects |
| A ridden mesh that turns, the leave velocity | NOT SEEN: the Groundshaker's meshes did not turn in this stretch; the members' controller has no leave velocity (it falls) |
| Against the installed game | NOT RUN |

`docs/progress/coverage.json` is unchanged: no function became a complete, qualified decompilation and nothing was
compared with the installed game.

## Uncertainty

- The members' floor test is a ray standing in for the solve's floor bits [I], now with the meshes; the 1-higher
  start for mesh rays is a tolerance, not the exe's (its own floor probe starts the body's offset above the feet).
- The members' carry is still a solve of its own before their controller's moves (item 3 of the issue): the exe adds
  it to the one move after the floor projection, with FUN_1403bab20's edge probe. The player solver's ride argument
  that would carry it (`player::World::collide_riding`) is T641's, not on `main`; the member side is left until that
  merges. Members on `main` don't refuse a mesh's edges.
- `stand_body` runs only for a member on a mesh (to leave members elsewhere as they were); the exe solves every member
  every tick.
- `member_floor::MemberWorld` forwards `floor`, `resolve_walls`, `ledges` and `collide`; once T641 merges it should
  also forward `collide_riding` and `last_floor_on_object`.

## Verdict

PASS for the change: in a run a party member stands on the Groundshaker's moving meshes and is carried by them for 312
ticks across three meshes; before the change it was not. No enemy rode in a run; nothing was compared with the
installed game.

## Next

#155: the members' carry joined to their first grounded move once T641's `collide_riding` is on `main` (and their
rider edge refusal through it); an enemy riding in a run (the aid's `a<id>` in a room with a mesh and a spare enemy);
a turning ridden mesh in a run.
