# T1112 — Bosses play the object cameras their scripts start (#156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) in the test room only; no gameplay gate moves. Prerequisites: T722 (summons play their
object cameras), the enemy script VM's camera services (1:157 / 1:164 recorded as `CameraStart`). Build identity:
local `main` at `4fde707b` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder
outside the checkout (another thread's uncommitted made-cutscene and player edits were in the working tree; this
change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was
only read.

Private evidence (outside the checkout): the script listings `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\` (a
reach pass over every listing for the acts that lead to 1:157 / 1:164); the runs `enemy-rc-t1060\runs\xigC1`, `xigC2`
(no camera reached), `camR1` (roster, none reached), `camX1` and `camX2` with its captures.

## What was left

#156: "a boss's object camera is recorded but not played; only summons play theirs". The VM queued each
`obj_camera_start` / `obj_camera_start_global` as a `CameraStart` on the fighter's brain, and nothing read the queue.

## What the game does (from T722's trace)

FUN_1403db2f0 makes the event `name` of the object's archive (`obj/<model>.a.us`, type 22) the current camera, based
on the object the call names (FUN_1403ad270), or with no base for the global form. A new one ends the one before
(FUN_1403ad2d0). Summons' cameras already play this way (`object_camera::Running`).

## Changes

- `boss::fighter_camera`, called from `mission_tick` under the mission's own overlays:
  - takes each fighter's queued camera starts;
  - finds the entry's model and reads its archive's events once (`EnemyGallery::camera_events`);
  - starts the named event on its base (Sora, or the object the script named, from the fighter's world) and plays
    it at event speed, the base following its object;
  - a newer start replaces the running one; the view goes back to the field camera when it ends.
  - Logged as `fighter_camera` / `fighter_camera_end`.
- `object_camera::ArchiveEvents`: a name for the archive's event list.

## Which fights start one

A reach pass over the listings: 79 scripts call 1:157 / 1:164. Most are in reaction-command, finisher or death acts
(B_EX100 `rc_thorn_*`, B_EX150 `atk_final`, B_EX170_LAST `dead`, `atk_crowd_laser`); several are in trigger 11.
Xigbar's (B_EX140) are in `scope_start` and `scope_end_*`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Xigbar (eh10 btl 57 map 229), bosses on, plain sweep (`xigC1`, `xigC2`) | NOT RUN in effect: `scope_start` never came, so no camera was started |
| Roster of B_EX240, B_HE110, B_AL020 with the reaction button mashed (`camR1`) | NOT RUN in effect: none reached its camera |
| Xigbar with `KH2RW_TOUR_ACT_SWEEP=600 KH2RW_TOUR_ACTS=scope_start` (`camX1`, 1,800 ticks) | PASS. Each `scope_start` starts camera "00" (global, no base) the tick after his warp motion, then "10" based on him at his sniping place when motion 206 starts; "10" ends 29 ticks later and the scope camera takes over. Three times, at 306/535/564, 911/1140/1169, 1511/1740/1769 |
| The same with captures (`camX2`) | PASS. At 320 the view is camera "00", a fixed view across the arena past Sora (the field camera at 250 is behind Sora facing Xigbar); at 600 the scope view |
| Final Xemnas's object camera (tag 2) | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Whether camera "00"'s framing matches the installed game was not compared.
- Only one object camera plays at a time, across all fighters, as the original keeps one current camera; how it
  shares the screen with the mission's overlays is taken as "the overlay wins".
- The event's tags go through `object_camera::Running` as the summons' do; Final Xemnas's tag-2 camera was not run.

## Verdict

PASS for the change: a boss's scripted object camera plays, shown on Xigbar's scope act.

## Next task

#156: Final Xemnas's object camera in his fight, and the F_* gimmicks.
