# T455 — Twilight Town: the job board, Struggle counts, the Grandstander ball

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba in the project thread (issue #174). Gate: development of the field in the test room; no final gate is inferred.
Prerequisites: T453 (world screens), T454 (mission records). Build identity: local `main` after `3cca7c6` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the
install was only read. Plain Ghidra 12.1.4 headless on read-only project copies (no MCP).

Private evidence (outside the checkout): `research\twilight174-20261107\twilight-spec.md`, its decompiles (`d\a`..`d\f`), the disassembled mission and object scripts, area programs and texts (`w\`).

## What the executable does

- **Job board** (`tt_pt.2ld`, signal 0x62, row 6 of the world menu table): board A in Station Plaza (tt06: Mail Delivery, Cargo Climb, Grandstander), board B elsewhere (Poster Duty, Bumble-Buster, Junk
  Sweep). Yes answers 60..62 or 63..65 (FUN_1402f6590), raised when the screen closes.
- **Struggle**: each side starts with 100 orbs (max 200) on a 60-second timer. The mission script (`ms_struggle`, `tt04_ms0N`) wins on a full count (123, argument 0) or on time-up when ahead (74), and
  loses on 90 or a tie. The rematches count wins and losses with `struggle_increment` (4:42, FUN_140406bf0): `u8[3][3]` at save+0x3fc4 by opponent and result, capped at 99.
- **Grandstander**: each hit on the ball (F_TT020) raises 153 and blows it with `obj_tt_ball_blow` (6:25, FUN_14053e0d0); the landing raises 154 and costs one of five tries.

## Changes

- The job board's two boards on the world-screen template (`visual::world_menu::TT_PT_A`, `TT_PT_B`, `job_board`), in `3cca7c6` with T453.
- `struggle_increment` over the save's counts, in T454's commit with the score natives.
- `enemy::traps::object`: 6:25 `obj_tt_ball_blow` (it was a forwarded stub in `traps::service`): the blow's direction and speed, the rise as a jump arc, motion 3.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt`; `cargo test -p enemy` traps (103) and `-p visual` world screens | PASS |
| `cargo clippy -p enemy` on HEAD with these files | PASS |
| A Struggle match, a job or the job board in a run | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty and what is open

- Which object or event raises 0x62 (the board) and 0x65 (the notebook), and which script turns answers 60..65 into the job programs, are not found [U].
- The Seven Wonders notebook (`tt_my.2ld`, 0x65) is not built: its row groups and text tables are not fully traced.
- The orbs: their drop, pickup and the transfer between the two counts are native prize code, not traced; the counter and timer HUD (`ct_t`, `ti_t`) and the round banner (event op 0x50,
  `sa::COUNTDOWN` / `sa::ROUND_NUMBER`) are not built.
- The ball's own frame (runtime factors at DAT_142ae5760, the wall bounce at 0.8) is stood in for by the jump arc.
- Each job's grade and pay run in its mission script; the mission counters and timers it reads are the host's and are not checked against these jobs.

## Verdict

PARTIAL.

## Next

Find who raises 0x62 / 0x65; the orb transfer; the Struggle HUD and banner; the notebook.
