# T1115 — An event camera's collision mode 1 also stops at the actors' camera spheres (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the test room's event cameras (limits, mission overlays); no gate moves. Prerequisites: T721,
T1114. Build identity: local `main` at `bde1690e` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release
build in a target folder outside the checkout (another thread's uncommitted edits were in the working tree; this
change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was
only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g191j\`, `g191k\`, `g191l\`: FUN_1402d37b0, FUN_1401780d0, FUN_140164940); a
census of the 28 extracted limit camera events (`%USERPROFILE%\kh2-limits\limt\*.evt`, ops 0x46 and 0x31); the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\mulH3` and `trH1`.

## What T721 left

"0x46's mode byte: ... both modes collide alike."

## What the game does

- Op 0x46 (`SeqCameraCollision`, FUN_1402d34a0, run as the event loads) sets DAT_140b64fa2 and stores mode 0 or 1 in
  DAT_140b64fa3. Any other value leaves the mode as it was.
- The event camera's frame (FUN_1402d37b0) hands both to FUN_1401780d0, with the view.
- When DAT_140b64fa2 is set, FUN_1401780d0 clips the eye with FUN_140164940 (from the look point), passing the mode
  as the fourth argument.
- In FUN_140164940, a fourth argument of 1 first cuts the segment at the actors' camera-collision spheres
  (FUN_140167c20 gathers them, FUN_140167a50 cuts). It then casts against the map, as mode 0 does.
- **Census of the limit events:**
  - 6 of the 28 use mode 1: Aladdin's "10", Auron's "00" and "10", Mulan's "20", Tron's "00" and "10";
  - the others with op 0x46 use mode 0;
  - Aladdin's "12" and both of Trinity's "10" events have no op 0x46.
  - Only 16 of the 28 have op 0x31. T1114's record is corrected.

## Changes

- `boss::Overlay` reads the mode of its op 0x46: the last record of mode 0 or 1.
- `boss::OverlayView::spheres` is set when the event collides and the mode is 1.
- `room_camera::camera_control`: such a view's eye is clipped with `follow_camera::clip_with` and the enemies'
  camera spheres (`enemy_target::camera_spheres`), as the follow camera's clip already does. Before, it used the map
  alone.
- The `limit_camera` log line carries `collision` and `spheres`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Mulan's limit in mu00 (`mulH3`, 1,420 ticks) | PASS. Cameras "00" and "10" log `spheres: false` (mode 0); "00" hands over at its end (T1114) |
| Tron's limit in tr (`limits-area-tr.json`, `KH2RW_AREA_ENEMIES=1`, `trH1`, 1,300 ticks) | PASS for the mode: all 10 `limit_camera` lines log `spheres: true` |
| A mode-1 camera cut at an actor's sphere | NOT RUN. No actor in `trH1` had a camera sphere (the `camera_spheres` count stayed 0) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

The runs' exit code 1 is the autoplay's frame limit: those runs asked for no captures.

## Uncertainty

- The sphere cut was not seen in a run, only built on the follow camera's tested `clip_with`.
- What happens to the hand-over flag (T1114) when a new event starts before the last one ends was not followed.
  FUN_1402cc4b0 ends the current event with FUN_1402cc0b0(0) first, which may keep the old event's view for later.
  The rewrite hands over only from the event that actually ends.

## Verdict

PASS for the change: op 0x46's mode is read, and mode 1 clips the event camera's eye at the actors' camera spheres
as well as the map.

## Next task

#191: Mulan's second weapon slot object (`0062`), and the room's test enemy push.
