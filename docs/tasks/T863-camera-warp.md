# T863 — `camera_warp`: the follow camera takes its goals at once; friend and collision-type calls traced (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T863 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 30) |
| **Prerequisites** | T861 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125z` |

Private evidence (outside the checkout):
- in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
  - `r30i` (FUN_140165bc0, FUN_140164e70);
  - `r30j.txt`, `r30k.txt`, `r30l` (the camera update FUN_140166100), `r30m` (FUN_140164d70);
  - `r30n.txt`, `r30o` (obj+0x740's users, FUN_1403b8720);
- `research\enemy-ai-20261016\out\traps-all\traps\` t1_193, t1_200, t6_013, t6_014, t10_056, t10_057.

## What the original does

**1:193 `camera_warp`** (FUN_140430b40):
- It sets the main camera's (DAT_140718c60) +0x40 (FUN_140165bc0).
- The camera update (FUN_140166100) runs the mode's routine. Then, with the flag set, it takes the target angles (+0x38 / +0x3c), clears the flag and calls FUN_140164d70.
- FUN_140164d70 copies each goal (look point +0x64, eye +0x84, angles +0xa4) into both its last value and its current value. So the following ease (FUN_140165700) has nothing left to do, and the view jumps to where it is going.

**Traced, not built:**
- **6:14 `friend_get`** (FUN_1403c3270(n)) answers party member n's object.
- **6:13** (FUN_1401b48d0), **10:56 / 10:57** (the warp points: FUN_1401b4f00 / FUN_1401b1b10, NaN lanes zeroed first) act on a member.
- The script world has no party member objects: `sysobj_party` answers Sora only. So none of these is built.
- **1:200 `obj_set_bg_collision_type`** (FUN_14042da80) puts `args[1] & 0xf` into obj+0x740 bits 3..6. That field is the object's floor-query kind: FUN_1403b8720 passes it to FUN_1403f3dd0 (the floor under the object, 100000 down, 200 up). FUN_1403f3dd0's use of the kind was not read, so it is not built.

## Changes

- `player::follow_camera::FollowCamera::warp`: on its next update the current look point and eye take their goals, and their last goals too, instead of easing.
- `ScreenState::camera_warp`; `boss::requests` sets it from the script's request. The room's camera update (`room_simulate`) hands it to the follow camera.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p player -p main --all-targets --locked -- -D warnings` | PASS |
| A warp in a run | NOT RUN (none of the 7 scripts' calls was reached) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The follow camera's yaw already follows its target directly; only the look point and eye ease, so only they are snapped.

## Verdict

PASS by reading for `camera_warp`. The friend calls and the collision type are traced only.

## Next

#61:
- party member objects in the script world (then `friend_get`, `party_get_weapon`, the warp points, `friend_set_target`);
- FUN_1403f3dd0's kinds for `obj_set_bg_collision_type`.
