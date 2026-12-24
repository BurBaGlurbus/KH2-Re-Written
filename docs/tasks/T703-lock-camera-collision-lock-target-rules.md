# T703 — Lock-on camera collision and the lock-on target rules (#53)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, briefed by the coordinator (decomp-guided briefs, T703). Issue #53. Gate: battle (P19
work); no gameplay gate moves. Prerequisites: T170 / T171 (the lock-on camera, Scan, reticle), T250 (several
targets), T428 (Scan for every pool), T593 (zoom lock), T638 (the Lingering Will run). Build identity: local `main`
after `26d78e2b`, package 0.1.2. Source: the selected Steam KH2FM build, validated for the census; the install was
only read. Branch `issues-a-53-155` (T641–T670, not merged) was read, not changed; this task works on `main` as the
brief says and stays clear of that branch's hunks (its `CameraInput::follow_closed` field is added here with the same
text, so the two meet without a conflict).

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\decomp-guided-20261114\t703\`
(`t703-notes.md`; `gh.cmd`; decompiles `out\d1`..`out\d5`; the TARGET census `out\target-census.txt`; logs `logs\`).
Older decompiles read again: `research\lock-scan-01\g\b1\`. Plain Ghidra 12.1.4 headless on the read-only project
copy `ghidra-kh2-t703`. The PS2 decomp (zcroker/kh2, `dk::TargetCamera`) was used only to find the routines; no
PS2 address or offset is used and no code was copied.

## What the executable does

- **The lock-on camera's collision is already the executable's.** FUN_140165700's collision switch sends mode 2 to
  FUN_140176e40: one clip from the player's upper body (170 up) to the eye through FUN_140164940 with the sphere
  list, the eye moved and its target left alone. Before that FUN_140176c70 clips the eye target from the same point
  (FUN_140164910). Both were ported in T170. The camera ray FUN_140171210 queries only the map's camera collision:
  it always reports "no object", so FUN_140164940's object-mesh normal branch never runs, and moving meshes do not
  stop the camera. Nothing tests the segment between the camera and the target.
- **Mode 3 (a script's watch) collides like mode 0, not like mode 2.** FUN_140165700 handles modes 0, 3, 6 and 8
  alike: the eye stops at the first surface between the look point and it, and the eye target takes the clipped
  eye. The rewrite ran mode 2's clip for mode 3.
- **The follow object's gate holds the lock camera's pad.** FUN_140176c70 (and FUN_140176830, mode 3's pad part)
  read the turn, zoom and R3 only while the follow object's class gate (vt+0x78) is open; shut, the look point and
  eye are still placed and clipped. FUN_140176380 (mode 3) otherwise runs mode 2's steps with blend 1.0.
- **The sphere list follows the collision groups.** FUN_1403b3e90 walks every object's kind-18 entries through
  FUN_1403ba550, so a sphere whose group a script or motion has switched off does not cut the camera.
- **No lock chooser tests line of sight or the screen.** The automatic chooser FUN_1403be4b0, the manual one
  FUN_1403bea30, the cycle FUN_1403bd460 and the stick switch FUN_1403bd750 all walk the objects that pass
  FUN_1403ba260 and their TARGET entries, with distance, height band and facing tests only. The screen test
  FUN_140176710 is used by the camera alone (zoom and yaw at the edges). So a target behind a wall or off the screen
  can be locked, and the rewrite adds no such test.
- **What the choosers do skip.**
  - TARGET entries are walked through FUN_1403b4f10, which passes over entries whose group is off (FUN_1403ba550:
    the script's on/off bits, then the motion's, then the table's default mask).
  - An entry whose byte 2 (the argument's low byte) has bit 0 set is never chosen, by any of the four.
- **A lock names an object and a group, not a shape.** The reference stores the entry's byte 0 (its group).
  FUN_1403be0f0 resolves it to that group's first live TARGET entry, else the object's first live TARGET entry.
  FUN_1403bdbe0 (the camera anchor) takes the group's first live kind-7 entry before that. The lock manager stores
  the pool (+0x30) when it takes the reference.
- **The manual lock outlives its group.** FUN_1403dcd70 state 2 keeps the lock while FUN_1403ba260 holds for the
  object, which needs any live TARGET entry, and the button is not pressed. When the held group goes off, the
  reticle and camera move to the object's first live TARGET entry and the stored pool stays.
- **Census over every objentry model (930 TARGET entries, 792 models):**
  - 416 entries have bit 0 set: every TARGET entry of 327 models (chests, field objects, gimmicks, B_EX220,
    M_EX850, ...) and some of 39 (B_EX110's origin entry, ...).
  - 139 entries sit in groups that are off by default (B_HE100 16, B_LK120 14, B_EX330's five pools, ...).
  - Lingering Will (B_EX420): pool 0 on group 22 and pool 1 on group 23, same bone and size, both on. The choosers
    keep the first at a tie, so the lock stays on pool 0 until his script switches group 22 off. This answers
    T638's open question of which of the two the lock prefers.

## Changes

- `player::follow_camera`:
  - mode 3 runs mode 0's collision (FUN_140165700 case 3), mode 2 keeps FUN_140176e40;
  - `CameraInput::follow_closed` holds the pad part of modes 2 and 3 (`manual_lock_input`); the room does not set it
    yet (the branch's T670 wires the gate's terms for mode 6).
- `test_room::enemy_target`:
  - `lock_shapes`: the lock candidates are the TARGET shapes whose group is on and whose entry is not flagged, keyed
    by their group's first live shape;
  - `held_shape`: FUN_1403be0f0's resolution, used by the reticle and the camera anchor (which first takes the
    group's live kind-7 shape);
  - a manual lock whose group goes off stays a candidate at the resolved shape while its actor has any live TARGET
    shape; its pool stays the stored one;
  - `camera_spheres` leaves out spheres whose group is off.
- `test_room::enemy_combat`: `EnemyCombat::unlockable_targets` lists the flagged TARGET entries.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS (after eliding one lifetime the first run flagged) |
| `cargo test --locked --no-fail-fast` | PASS: 1813 passed. The one failure, `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time`, is a wall-clock test (58 ticks in 60.3 tick times while five builds shared the PC); it passes alone. The shared checkout held other threads' uncommitted changes during the run |
| `cargo build --locked`, smoke `cargo run -p main --locked -- --frames 180` | PASS |
| New unit tests | the watch's collision against the lock's; the shut gate; lock shapes by group and flag; the reference's resolution; the flagged-entry list |
| TARGET census over the installed models | PASS (counts above) |
| A run in the test room, or against the installed game | NOT RUN |

## Uncertainty and what is not built

- The room's actor test stays `targetable()` (alive, not dead-marked, ...), not FUN_1403ba260's own terms (object
  type, the owner's bit 7, +0x120 bit 5, posed once) [I].
- Mode 3's exit (FUN_1403bfb30: the gate open and +0x18c & 0x1c) and the stick switch FUN_1403bd750 (an owner with
  +0x6c8 bit 29) are not built.
- `follow_closed` is never set on `main`: the gate's terms are on the branch (T670).
- A lock on an entry that is itself flagged but shares its group with a live one keys by the flagged entry, as
  FUN_1403b5650 does; the chooser's shape in that case is the unflagged one. No installed model has this layout.
- No run: nothing here was seen in the test room or compared with the installed game.

Verdict: PASS for the trace and the change (unit tests); NOT RUN in the room and against the game.
Next: a Lingering Will run to see the lock and Scan move to pool 1 when his script switches group 22 off; merge
the branch's T670 gate terms so `follow_closed` reaches modes 2 and 3.
