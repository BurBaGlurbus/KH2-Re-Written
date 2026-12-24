# T670 — Mode 6's follow gate, camera spheres on skeleton bones, the members' knock-slide at edges

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, round 4 of batch A of burba's parallel issue threads (burba: "keep going"). Issues #53 (mode
6's follow gate, dynamic camera-collision objects) and #155 (the members' own edge-refusal terms). Gate: development
of the follow camera and object movement in the test room; no final gate is inferred. Prerequisites: T593 / T652
(mode 6), T170 / 7902ae09 (the camera's dynamic spheres), T660 (Sora's own refusal), T628 (the members' world).
Build identity: branch `issues-a-53-155` rebased onto local `main` `e81bf8d7` (T641 `8ef4dfb3`, T652 `e2a5e7eb`,
T660 `8f106245`), package 0.1.2, own target folder. Source: the selected Steam KH2FM build, validated each run; the
install was only read. Plain Ghidra 12.1.4 headless, read-only project copy `ghidra-kh2-ia1`.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-a-20261113\` (`out\g_ba928.txt`,
`out\g_16328.txt` every instruction on the two globals; `out\d12`, `out\r12.txt` their writers and readers;
`out\kind18.txt` the kind-18 census; `out\d13`, `out\r14.txt` the battle-object constructors' callers). Runs under
`%USERPROFILE%\kh2-issues-out\issues-a-20261113\` (`r4-*`).

## Already done elsewhere

`main` has T638 (commands from the ledge hang, a Scan tour aid) and T615 (Port Royal's scattered medals); this round
left both alone.

## What the executable does

- **Mode 6's follow gate** (FUN_1403a8e90 for Sora, the class's vt+0x78; FUN_140177600 returns at once when it is
  shut). Its terms:
  - DAT_1409ba928 (FUN_140152940): the area-change task. FUN_140152990 starts it (about twenty callers), FUN_140152a90 runs the change and clears it, FUN_140152670 clears it too.
  - DAT_142a16328 (FUN_1403bbea0): the system tutorial window. `YS::WINDOW_SYSTEM_TUTORIAL`'s constructor
    (FUN_1403bb600, built by native 1:296's FUN_1404316e0) sets it; its destructors (FUN_1403bb9f0, FUN_1403bbc90)
    clear it.
  - DAT_142a11400 bit 20: the scripts' `status_close_pete_curtain` bit.
  - FUN_1403a3a70: the area record's flag bit 4; FUN_1403bfa40: the per-type control-off word DAT_142a171e8, +0x124
    bit 21, FUN_140152940 again, and an object type or +0x9b8 bit 7.
- **Dynamic camera spheres.** FUN_140167c20 collects every actor's kind-18 entries through FUN_1403b3e90 ->
  FUN_1403c9c00. With +0x9b8 bit 10 set by the motion calculation (T652), entries on skeleton bones are as live as
  those on the origin. A census of every objentry model's collision list finds kind 18 on B_LK120 (the Groundshaker;
  24 group-31 spheres on its bones, group 31 on by default, and two group-12 ones off), B_HE020, B_HE100, B_HE110,
  B_MU120, B_EX260 and a few field objects (F_TT000, F_AL170, F_HB050, F_HB060, F_HB140, N_DC010, N_PO010).
- **Party members are battle objects.** The member class setup FUN_1403c2db0 runs FUN_1403d5840, which runs the
  battle-object constructor FUN_1403d2da0 (`+0x6c8` bit 1). So FUN_1403bab20 refuses edges for a member whose
  knock-slide runs, as for Sora (T660), and a refused probe ends the slide.

## Changes

- `follow_camera::CameraInput::follow_closed`: while it is set, mode 6's update does nothing (FUN_140177600's early
  return). The room sets it while an area change is pending or running, while the system tutorial window is open
  (`FieldTutorial::open`) or while the mission script's status has bit 20 (`Game::pete_curtain`, from
  `enemy::world::status::PETE_CURTAIN`).
- `enemy_combat::camera_spheres` takes the skeleton's bone count and the default groups: kind-18 entries on a bone of
  the skeleton count beside the origin ones, and an entry whose group is off by default does not.
- The members' knock-slide (`party_hit::Reaction::step`) moves through `collide_riding` asking to refuse edges and
  ends on a refusal; the members' world (`member_floor::MemberWorld`) forwards `collide_riding`,
  `last_edge_refused` and `last_floor_on_object` to the room's.
- Log: the `state` record carries `camera_spheres` (the live count) and `camera_sphere_cuts` (camera clips a sphere
  cut, `follow_camera::SPHERE_CUTS`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked`, `cargo build --locked --release -p main --features skate3` | PASS (`r4-checks.txt`; the release build before the `r4-*` runs) |
| `cargo test --locked --no-fail-fast` (`r4-cargo-test.txt`) | PASS: 1795 tests, none failed (the wall-clock `frame_limit` test passed this time) |
| Unit tests `follow_camera::tests::a_shut_follow_gate_holds_the_hang_camera`, `party_hit::tests::a_members_slide_refuses_edges_and_ends_on_a_refusal`, the bone and group cases in `enemy_combat`'s camera-sphere test | PASS |
| Groundshaker, lk15 59/59, `--enemy-combat-tour`, `KH2RW_ENEMY_BOSSES=1 KH2RW_AREA_ENEMIES=1`, 2000 ticks (`r4-spheres-a`) | PASS: exit 0. 48 live camera spheres (its two objects' 24 each) from tick 60; the field camera's clip is cut by one 3 times (between ticks 120 and 180, 660 and 720, 1560 and 1620); the static ray hit once. Before this change the room built none for B_LK120 (all its kind-18 entries are on bones) |
| lk15 edge hold, `KH2RW_TOUR_RIDE=1800,1,1830`, to 2000 (`r4-edge`) | PASS: 182 ridden ticks, 130 refused at the edge (139 in T660's `r3-edge-c`: the stick is camera-relative and the camera now meets the spheres, so the walk differs slightly) |
| Twilight Town sandbox, `area-tt13-01.json`, `KH2RW_SANDBOX=1`, 3000 ticks (`r4-tt13`) | PASS: exit 0, no script faults, one `sora_edge_held` (two in `r3-tt13`) |
| hb08 ledge hang (`r4-hang`) | PASS for this change: hang at 351 on polygon 371 with the HEAD anchor (876.3, 983.8, 888.8) at 360 and 390 as before; since the rebase the autoplay's attack at 400 leaves the hang into an air attack (T638 on `main`), so the climb at 420 no longer comes |
| The gate shut in a run | NOT RUN: no tour hangs during an area change, a system tutorial or Pete's curtain; the unit test covers it |
| A member's slide held at an edge in a run | NOT RUN as such (no member log for it) |
| Scan on a secondary HP pool in a run | NOT RUN: not attempted this round (T638's Lingering Will run stayed on pool 0) |
| An enemy on a moving mesh in a run | NOT RUN: no room found with an ordinary enemy beside a moving mesh |
| Against the installed game | NOT RUN |

`docs/progress/coverage.json` is unchanged: no function became a complete, qualified decompilation and nothing was
compared with the installed game.

## Uncertainty

- The area record's flag bit 4, the per-type control-off word and +0x124 bit 21 have no room state yet; the gate
  ignores them, and Sora's +0x9b8 bit 7 is taken as set [I].
- Only the mission script's status word feeds `pete_curtain`; an area enemy's script setting bit 20 is not seen [I].
- The camera spheres' groups are the defaults only: script switches of the groups (FUN_1403ba550's +0x5a0/+0x5a8
  lists) are not read for them.
- The sphere-cut counter is process-wide; it counts clips, not ticks.

## Verdict

PASS for the change: mode 6's follow gate shuts for the three room states that map to its terms, the Groundshaker's
bone-attached camera spheres are live and cut the camera in a run, and party members refuse edges while their
knock-slide runs.

## Next

#53: the gate's remaining terms (the area record flag, control-off), Scan on a secondary pool in a run, the spheres'
script group switches. #155: the members' controller as one solve a tick, an enemy on a moving mesh.

## Carried onto main (2026-11-25)

This record's change sat on branch `issues-a-53-155` (commit `c2be3d2c`) and was never merged. The 2026-11-25 issues pass carried it by hand onto main after the T650 splits. Two differences from the branch: main's T703 had already added `CameraInput::follow_closed` (unset until now) and the per-clip group test for camera spheres (`enemy_target::camera_spheres`, which follows script group switches), so this change only sets the gate from the room (`room_simulate.rs`) and lets skeleton-bone spheres through at load, leaving the group test to T703's per-clip check instead of the branch's default-groups filter.

The unit tests were not carried (T706 removed the suite). Checks: fmt and clippy on `player` and `main` PASS; the same lk15 run as T660's carried note: 48 live camera spheres (50 for a few ticks; the branch counted 48) and 1 camera cut by them in 2000 ticks, no faults. The hb08 hang run and the gate shut in a run were NOT RUN.
