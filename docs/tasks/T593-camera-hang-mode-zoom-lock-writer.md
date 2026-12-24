# T593 — Camera mode 6 (the ledge hang), the zoom lock's writer, the lock manager's hide flag

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #53. Gate: development of the
test room's camera; no final gate is inferred. Prerequisites: T170, T171, T510, T570 (camera modes 2, 5, 8, the
zoom lock test, the camera rows), T462 (merman), T490 (the field carpet). Build identity: detached worktree from
local `main` `9f3a2986`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255), validated
each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t593\`
(`t593-spec.md`; decompiles, data dumps and operand searches `out\a1`..`out\p2`; logs `logs\`). Plain Ghidra
12.1.4 headless on a private read-only project copy (`ghidra-kh2-t593`), no MCP. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t593\` (`zoom-tt05`, `zoom-al00`, `zoom-al00b`, `zoom-lm01`,
each with its `.jsonl`, `.out`, `.err` and captures; `test.txt`).

## What the executable does

- **An object's action.** obj+0xc is a handle to its current action, one of 64 static `YS::ACTION_*` objects
  (FUN_140409d20, table 0x140750d30). The constructor (FUN_1403b3200) starts action 0, and FUN_1403b4da0 changes
  it (old leave, new enter, obj+0xc = new). Each action object holds an id and a flag word.
- **The zoom lock (FUN_1403babf0)** is flag 0x8 of the followed object's current action. Only the carpet ride
  (ACTION_CARPET, 10) and its blow (0x15), merman Sora's float (ACTION_LM, 0x1d) and three world limits
  (Ts::ACTION_LIMIT_MULAN, _PETERPAN, _RIKU) have it. The same flag makes the move request three-dimensional
  (FUN_1403a8fa0), so the right stick's up/down bits raise and lower the merman instead of zooming. The carpet's
  jump (0x14) and the merman's dash (0x27) do not have it. Only camera routines read the lock. No run-time writer
  of an action's flags was found; four actions built at start-up (0x1e, 0x22..0x24) were not read.
- **Camera mode 6 is the ledge hang.** Its entry FUN_1401774f0 is called only by `YS::ACTION_HANG`'s enter
  (FUN_14040efa0, which plays motion 7), for the lead player (obj+0x6c8 bit 7). It ends first person and sets
  mode 6 from any mode; radius and yaw stay. The hang's leave (FUN_14040ef20) ends it (FUN_1401656f0). The hang
  itself starts only from the jump (FUN_1403cb680 -> FUN_14040ea20): a player-type object past the jump's
  rise, with a hang record (obj+0x148) and a ledge from the walk collision within its reach.
- **Mode 6's update (FUN_140177600, FUN_1401772c0).** The first frame casts the camera ray from the player to
  its kind-0x11 shape (else its target point) and keeps the hit, or the point, as the anchor; the yaw target
  goes behind the facing. Then: R3 recentres (yaw target behind, row radius, eye on its target), else the right
  stick turns 3 degrees a frame; the zoom runs unless the lock holds (R2 does not override it here). The look
  target is the anchor, the yaw eases 10 degrees a frame, the eye target is the radius back along the yaw, 220
  below the anchor less the radius curve. Its clip pushes off 30, not 5 (FUN_140164940's last argument); on a
  hit the frame's radius and yaw target go back and it is placed and clipped again. The common spring and mode
  0's post-spring clip follow. Lock-on keeps mode 6; a watch (mode 3) replaces it.
- **The lock manager's hide flag.** The manager is a member of the global `YS::FIELD_COMMAND` (+0xbe8); the hide
  word is its +0x40. Only its constructor (FUN_1403dcb30) and FUN_1403dd5b0 write it, both with 0; FUN_1403dd770
  tests it. No absolute or member store elsewhere was found, so nothing in this build sets it.

## Changes

- `player::player_class::action`: `HANG`, `CARPET`, `CARPET_JUMP`, `CARPET_BLOW`, the action flag table
  `FLAGS` (from 0x140750950), `ZOOM_LOCK` and `zoom_locked`.
- `player::follow_camera`: `Special::Hang`, `enter_hang`, `leave_hang`, `tick_hang`, `place_hang_eye`,
  `clip_push` (the push-off argument of FUN_140164940), `HANG_EYE_DROP`, `HANG_PUSH`, `CameraInput::hang_point`.
  The zoom lock's doc names its source.
- `test_room`: `camera.zoom_locked` now comes from Sora's current action (`zoom_action`: the carpet ride's, or
  the merman's float or dash); `camera_zoom_lock` log events; `KH2RW_TOUR_ZOOM=<from>-<to>` [tour aid] pushes the
  right stick's zoom out. `carpet_room::action` gives the ride's action.
- `test_room::game_over`: a revive drops mode 6 (FUN_140164c60 starts the new player's camera in mode 0).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` (`test.txt`) | PASS (every binary, the wall-clock `frame_limit` test included this time) |
| Smoke `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| New unit tests: the zoom-locked actions; hang anchor from the ray, turn, the lock without override, the eye 220 below; the 30 push-off and the undone zoom; lock-on keeps the hang, a watch and the leave end it | PASS |
| tt05, zoom out 200..330 (`zoom-tt05`) | PASS: no action, unlocked; radius 420 -> 500 by tick 210 |
| al00 carpet tour, zoom out 130..420 (`zoom-al00`, `zoom-al00b`) | PASS: ACTION_CARPET locked from tick 5, radius stays 420 to tick 300; the jump (0x14) unlocks and the radius reaches 500 by 330; the landing at 351 locks again |
| lm01 merman (`KH2RW_WORLD_PLAYER_TOUR=11,1`, zoom out 640..800, `zoom-lm01`) | PASS: ACTION_LM (0x1d) locked from tick 165; the radius stays 600 (row 1) through the zoom |
| Mode 6 in a run | NOT RUN: the ledge hang (ACTION_HANG) is not built, so nothing enters mode 6 |
| R2 held through the lock, the merman's dash, the carpet's blow, in a run | NOT RUN (unit tests only for R2) |
| By hand, or against the installed game | NOT RUN |

## Uncertainty

- Mode 6's follow-object gate (class vt+0x78, FUN_1403a8e90 for Sora: mission, event and object locks) is taken
  as open [I]; modes 5 and 8 still use `first_person_ok` for theirs (T570).
- The kind-0x11 shape behind the hang anchor is not fed (`hang_point` stays `None`, the player's position).
- The four start-up actions' flags and any run-time change to an action's flags are not traced [U].
- The world limits with the flag (Mulan, Peter Pan, Riku) are not in the room, so their lock is untested.
- The hide flag: the search covered the stores the compiler makes for a global member and the manager's own
  methods; a copy through a generic routine would not show [I].

## Verdict

PASS for the change: the zoom lock comes from the action flags the exe reads and holds the zoom on the carpet and
in Atlantica in runs; mode 6 is translated with unit tests but has no trigger in the room; the hide flag has no
writer in this build. No hand play and no side-by-side.

## Next

The ledge hang (FUN_14040ea20, FUN_140184e30, the obj+0x148 record) so mode 6 runs; the other mission widgets'
HUD slots; dynamic camera-collision objects when a supported room makes them.
