# T807 — The mission's failure overlay (#187, #163)

- **ID:** T807
- **Gate:** G-MISSION, no gate advanced
- **Owner:** Claude (issues pass 2026-11-25, round 2)
- **Prerequisites:** T318 (missions), T644 (the current event's makers)
- **Build/source identity:** Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125`

Private evidence (outside the checkout): FUN_1403a3800 in `%LOCALAPPDATA%\KH2FinalRewrite\research\coliseum175-20261107\d\c4\`, FUN_1403a31a0 in `research\coliseum-rounds-20261110\d\r2\`.

## What the original does

- A mission record's kind-3 sub-record (FUN_1403a31a0 case 2) names the failure overlay's event entry, kept at mission +0xf8, beside the start (+0x68, kind 1), the dead boss (+0x98, kind 2) and the clear (+0xc8, kind 13).
- `trap_mission_failed` (FUN_1403a3800) plays the record's +0x18 sound, sets +0x120 to 2 and starts that overlay with FUN_1403fb000(+0xf8, +0x10, 0), which makes it the current event (T644 listed it as the one maker the rewrite did not read).

## Changes

- `test_room::boss::Mission::fail_event`, read from the kind-3 sub-record; `MissionCall::Failed` starts it. It steps, sets the camera and fade, counts for the game speed and as the current event like the other overlays; the `mission_start` log says whether a mission has one.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --locked` | PASS |
| Hayner rematch lost on time (calls `trap_mission_failed` at its end) | see the round-2 run note below |

## Uncertainty

- [U] FUN_1403a3800's other work (the pause entry 8 / 5, FUN_1403fca70, the game-over branch by mission kind) is not part of this change.

## Verdict

PASS for the trace and the change at build level.
