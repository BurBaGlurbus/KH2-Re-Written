# T652 — Camera mode 6 anchors on Sora's HEAD shape; the lk15 tick-2280 move was the tour's

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, round 2 of batch A of burba's parallel issue threads (burba: "continue"). Issues #53 (mode
6's anchor and follow gate) and #155 (the members' ride, a run with a member on a moving mesh, the lk15 tick-2280
move). Gate: development of the follow camera and object movement in the test room; no final gate is inferred.
Prerequisites: T593 / T594 (mode 6, the ledge hang), T597 / T641 (riding). Build identity: worktree branch
`issues-a-53-155`, rebased onto local `main` `a8a40764` (T641 is now `6ffc9640`), then onto `e79759fc` in round 3, package 0.1.2, own target folder.
Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless,
read-only project copy `ghidra-kh2-ia1`.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-a-20261113\` (`t641-notes.md`
round-2 section; `out\f9b8.txt` every instruction on `+0x9b8`; `out\d8` FUN_1403beec0, FUN_1403bfab0, FUN_1403bfd30,
FUN_1403bf5e0; `out\r8.txt`), FUN_1403c9c00 in `research\command-deck-20261020\out\d22\`, FUN_1403b58c0 and
FUN_1403a8e90's parts in `out\d1` / `out\d2`. Runs under `%USERPROFILE%\kh2-issues-out\issues-a-20261113\` (`r2-*`).

## Already done elsewhere

T615 (on `main`) built Port Royal's scattered medals (FUN_14040b6c0) and the mission readouts in the HUD slot table,
so this round left both alone.

## What the executable does

- **Mode 6's anchor.** FUN_1403b58c0 walks the object's collision list (obj+0xab8) for the first HEAD entry (kind
  0x11) whose group is live (FUN_1403c9b80, FUN_1403ba550) and returns its centre (FUN_1403c9c00); with none, the
  TARGET point (FUN_1403bdde0). Sora's P_EX100 list has one HEAD entry: bone 140, offset 3 along the bone, group 0.
- **FUN_1403c9c00 on a skeleton bone.** The entry's offset goes through the bone's matrix (FUN_1403b50f0), lowered by
  its height offset; the centre is zeroed only when the bone code lacks 0x4000 and the object's +0x9b8 bit 10 is
  clear. Bit 10 (with bit 8) is set by the motion calculation for every object it poses (FUN_1403beec0's
  `calc_motion` loop, FUN_1403bfab0); FUN_1403bf5e0 clears bits 8, 11 and 14, not 10. So a posed object's
  bone-attached shapes are live.
- **Mode 6's follow gate** (FUN_1403a8e90, traced in T641): DAT_142a11400 bit 20 is the scripts' "Pete's curtain"
  status bit (`status_close_pete_curtain`); the mission flag (FUN_1403a3a70), the per-type control-off bit
  (FUN_1403bfa40), DAT_1409ba928 and DAT_142a16328 complete it. Not ported (below).

## Changes

- `data::object_collision::HEAD` (kind 0x11). The character kit keeps its first live HEAD entry
  (`Kit::head_shape`); a room without an enemy (whose kit reads no collision list) reads it from Sora's own model
  (`character_kit::head_shape`), and a Drive / Keyblade kit swap without a list keeps it (`Game::player_head_shape`).
- `drive_fx::sora_bone_point`: a point along one of Sora's bones this frame.
- `hang_point` (test room): while Sora hangs, the HEAD centre through bone 140, else the TARGET centre, is the
  follow camera's `hang_point`, which mode 6's first frame casts its anchor ray to (it took Sora's feet before).
  `ledge_hang` logs the point and `camera_mode` the anchor.
- **The members' ride: dropped on rebase.** This round first made a still member on an object's mesh ride it (a
  standing solve in `ride_body` and a fall test that trusted the last solve). T628, which reached `main` meanwhile,
  does the same through `member_floor` (the members' floor rays see the meshes) and `MapWorld::stand_body`, with its
  own drop aid `KH2RW_TOUR_RIDE_BODY`; on rebasing onto `main` `e79759fc` this round's member code was taken out
  and T628's kept. The member run below was made before the rebase.
- **The lk15 tick-2280 move was a tour aid**, not the game: the enemy-combat tour puts Sora 150 from the nearest
  enemy every 120 ticks (`area_enemies.rs`, `TOUR_CLOSE_TICKS`), unlogged. It is now logged
  (`area_enemies_sora_moved` with `close`) and skipped while a ride tour runs.
- Tour aid: `KH2RW_TOUR_RIDE_STICK=<x>,<y>`, another stick for the ride tour.
- The note on camera spheres (`enemy_combat::camera_spheres`) said no actor sets +0x9b8 bit 10; corrected.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked`, `cargo build --locked --release -p main --features skate3` | PASS (`r2-checks.txt`) |
| `cargo test --locked` (`r2-cargo-test.txt`) | PASS: 1725 tests, none failed (the wall-clock `visual::frame_limit` tests passed this time) |
| hb08 ledge hang, `t594-hb08-hang.json`, `KH2RW_TOUR_HANG=875,1000,910,3.14159,330,420`, `--autoplay --frames 508` (`r2-hang-f`) | PASS: hang at 351 on polygon 371, the point is the HEAD centre (876.3, 983.8, 888.8), 134 above the feet and 51 toward the wall, and mode 6's anchor is that point at 360 and 390 (it was the feet in `hang-hb08b`); the climb at 420, the fall at 449 and the landing at 502 are as before. `r2-hang-a`..`e` were the steps that found the missing kit entry (no enemy in this room) and the kit swap at tick 64 that dropped it |
| Groundshaker, lk15 59/59, `--enemy-combat-tour`, `KH2RW_ENEMY_BOSSES=1 KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_RIDE=2160,1 KH2RW_TOUR_RIDE_MEMBER=0`, to tick 2320 (`r2-member-c`, before the rebase; that code is now T628's) | PASS: exit 0. Simba (P_LK000), put on the mesh standing, rides mesh (1, 1) from tick 2161 (`member_rides`), carried down from y 5073 to 2616 and up again to 2886 while following Sora, then onto actor 2's mesh (2, 1) at 2308. Sora rides 138 ticks. `r2-member-a` (before the fix) had Simba lifted by the mesh but never riding |
| An edge hold stopping a body in a run | NOT RUN as such: the enemy-combat tour steers Sora itself (`r2-edge-a`, `-b`: 177 ridden ticks, no refusal, the stick override has no effect), and an autoplay run opens the camp at 1810 (`r2-edge-c`) |
| Before/after on the same tour | The hang run against T641's `hang-hb08b` (anchor feet -> head, same hang ticks); the member run against `r2-member-a` |
| Against the installed game | NOT RUN |

`docs/progress/coverage.json` is unchanged: no function became a complete, qualified decompilation and nothing was
compared with the installed game.

## Uncertainty

- The HEAD offset is applied in the bone's axes as the rewrite holds them, as `blade_tip` does with the blade's reach
  [I]; Sora's offset is 3 along x, so a wrong axis would move the point by 3 units at most.
- A Drive form's own model may carry its own HEAD entry; a form kit read without a collision list keeps base
  Sora's [I].
- Mode 6's follow gate is not ported: the three globals that would close it in the room (DAT_1409ba928,
  DAT_142a16328, the per-type control-off word for Sora's type and its +0x9b8 bit 7) are not mapped to room state.

## Verdict

PASS for the change: mode 6's anchor is Sora's HEAD point as FUN_1403b58c0 / FUN_1403c9c00 give it, in rooms with
and without an enemy and across kit swaps; the
lk15 tick-2280 move is explained as the tour's own placement. The edge hold was not seen stopping a body in a run.

## Next

#53: mode 6's follow gate (map the three globals), commands other than Jump and the stick while hanging, dynamic
camera-collision objects (including skeleton-bone kind-18 spheres, live per the +0x9b8 bit 10 finding), Scan on a
secondary pool in a run. #155: FUN_1403c8a40's ranges at a motion's start; FUN_1403bab20's other terms for Sora and
the members; the members' controller folded into one solve a tick; an edge hold in a run (needs a tour that walks
Sora without the enemy-combat steering).

## Carried onto main (2026-11-25)

This record's change sat on branch `issues-a-53-155` (commit `e2a5e7eb`) and was never merged. The 2026-11-25 issues pass carried it by hand onto main after the T650 splits (`test_room/room_camera.rs`, `room_simulate.rs`, `room_load.rs`, `room_state.rs`, `room_launch.rs`). One difference: the HEAD entry is now placed by `drive_fx::sora_entry_point`, the same FUN_1403c9c00 placement main's T714 uses for the item point (bone matrix with the y and z columns negated), instead of the branch's own `sora_bone_point`. The unit tests were not carried (T706 removed the suite). Checks: `cargo check -p main` and clippy PASS; the hb08 hang run was NOT RUN again.
