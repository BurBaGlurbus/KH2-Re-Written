# T1128 — Camera mode 7: Xigbar's scope view (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) and the field camera in the test room only; no gate moves. Prerequisites: T1112 (fighters'
object cameras), T1124 (the field camera's lens). Build identity: local `main` at `00e411eb` plus this change, Rust
1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's
uncommitted edits were in the working tree; this change touches none of their files). Source: the selected Steam
KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the trap bodies `research\enemy-ai-20261016\out\traps-all\traps\
t1_281_*`, `t1_283_*`, `t1_312_*` .. `t1_314_*`; a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g61s1\` .. `g61s6\`, `g61s5_*.txt`: FUN_1401778d0, FUN_1401779c0,
FUN_140177960, FUN_1401779a0, FUN_140164870, FUN_140141ae0 and the vector helpers, DAT_140623a4c, DAT_140623bb4,
DAT_140623a80); T1124's `g191p` (FUN_140165700); the script listing `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\
lst\B_EX140.lst`; the runs `enemy-rc-t1060\runs\scp1` .. `scp7` (`scp7` a build with a temporary switch that keeps
the tour from moving Sora, not kept).

## What was left

#61, the forwarded services no host handles: the scope camera's five calls (1:281, 1:283, 1:312, 1:313, 1:314),
used by Xigbar (B_EX140, B_EX140_LV99) while he snipes. They were reported and dropped, so his sniping played on the
follow camera behind Sora.

## What the game does

- 1:281 `camera_begin_scope` (FUN_1401778d0): ends first person (FUN_140164870), sets the field camera's mode to 7,
  keeps the object and the eye's height above it, sets the zoom to 0.5 and the close-up distance to 10, and clears
  the target's x and y.
- 1:312 / 1:313 set the zoom and the close-up distance; 1:314 sets the target (a NaN word becomes 0);
  1:283 `camera_end_scope` (FUN_140177960) returns to mode 0 (or 2 with a lock, FUN_1401656f0) if mode 7 still runs.
- Mode 7's update (FUN_1401779c0): the eye point E is the object's position raised by the height; the close-up
  point C is the target moved the close-up distance toward E; the eye's goal is E × (1 − zoom) + C × zoom
  (FUN_140141ae0), and both the look point and its goal are the target. The ease (FUN_140165700) then springs the eye
  as it does in every mode.
- Xigbar's `scope_start` begins it with height 200 and close-up 150, then each tick sets the target (Sora's body)
  and a zoom that rises toward 0.4.

## Changes

- `player::follow_camera::CameraInput::scope`: mode 7's eye goal and look point. While it is set the look point is
  the target at once and the eye eases to its goal; first person ends.
- `enemy_script::ScopeCall`, `ScriptBrain::scope_calls`: the five calls in order, for the host.
- `boss::ScopeCamera` (on `EnemyGallery`) keeps the mode's state the calls set; `boss::scope_view` is
  FUN_1401779c0 in the room's frame. The mode ends with `camera_end_scope`, or when its object is gone. Logged as
  `scope_camera` (start, end) and `scope_view` (every 30 ticks while it runs).
- `room_simulate`: the follow camera's input takes the view.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Roster B_EX140, acts `scope_start,scope_end_self` (`scp1`) | PASS. Begin (height 200) and close-up 150 at 675, target and zoom each tick, End at 1016 from `scope_end_self` |
| Xigbar's room (eh10 btl 57 map 229, `bossrun`), `scope_start` swept, Sora kept where he stands (`scp7`) | PASS. The view at 600 matches the formula (eye (0.17, 678, −1483) for E (0, 1000, −1900), target (0.5, 85, −714), zoom 0.391); the captures at 600 and 800 look down from Xigbar's ledge at Sora on the floor, his shots in view, Warp Snipe offered |
| The same with the tour moving Sora up to Xigbar (`scp4` .. `scp6`) | The view follows the script's target; while the target stays below the ledge the eye sinks into it (a tour placement, not the fight's) |
| The scope's picture (the reticle, `obj_show_picture` 1:285) | NOT RUN: not part of this change |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Mode 7 holds over a lock-on or a watch that was already running; a lock pressed during it would enter mode 2 in
  the game (FUN_140176910), which is not modelled here.
- Whether FUN_140165700 clips mode 7's eye against the map was not read; it is not clipped here.
- The object's position is read from the room's actor; FUN_1403b5b40 picks +0x70 or +0x670 by a test that was not
  traced.

## Verdict

PASS for the change: Xigbar's sniping is seen through his scope camera.

## Next task

#61: the scope's picture calls (`picture_change` 1:290, `picture_set_pos` 1:315).
