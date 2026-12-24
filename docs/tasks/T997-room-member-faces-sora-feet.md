# T997 — Rooms: party members' motion faces; T998 — Sora's feet on the ground (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T997, T998 |
| **Gate** | G-FIELD presentation, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T992 (`face_animation`), T994 (`motion_eval::Ground`, `World::foot_ray`) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-objects` off local main 9427b9e4 |

burba (2026-11-28): "do whats not built". These are T992's and T994's own Next items.

Evidence: the exe facts are T992's and T994's records'. Counts by the `data` example `motion_triggers`: P_EX020's motion set has 11 range triggers of kind 0x17 (slots 42, 46, 50 and 54 ask for number 10), P_EX100's 215, N_EX510_RTN's none.

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\`: `obj-hit.out` (party hit tour, face log), `obj-feet.out` (three rooms, foot log), `obj-feet-on`, `obj-feet-off`, `obj-feet-compare.png`.

## Changes

- T997, `face_animation`:
  - `member_asks`: each party member's root gets the numbers its shown motion's range triggers 0x17 ask for at its frame (`MotionData::events`);
  - `npc_asks`: the same for a townsperson's motion (`Anim::source`'s triggers). The installed townspeople's motions checked ask for none, so their faces idle;
  - the face log line says whether a node plays an asked animation.
- T998, Sora's feet (the room's gate is FUN_1403c8070's: a body on the map, no parent):
  - `motion_eval::evaluate_shared_on`; `ClipPoses::bones_with_chains_on` with the kit's foot table (`Skin::feet`, from the object collision's entries of kind 10 and 11) and the motion's root taken off the target and put back;
  - `RoomWorld::foot_hit` / `MapWorld::foot_hit`: FUN_1401712b0's cast in scene coordinates;
  - `room_present`: with Sora skinned on the GPU and a map under him, each leg chain's target goes through his position and turn onto the map; the kept target pose is made again when he stands somewhere else. `KH2RW_NO_FOOT_IK=1` leaves the feet as the motion has them; `KH2RW_FOOT_LOG=1` prints the feet placed each tick and, every 120 ticks, the map's count of foot polygons.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p collision -p data -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `obj-hit.out` (party hit tour) | PASS: Donald's and Goofy's pages show an asked image 10 times in all (7 and 3), between their blinks; Sora's as in T992 |
| `obj-feet.out`: hb04, bb01, he05 for 200 frames each | PASS: 1379 of 3206, 39 of 245 and 228 of 792 polygons take a foot; standing at bb01's spawn one foot is placed every tick, at the other two none (the cast ends at the floor when the motion already has the foot there) |
| `obj-feet-on` against `obj-feet-off` (bb01, tick 150, Sora mid-stride) | PASS for no change where no foot is placed: the two captures are equal pixel for pixel |
| Sora standing on a slope or a step | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The trigger frames are compared with the clip's ticks, as the kit's other range windows are.
- [I] The controller's +0x168 bit 0 is taken as set, as in T994.
- Not built: the members', townspeople's and enemies' feet (their presenters pose them elsewhere); the placement inside a motion switch's blend (FUN_1401c3a30); Sora's vertex path (not skinned on the GPU) keeps the motion's feet.

## Verdict

PASS at build and run level; the visible effect on a slope is not shown.

## Next

- A room run with Sora placed on stairs, to see the placed feet.
- The members' and townspeople's feet.
