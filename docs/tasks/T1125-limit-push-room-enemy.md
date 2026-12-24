# T1125 — A limit camera's push moves the room's own enemy too (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the party limits in the test room; no gate moves. Prerequisites: T1105 (a limit camera pushes
the battle actors out of its radius). Build identity: local `main` at `f0568895` plus this change, Rust 1.99.0
Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits
were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build,
validated at each run; the install was only read.

Private evidence (outside the checkout): T1105's trace (FUN_1403dba40, FUN_14040b0c0); the run
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\push1`. No new decompiles.

## What T1105 left

"The room's own test enemy (`game.enemy`'s, outside the gallery) has no body shapes in the push code and is not
pushed."

## What the game does

FUN_1403dba40 walks every object with +0x6c8 bit 4 and moves it out of the limit camera's cylinder by its first body
shape that touches it (T1105). The room's own enemy stands for one such object.

## Changes

- `enemy_battle::tick`: after the battle actors, the room's own enemy (enabled, not gone, not dead) is checked the
  same way: its body shapes as Sora's push uses them (`actor_push::shapes` on `rt.obj_shapes`). The first one
  touching the cylinder moves it out along the ground. Logged as `limit_camera_push` with `"actor":"room"`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched file | PASS |
| `perf-diag` release build | PASS |
| Riku's limit in eh (`limits-area-eh.json`, `KH2RW_GUEST_LIMIT_TOUR=1 KH2RW_TOUR_SORA_HP=999`, `--sandbox`, `push1`) | PASS. Camera "10" starts at 1218 with radius 500, and the room's enemy is moved (240.5, −40.6) out of it that tick. At camera "20" (1495) two Shadows (actors 3 and 4) are pushed as before |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- As for the battle actors, the push moves the enemy at once rather than at its next move, and skips the wall sweep
  as Sora's body push does for it.

## Verdict

PASS for the change: the room's own enemy is pushed out of a limit camera's radius.

## Next task

#191: Mulan's second weapon slot object (Mushu, `N_MU080_PLY`, and its `0062` motions).
