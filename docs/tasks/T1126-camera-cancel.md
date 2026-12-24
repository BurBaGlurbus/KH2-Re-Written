# T1126 — `camera_cancel` ends a fighter's script camera (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) and the field camera in the test room only; no gate moves. Prerequisites: T1112 (fighters'
object cameras, `boss::fighter_camera`), T1114/T1124 (the field camera takes a last view and its lens). Build
identity: local `main` at `42ba4863` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a
target folder outside the checkout (another thread's uncommitted edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the trap body `research\enemy-ai-20261016\out\traps-all\traps\t1_223_*`;
the stub list from `tools/enemy_service_gaps.py` over `research\enemy-ai-20261016\survey-01.json`; the script
listings `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\` (B_EX140, B_EX150); the roster runs
`enemy-rc-t1060\runs\ccl1` .. `ccl4`.

## What was left

#61, the forwarded services no host handles. The longest entry was `camera_cancel` (1:223), called by 18 scripts:
the request was reported and nothing listened, so a fighter's object camera kept playing to its own end.

## What the game does

- 1:223 (FUN_140430be0) ends the running camera event when one runs, and with a nonzero argument sets the flag
  (DAT_140b64fa0) that makes the field camera start from the event's last view (FUN_140177f20(1)), as an event's
  op 0x31 does. With 0 the field camera goes on from where it was.
- Callers include Xigbar (B_EX140: the scope's end, his sudden walk; argument 0), Luxord (B_EX150: his final attack's
  continuation and death; argument 1), B_MU100, F_TR060 and N_EX760_BTL.

## Changes

- `enemy::traps::service`: 1:223 ends the script world's camera event (what `event_is_exec` reports) and goes on
  with the forwarded request.
- `enemy_script::ScriptBrain::camera_cancels`: each request's argument, for the host.
- `boss::fighter_camera`: a request ends the fighter camera that plays. With a nonzero argument its last view
  (`EnemyGallery::fighter_view`) is handed to the field camera through `EnemyGallery::camera_hand_over`. Logged as
  `fighter_camera_cancel`.
- `room_simulate`: the field camera takes a handed-over view as it takes a limit's last view (eye, look point, field
  of view, roll); `limit_camera_hand_over` gains `cancel`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Roster B_EX140 (Xigbar), `KH2RW_TOUR_SLOT=1500`, acts `scope_start,scope_end_player,scope_end_self` every 300 ticks (`ccl4`) | PASS. `scope_end_self` starts camera "20" at 712; the script's `camera_cancel(0)` ends it at 794 (`fighter_camera_cancel`, keep false, nothing handed over). `scope_end_player` starts it again at 1012 (yaw −2.29); cancelled at 1134. The 720-tick slot (`ccl3`) ended before the cancel |
| A cancel with a nonzero argument (Luxord, `atk_final_continue`, `ccl1`) | NOT RUN in effect: camera "10" starts at 411, but the path to the cancel (after a capture) was not reached in the slot |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The kept view is the fighter camera's last computed view; the game keeps the event camera's own words, which may
  differ by a frame.
- Only fighters' object cameras (the gallery's) are ended; a script-only object's camera is not covered.

## Verdict

PASS for the change: a script's `camera_cancel` ends its object camera; the hand-over with a nonzero argument is
built but not seen in a run.

## Next task

#61: the next stubs on the list (`obj_set_bg_collision_type`, 7 scripts; `obj_action_lightcycle`, 4).
