# T881 — Cutscenes: the 17 unplayed command kinds sorted; SeqFollowPlayer (0x4A) played (#177)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T881 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 36) |
| **Prerequisites** | T500, T875 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126f` |

Private evidence (outside the checkout):
- `%LOCALAPPDATA%\KH2FinalRewrite\research\story-20261107\opcodes\opcodes-spec.md` and `out\switch\1402cb5d0_FUN_1402cb5d0.c` (the player switch);
- `...\issues-pass-20261125\t174\out\r36a`, `r36b` (0x3F: FUN_1402d9730 → task FUN_1402d9030).

Lists: `%USERPROFILE%\kh2-issues-out\pass-20261125\event-list-r36.txt` (`event_census --list 3f,4d,4a,42,1c,52,21`). Run: `ev-lm04` (lm04 event 502, captures at 240 / 300 / 500 / 700).

## The 17 kinds T875 found unplayed

| Kind | Opcode | Installed records | What it is | Verdict |
| --- | --- | --- | --- | --- |
| ObjectCamera | 0x31 | 0 | Hands the event camera back to the field camera | Not in installed events |
| SystemScreen | 0x3B | 0 | Opens system screen 7 | Not in installed events |
| SequenceEffect | 0x3C | 0 | The caller's effect sequence set | Not in installed events |
| ObjectPause | 0x41 | 0 | `DAT_142a11400` bit 5 | Not in installed events |
| Spawn | 0x45 | 0 | Spawns an actor at the origin | Not in installed events |
| CameraDamping | 0x4C | 0 | Loader: camera damping | Not in installed events |
| Separator | 0x14 | 2187 | No handler in the loader or the player | Nothing to play |
| Map | 0x03 | 951 | Read by the event start / map code, not the player switch | The room is chosen by the caller |
| Setup | 0x0F | 951 | Loader gate: waits while FUN_1403ac230, then lets the player start | Nothing to play |
| StopEffect | 0x3F | 447 | FUN_1402d9730 starts task FUN_1402d9030. It waits until no event effect instance is live (DAT_140b653c8, 128 × 0x50), then frees the finished effect files (DAT_140b653d0 state 2, FUN_1402cee10). A resource free with nothing on screen | Nothing to play (the rewrite's effects end on their own) |
| WallClip | 0x52 | 2 | The map-occlusion test for the camera. Both installed uses turn it off | Nothing to play while off |
| **FollowPlayer** | 0x4A | 12 (ca08 125, hb08 108, lm04 502, nm06 126) | The camera's eye and target through the player object's matrix | **Played (this task)** |
| TextureFade | 0x21 | 21 | entity +0xaa4 value / rate; the consumer is not traced | Left: needs the consumer |
| MapObjects | 0x4D | 32 | Hides or shows field objects whose class value is under 2000 | Left: the event player has no field objects |
| Lights | 0x4E | 36 events | Per-actor 3-light rigs; the consumer math is not traced | Left: lighting |
| MapSound | 0x42 | 106 | Pauses or resumes the map's ambient sounds (kind 2) | Left: the event player plays no map ambience (#182) |
| Ik | 0x1C | 158 | entity +0x120 bit 30, the actor's foot IK | Left: the event player has no foot IK |

## Changes

- `event::Timeline`:
  - `follows_player(frame)`: the last `FollowPlayer` at or before the frame; `stop` 0 starts it;
  - `followed_actor()`: [I] the first actor whose object is 0x553, 0x5d1 or 0x23c. The exe picks one per world (FUN_1402ceb10 / FUN_1402ceb00).
- `cutscene`: while it follows, the camera pose is put through the followed actor's placed transform (rotation and translation), as FUN_1402d3590 puts the eye and target through the object's +0x40 matrix.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p event -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| lm04 event 502 (`ev-lm04`) | PASS: the followed actor is 1 (object 1363 = 0x553, h_ex630, mermaid Sora). Through the follow (250–678) the captures at 300 and 500 frame Sora as the shots intend |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The followed object, where an event places more than one of the three.
- [U] Scale in the object's matrix is not applied.

## Verdict

PASS for 0x4A. #177 has five kinds left that need systems the event player lacks: the texture-fade consumer, field objects, light rigs, map ambience and foot IK.

## Next

#177:
- the texture fade's consumer (+0xaa4);
- map ambience in events (with #182);
- the remaining kinds by size.
