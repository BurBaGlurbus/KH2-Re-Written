# T636 — The event player draws in the field's scene frame: actors on the map, no mirror

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #177. Gate: development of the
event player; no final gate is inferred. Prerequisites: T090 (the first event player and its mirror), T590 (actors
drawn, the mirrored poster), T614 (tt10 524 showed no actor), T632 (event actors in map collision; found the frames
disagree in tt11 508). Build identity: a detached worktree of local `main` at `cdd65249`, package 0.1.2, with only
this change (and T637) on top. Source: the selected Steam KH2FM build (Steam build 15194255), validated each run;
the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t636\`
(`t636-notes.md`; decompiles `out\d1`..`out\d5`, constants `out\data1.txt`, symbols `out\sym1.txt`, references
`out\refs1.txt`, `out\refs2.txt`), plain Ghidra 12.1.4 headless on the read-only project copy `ghidra-kh2-t590`, no
MCP; the camera trace is `research\playable-room-20261008\cutscene-01\camera\camera-spec.md`. Runs and logs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t636\` (`tt508`, `tt508c`, `tt508nc`, `tt524`, `mu292`,
`tel201`, `ev206`, `ev712`, `rec100s`, each with `.err` / `.out`; `batch1.ps1`, `batch2.ps1`, `run-event.ps1`;
`test-full.txt`). Before-change captures for comparison: `..\t614\mu292`, `..\t632\tt508a`, `..\t632\al111`.

## Which side was wrong

- **The camera keys are right; the actors and the picture were not.** The exe negates the camera keys' y and z into
  its y-down world (FUN_1402d3d40, camera-spec §4), and the field's scene is that world turned half a turn about x,
  `(x, -y, -z)` (`test_room::from_world`). So in the scene the keys are used as stored. The map's vertices are
  already in the scene frame (the field's room renderer draws them as stored), and the map collision and the
  script's positions are in the y-down world (T632's probe: floors at the script's heights).
- **What the old event player did.** Actors at the raw script coordinates (y-down), the camera at (x, y, −z), the
  whole picture mirrored left-right when composed (T090, "Axel backwards", fixed by framing). That picture equals
  the scene seen from the right camera with the actors' heights negated, the map mirrored front to back and every
  model mirrored. Where floors are near height 0 (tt19, mu10, al10) the actors still stood about right, but the map
  read backwards (T590's poster, "SUNSET STATION") and models were mirrored (shirt lettering, the sideways spread of
  a group). Where the floor is 2520 up (tt11, tt10), the actors stood 5000 units under the map: T614's "no actor".
- **The turn.** SeqActorPosition (FUN_1402d0bd0) writes the position into the object (+0x670, FUN_1403b6100).
  A yaw alone goes through FUN_1403b6560: the facing (sin a, 0, cos a) with a in radians (FUN_1403b7470); with
  x or z turns, FUN_1403b65f0 stores (x, y + 180, −z) degrees for the Euler matrix (FUN_1401aae60). FUN_1403ccb90
  builds the rows (f × up, …, −f), and FUN_1401a5180 negates the matrix's y and z rows for the model. In the scene
  both come to rot_z(z) · rot_y(−(y + 180)) · rot_x(x); a yaw alone is rot_y(180° − a), the field's own
  convention for objects (`world_map`, NPCs). No mirror anywhere.

## Changes

- `cutscene::frame` (new): the scene point of a y-down position, the object's scene rotation from the script's
  degrees, the actor's root, the camera from its keys, the scene ↔ y-down matrix for the effect VM. Unit tests.
- `cutscene`: actors placed by `frame::actor_transform` (the script position plus the collision's offset, turned
  as above); the turn about the body's centre is gone; the composed picture is no longer mirrored.
- `cutscene::fx`: the camera from `frame::camera`; the effect VM's game space is the y-down world (`(x, −y, −z)`
  of the scene, was `(x, −y, z)`), in the view matrix and for bound effects; bound effects follow the same actor
  root.
- The roll keeps the sense the old picture had (`rotate_local_z(−roll)` now that the picture is not mirrored), as
  the field's boss event camera does; FUN_1401aadc0's own sense is not resolved [I].

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked`, `cargo build --locked --release -p main` | PASS |
| `cargo test --locked --no-fail-fast` | PASS, 1752 passed, 0 failed (`test-full.txt`) |
| New unit tests: a yaw faces where the exe's facing vector points (several angles, up stays up, no mirror); a floor 2520 up meets the camera keys; the scene ↔ y-down round trip | PASS |
| tt11 event 508 frames 60–1100 (`tt508`) | PASS: the station from above; the train; Roxas, Hayner, Pence and Olette on the platform beside the train and close up, "SUNSET STATION", "TICKET" and Pence's "DOG STREET" reading the right way. Before: no actor in any shot and the signs backwards (`..\t632\tt508a`) |
| tt10 event 524 frames 30–300 (`tt524`) | PASS: Roxas in shot on the map at 65 and 300 (T614: none) |
| mu10 event 292 frames 150–300 (`mu292`) | PASS: Goofy's jump at 235; Sora, Donald, Goofy and Mulan in the hall at 300 with their shadows. The group is now the mirror image of T614's capture (Mulan right, Goofy left), as the unmirrored models put them |
| tt01 event 201 (`tel201`), tt06 event 206 (`ev206`, "GARAGE" reads the right way), tt04 event 712 (`ev712`), tt01 recap 100s (`rec100s`) | PASS: actors on the map, subtitles and the recap page as before |
| tt11 508 frames 100–262 with and without `KH2RW_NO_EVENT_COLLISION=1` (`tt508c`, `tt508nc`) | The falls T632 logged are unchanged (the collision works in the y-down world and was right): the kids are placed 120 below the platform at 178–221, so without collision their heads stick out of the platform at 240, and with it they fall out of view until their next placement on it at 266 (below) |
| al03 Mickey events | Not rerun: they play in the field (`test_room::mickey`), which this change does not touch |
| Side by side with the game | NOT RUN |

## Uncertainty

- The camera roll's sense is the old picture's, not traced [I]. Roll keys are rare (tt11 508 camera 10: 1.2°).
- FUN_1403b6f20 (the yaw's wrap before the sine) was not decompiled; taken as a wrap [I].
- The kids in tt11 508 placed 120–317 under the platform: in the game they cross the platform. Either the exe's
  object takes the motion's root travel (FUN_1403b7ca0, not applied by the event player, T632) or its ground solve
  reaches further up than the port's; not traced [U].
- Whether every event looks right now was not checked; nine events were.

## Verdict

PASS for the change: the event player now draws in the field's scene frame from the exe's own conversions (camera
keys as stored, script positions and turns through the object matrix and FUN_1401a5180), so tt11 508 and tt10 524
show their actors on the map, the map's lettering and the models read the right way, and the events that looked
right still do. Not compared with the game.

## Next

#177: the tt11 508 kids under the platform (root travel FUN_1403b7ca0 or the solve's reach); then the slope tilt
and foot IK on top of T632.
