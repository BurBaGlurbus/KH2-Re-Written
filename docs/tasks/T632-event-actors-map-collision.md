# T632 — Event actors in map collision (SeqBgcol 0x0C): snap to the floor, fall, land

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #177. Gate: development of the
event player; no final gate is inferred. Prerequisites: T500 (event opcodes), T601 (what #177 still had), T614
(0x0C driving the shadow's height fade), the map solver port (`collision::solve`, collide-01). Build identity: a
detached worktree of local `main` at `68fbda67`, package 0.1.2, with only this change on top. Source: the selected
Steam KH2FM build (Steam build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t632\`
(`t632-notes.md`; decompiles `out\d1`..`out\d11`, data `out\data1-4.txt`, searches `out\find-120.txt`,
`out\find-254.txt`, `out\find-138.txt`, references `out\refs1.txt`), plain Ghidra 12.1.4 headless on the read-only
project copy `ghidra-kh2-t590`, no MCP. Runs and logs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t632\`
(`tt508a`..`c`, `tt508off`, `al111`, `eh118`, `ca106`, `lk119a`, each with `.err` / `.out`; `clippy.txt`,
`test-full.txt`; `run-event.ps1`; event dumps `dump-*.txt`, census `census-0c-1c-4e-4d-42.txt`).

## Findings

- **An event actor is an event object.** SeqPlayAnimation makes it through FUN_1403df930 with bit 30 of the
  object id; every objentry type but 7, 0x16 and 0x18 is then built by FUN_140419230 on the plain object
  (FUN_1403b3200): collision class 6, the ground action (ACTION_IDLE), the FallMax default of the movement block
  (FUN_14040a440), and a map body from the first object-collision entry of kind 0 or 4 (+0x9b8 bit 0). The event
  class keeps the base's leave-ground and land callbacks (FUN_1403b7850, FUN_1403b7890).
- **0x0C** clears (+0x120 bit 0, on) or sets it; the object starts with it set. FUN_1403ba940 lets an object meet
  the map only with a body, bit 0 clear and no parent (an AttachEffect child never does).
- **The script writes the position directly**: SeqActorPosition once (FUN_1403b6100), SeqPosMove each tick of its
  move (FUN_1402d6af0 → FUN_1403b64d0). FUN_1403b89a0 then runs as for any object: the action's displacement every
  second tick (dt 2, half a tick), and with map collision on the map solve FUN_14016fec0 — on the ground the feet
  snap onto the floor in reach (offset above, three offsets below, at most offset − height − 1 down). No floor:
  FUN_1403b7850 → ACTION_IDLE +0x20 (FUN_140409b00): FUN_1403cbc30(obj, 0) and the jump action, a fall from rest
  under gravity capped at FallMax a tick (FUN_1403cb360); the air query lands it (ground action again).
- **Also gated by 0x0C, not ported:** the slope tilt of objects with a second and third body entry
  (FUN_1403ccb90 → FUN_1403cd220: the model turned to the line between the floor points under those two bodies —
  the Pride Lands quadrupeds), and foot IK (FUN_1403c8070, which also needs 0x1C on: entries of kind 10 and 11
  become IK targets).

## Changes

- `event::map_collision` (new): the frame the actor's current object was made (first animation, or the first
  after a leave or cache clear), whether 0x0C has it on since then, whether it rides a parent.
- `cutscene::collide` (new): the event body (class 6, types 7/0x16/0x18 left without), the per-tick object step
  (script writes, the two-tick action displacement, `collision::solve` on the ground and in the air, leave ground
  and land), the background groups switching the collision meshes, an `event_collision` log line per switch or
  change, `KH2RW_NO_EVENT_COLLISION=1` to leave every actor at the script's place (comparison aid).
- `cutscene::load`: each actor's body, the map collision (every group) and SSTM FallMax. `cutscene`: the step
  after the event tick; the drawn placement moved by where the collision left the object; the shadow's height
  fade now needs a body and no parent and counts 0x0C only since the object was made.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` | PASS, 1738 passed, 0 failed (`test-full.txt`) |
| New unit tests: spawn after a leave, 0x0C since the spawn, attached; the body entry and class; ground snap held, kept when switched off, reset by a new placement; a fall from 200 lands in 25–45 ticks, never faster than FallMax | PASS |
| al10 111, eh14 118, ca02 106 (`al111`, `eh118`, `ca106`) | PASS: the actors switched on snap onto the floor by 0.1, 1.7, 0.4, 2.2 and 16 units; none falls |
| tt11 508 (`tt508a`..`c`) | The four actors switched on are placed 120–317 below the first floor over them and fall (the probe found floors at exactly the script's heights, so the script's coordinates are the collision's). Whether the game shows the same, or the area's background groups hide that floor (the event player starts with every group on), not known [U]. The event player draws tt11's actors far from its camera anyway (below) |
| lk00 119 (Pride Lands) | NOT RUN: the event is rejected before playing — an lk model's remaster texture is 704×8960, over the 8192 bound of the replacement reader (a separate, older matter) |
| Side by side with the game | NOT RUN |

## Uncertainty

- The ground action's own displacement (FUN_140422350) is taken as zero for an event object (no move request) [I].
- Root-motion curves (FUN_1403b7ca0) are not applied by the event player at all; the collision sees only the
  script's writes [I that event motions carry their travel in the bones].
- The land callback plays motion 5 when the object's set has it (FUN_1403b7890 / FUN_1403cb940); not done [U].
- Types 7, 0x16 and 0x18 are built on their own classes; left without collision [U].
- Records of one frame are taken in script order but against the spawn frame by number: a 0x0C at the very frame
  of a respawn counts for the new object [I].
- The event player's frames: in tt11 the event camera's keys are near y +2600 while its actors stand at −2520 to
  −2640 in the collision's (and the script's) coordinates, so the actors are drawn far from the map the camera
  shows; the mirrored posters (T590) point the same way. Not part of this task; it decides where the snapped
  actors are seen, not where the collision puts them.

## Verdict

PASS for the change: event actors switched into map collision by 0x0C now stand where the exe's solver puts them
(snapped onto the floor in reach, falling and landing when there is none), from the script's direct writes, with
the exe's class, body and fall; tested by unit tests and three events' logs. Not compared with the game; the slope
tilt and foot IK it gates are traced, not ported.

## What #177 still has

| Op | Why not |
| --- | --- |
| 0x0C map collision | Done for the position; the slope tilt (FUN_1403cd220) and the land motion are not |
| 0x1C IK on/off | Foot IK (FUN_1403c8070, needs 0x0C too) traced, not ported: the event player has no IK targets |
| 0x42 map ambient sound pause | The event player plays no map ambient sounds |
| 0x4E light rigs | Neither the field nor the events light models (everything is drawn unlit); nothing to reuse |
| 0x4D hide map objects | The event player spawns no field objects |
| 0x21, 0x4A, 0x46, 0x51 100/101, project modes | As T614 |

## Next

The event player's coordinate frames (actors against the map and camera in tt11, the mirrored posters); then the
slope tilt and foot IK on top of this; the lk HD texture bound so Pride Lands events play.
