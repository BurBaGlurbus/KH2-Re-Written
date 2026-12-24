# T640 — Event objects carry their motion's root travel; the slope tilt; the landing motion

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #177. Gate: development of the
event player; no final gate is inferred. Prerequisites: T632 (event actors in map collision), T636 (the event
player in the field's scene frame), T637 (Pride Lands events load). Build identity: a detached worktree of local
`main` at `e79759fc`, package 0.1.2, with only this change on top. Source: the selected Steam KH2FM build (Steam
build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t640\`
(`t640-notes.md`; decompiles `out\d1`, the `0x9b8` writes `out\find-9b8.txt`, references `out\refs-beec0.txt`;
earlier decompiles reused from `drive-magic-20261026\g\range`, `command-deck-20261020\out`, `t632\out`), plain
Ghidra 12.1.4 headless on the read-only project copy `ghidra-kh2-t590`, no MCP. Runs and logs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t640\` (`probe508`, `tt508root`, `lk119a`, `lk119p`, `lk119b`
(probe runs); `batch1.ps1` → `tt508`, `tt508off`, `tel201`, `mu292`, `ev206`, `lk119`, `lk119off`, each with
`.err` / `.out`; `load-*.err` (`--load-only`); `lk119-675-pair.png`, `mu292-235-pair.png`; `run-event.ps1`;
`test-full.txt`).

## Why the tt11 508 kids fell

- **The exe moves every object by its motion's root travel.** The motion clock samples the root-position curves
  each tick and keeps the change since the last sample (FUN_1403c8520, y and z negated into the y-down world);
  FUN_1403b89a0 adds that change, turned by the object's facing (FUN_1403b7ca0; nothing for an object with a
  parent), to the object's displacement before the map solve, collision on or off.
- **A motion start moves the object by the whole root.** SeqPlayAnimation sets the motion (FUN_1403c8730 →
  FUN_1403c8a40, controller +0x34 bit 0); FUN_1403c73c0 then zeroes the last sample before the first one, so the
  first tick's change is the root position at the start frame. Past the end the clock takes the change to the end
  and from the return frame (FUN_1403c6740).
- **The model is drawn without its root** (as every field port does: `npcs::build_anim`, the enemy and party
  poses). So with no collision the object at script + turned root and the model without its root draw exactly
  where the event player drew the model with its root in the bones: nothing changes. With collision, the solve
  acts on where the model really is.
- **tt11 508**: the kids' run motions carry 700 units of travel in their root (z −705 → 0), Roxas's 1230; the
  script's position is where each run ends, at the lower floor's height (−2520). The runs start on the plaza and
  the station steps; with the root on the object the ground snap walks them up the steps onto the platform
  (−2640, 120 up). The event player kept the object at the run's end, under the platform, where no floor is in
  reach, so it fell. Not the floor search's reach.

## The slope tilt and the landing (traced, ported)

- **Slope tilt** (FUN_1403ccb90 → FUN_1403cd220): on the map, in the ground action, with a second and third body
  entry of kind 0/4 (+0x798 / +0x7a0), the object's turn is rebuilt from the line between the floor points under
  those entries: each entry's point through its bone's world matrix (FUN_1403c9c00 / FUN_1403b50f0), raised by its
  height offset, dropped onto the map along a segment of its height above and below (FUN_1403f3dd0 →
  FUN_14040c2b0); forward = second − third, the rows those of a facing. The lions' entries are on bone 0x4000, the
  object's own matrix before FUN_1401a5180 negates rows 1 and 2, so their local z runs backward (the second, at
  z −30, is the front). The point needs the bones posed once (+0x9b8 bit 10, set by FUN_1403bfab0 after each pose,
  never cleared).
- **Landing motion** (FUN_1403cbc30 sets the jump's land motion to 5; FUN_1403cb940 / FUN_1403b7890 on landing):
  if the object's motion set has motion 5, it plays from its first frame without a blend and motion 0 is queued
  after it (FUN_1403c86a0, FUN_1403c8310); they replace the event motion until the script plays another. The set's
  motion is read by its slot (FUN_1403c7c50) and its clock's 0 is the motion's FrameStart, as the field's motions
  run (`test_room::clip_for`).

## Changes

- `cutscene::root_motion` (new): the motion frame the event player shows, the controller's root sample per motion
  start (whole root first, the change after, the wrap's two parts), the root turned into the y-down world.
- `cutscene::collide`: every event-class object is stepped (types 7/0x16/0x18 and crowds are not; collision only
  with a body): the root's change is added to the displacement; `Ground::root` keeps the turned root so the drawn
  offset is the object's place less the script's and the root's; the land motion is started on a landing.
- `data::motion_eval::root_at` (new, additive): the root-position curves alone at a frame.
- `cutscene::slope_tilt` (new): the two entries, their points, the floor segment, the facing rows; `cutscene`
  applies it to the actor's turn when `Grounds::on_ground`, and logs `event_tilt`.
- `cutscene::landing` (new): which motion plays after a landing; `cutscene::load` reads the set's motions 5 and 0
  for actors with a body (logged as `event_land_motions`); `cutscene::present` and the root clock follow it.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked --release -p main` | PASS |
| `cargo test --locked --no-fail-fast` | PASS: 1763 passed, 0 failed before the landing's start-frame fix; after it 1762 passed and the `frame_limit` wall-clock test failed (58 ticks in 61–66 tick times) while another build loaded the machine, also on its reruns alone; once the load dropped it passed three times out of three, as on the base commit (`test-full.txt`, `test-frame-limit-rerun.txt`, `test-frame-limit-base.txt`) |
| New unit tests: the first tick moves by the whole root, then by its change, summing to the root's end; a new record starts again; a wrap adds the loop's travel; the turned root lands where the model draws it; the root's travel moves the object along the floor and leaves no drawn offset off the map; a level forward gives the facing's own turn; a slope pitches the model up it; the floor under each point sets the line, out of reach keeps the facing, an unposed bone leaves it untilted; the landing plays 5 then 0 until a new record | PASS |
| tt11 508 frames 178–270 (`tt508`) | PASS: Hayner, Pence and Olette come up the station steps and run onto the platform beside Roxas (190–255); the close-up behind them at 266/270. The kids' objects end 120 up (offset −120), Roxas's 317 up after his climb; Olette leaves the ground at 206 and lands at 217 on the plaza floor. With `KH2RW_NO_EVENT_COLLISION=1` (`tt508off`, the T636 behaviour) their heads stick out of the platform at 240 |
| lk00 119 (`lk119`, `lk119b`; `lk119off` without collision) | PASS: the tilt follows Pride Rock's slope, pitches of 0.6° to 19° with the yaw unchanged (event_tilt), e.g. the Sora cub, Nala and Goofy at 675 (`lk119-675-pair.png`), Scar at 795. The first port had the front and rear swapped (a 180° turn): fixed by the object matrix's backward z above. No lion falls now |
| tt01 201, mu10 292, tt06 206 (`tel201`, `mu292`, `ev206`) against T636's captures | PASS: same pictures (pixel differences are the effects' timing); the logs show every object without collision with no drawn offset (object − script − root = 0) |
| Landing motions read (`--load-only`, `load-tt_11_508`, `load-lk_0_119`, `load-mu_10_292`) | PASS: motions 5 and 0 found for 2, 7 and 3 actors with a body (Roxas's land motion 13 frames; the lions' 18–64) |
| Landing motion in a run | NOT RUN: no event run here lands an actor whose set has motion 5 (Olette's N_EX520_RTN has none, and no lion falls now); unit test only |
| Side by side with the game | NOT RUN |

The batch ran on a build that still had an env-gated probe log (`KH2RW_T640_PROBE`, unset in the batch); the
committed code differs from it by that log's removal, the `event_land_motions` log and one unit test.

## Uncertainty

- The motion's root rotation is not applied: the exe turns the object by the root's yaw change (FUN_1403b4ce0)
  and turns the travel by the current root yaw [U]; the kids' and lions' roots have no rotation.
- The blend before a motion starts holds the root at zero in the exe and the clock waits for it; the event player
  has no event blend clock, so the root starts with the record [U].
- A placement in mid-motion now draws the model where the exe would (object reset, root not), which differs from
  the old "script + bones" by the root at that moment; no such case was seen.
- Pence's first tick sweeps the whole 720-unit root from the run's end and stops at a wall 51 units short; the exe
  makes the same single sweep [I], not compared.
- The tilt reads the bones of the current pose placed with the untilted turn; the exe reads the last pose's world
  matrices with the last tilt [I]. Bone numbers with bit 15 leave the object untilted [U]. +0x18c bit 6, the
  action's +0xc bit 1 and FUN_1403ba9a0 are taken as clear [I].
- +0x194 bit 4, which keeps an object's motion on landing, is taken as clear [U].

## Verdict

PASS for the change: event objects now carry their motions' root travel as the exe's objects do (FUN_1403c8520,
FUN_1403c73c0, FUN_1403b89a0 / FUN_1403b7ca0), so tt11 508's kids climb the station steps onto the platform
instead of falling; four-legged event objects tilt with the slope from the floor under their second and third
bodies (FUN_1403cd220); a landing plays the set's motion 5 then 0. Unit tests and four events' runs; the landing
motion is unit-tested only. Not compared with the game.

## What #177 still has

| Op | Why not |
| --- | --- |
| 0x1C IK on/off | Foot IK (FUN_1403c8070: object-collision kinds 10/11 as targets, needs 0x0C) traced, not ported: the motion evaluator has no external IK targets |
| 0x0C map collision | Root rotation and the blend's held root (above) |
| 0x42, 0x4E, 0x4D, 0x21, 0x4A, 0x46, 0x51 100/101, project modes | As T636 |

## Next

#177: foot IK (external IK targets in `motion_eval`), the root's rotation, the event blend clock.
