# T1129 — Fighters' pictures: `obj_show_picture` hands back a handle; `picture_change` and `picture_set_pos` (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) and its presentation in the test room only; no gate moves. Prerequisites: the summons'
pictures (`summon_picture`, Peter Pan's limit), T1128 (Xigbar's scope camera). Build identity: local `main` at
`60b51b04` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted edits were in the working tree; this change touches none of their files).
Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the trap bodies `research\enemy-ai-20261016\out\traps-all\traps\
t1_285_*`, `t1_290_*`, `t1_315_*`; a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g61p1\`: FUN_1401679b0, FUN_1402ec550); the script listing
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\B_EX140.lst`; the run `enemy-rc-t1060\runs\pic1` (a build with
T1128's temporary switch that keeps the tour from moving Sora, not kept).

## What was left

#61, the forwarded services no host handles: `picture_change` (1:290) and `picture_set_pos` (1:315), and a
fighter's `obj_show_picture` (1:285), which only a summon's host drew. The show handed the script 0, so the other
two had nothing to name.

## What the game does

- 1:285 starts a scene of the object's 2LD as a layout task and returns the task's handle (FUN_1404ad240).
- 1:290 (FUN_1402ec550) sets the task's scene (+0xe0, +0xec), restarts it (FUN_140166e20) and clears the scene after
  it (+0xe4 = −1).
- 1:315 (FUN_1401679b0) cuts the two floats to integers and moves the task there (FUN_140195020).
- Xigbar shows scene 0 of his 2LD (the scope's rings) when his scope starts, moves it each tick by a sway, and
  changes it to scenes 1, 2 and 3 as he aims, fires and ends.

## Changes

- `enemy::traps::service`: 1:285 returns a handle of its own (`PICTURE_HANDLES`, 16 apart, in order) and gives the
  host the object, the scene and the handle; 1:290 and 1:315 hand their handle and words on.
- `enemy_script::PictureCall`, `ScriptBrain::picture_calls`: the three calls in order.
- `summon_picture`: each playing scene keeps its handle and position; `Call::Change` restarts it on the new scene
  with none after, `Call::Pos` moves it. A fighter's calls come through `EnemyGallery::pictures` (`boss`, which
  finds the object's model from its objentry); a summon's as before, now with the handle.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Xigbar's room (eh10 btl 57 map 229), `scope_start` swept, Sora kept where he stands (`pic1`) | PASS. B_EX140's scene 0 starts at 566 with the scope; it changes to 2 at 686, 1 at 712, 2 at 876, each found by its handle; a second scope shows a new handle at 1196. The captures at 600 and 800 show the three purple rings over Sora |
| A summon's picture (Peter Pan's limit) with the new handle | NOT RUN: the change keeps its path; not run again |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The position is taken in the 2LD's own units, as the draw's offset; FUN_140195020 was not read.
- A handle a script holds after its task has finished names nothing here; in the game the task may outlive its
  scene's end.

## Verdict

PASS for the change: Xigbar's scope shows, moves and changes its rings.

## Next task

#61: the stub list's next entries (`player_capture_form` 1:242/243/355, `obj_scatter_prize_tr`).
