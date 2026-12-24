# T438 — The Gummi flight's rail, camera and stage map

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba in the project thread ("yes start on 142"). Issue #142, the flight's first playable piece. Gate: development of the Gummi flight; no final gate is inferred.
Prerequisites: T370-T379 (the Gummi menus, result panel, save write, stage reader). Build identity: branch `issue-142-flight` from local `main` at `53fb83e` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `research\issues-20261106\out\g142a` to `g142i` (FUN_1401e8a30, FUN_1401e8790, FUN_1401e8610, FUN_1401e8c80, FUN_1401e2c40 and its disassembly, FUN_1401e2580, FUN_1401e94a0, FUN_1401ee3f0, the vector helpers, the constants), `research\issues-20261102\gummi142\fly1\stage`; runs `f1` to `f8` under `%USERPROFILE%\kh2-issues-out\g142f\`.

## What the executable does

- **Rail (FUN_1401e8a30):** while the stage plays (state 2), its progress (+0x14) grows by the frame time, 1.0 at 60 Hz.
  - The rail spacing (DAT_140aea110) is set at start-up to 1.0 × 2.0, so a point is one 30 Hz frame of the original.
  - Between two points FUN_1401e8790 lerps the position and the distance, and slerps the rotation. Each rotation is the point's X, Y, Z angles, wrapped, as an X-then-Y-then-Z matrix (FUN_1401aae60).
  - Progress at the last point ends the rail (state 5). The goal (FUN_1401e8c80) is 180 units, or 90 points, before the end.
- **Camera (FUN_1401e2c40, initial values FUN_1401e2580):**
  - It starts 240 units behind, with no turn. The view is 90° across 640 units.
  - Its frame is the rail's matrix turned about its own Y axis by the field's turn (FUN_1401aad20 is a Y rotation; field modes 1 to 3 turn the view −90°, 180° and 90°). Up is the frame's −Y, the look-at point is the rail point, and the eye is 240 back along the frame's Z.
  - The turn springs toward its mode's angle. The distance springs toward 240 (200 in mode 2), by 0.05 a frame at 60 Hz.
  - In mode 0 the eye is pulled toward a point on the rail's own path: 140 units back along the rail, then 100 further back along the chord to the rail point. The pull is taken again only on every other frame at 60 Hz (+0xc toggles; the disassembly adds the new difference × 0 between).
- **Stage map:** the stage file names it (`gumibattle/gm00.map` for route 1). It is an ordinary map BAR (MAP, SK0, BOB entries). Its 2D layer lies over the 3D view.

## Changes

- `gummi::rail` (new): `Rail` (`at`, `at_goal`, `position_at_distance`) and `Camera::update` (mode 0, ship alive) as above, with unit tests on generated rails.
- `gummi_flight` (new part, `kh2fm gummi <Steam-root> <manifest> --route --level [--ex] [--wm <arg>]... [--autoplay <dir> [--captures ...]]`):
  - loads the stage file and its map;
  - draws the map with the field's room renderer;
  - moves the stage along the rail at the game's pace, with the flight camera;
  - at the goal, hands back to the world map with `--gummi-result`.
- World map: Fly in mission select starts the flight. It hands over the map's own arguments and a save placed at the route's map entrance (FUN_140153160: world 0xf, area 0, entrance 13 + route − 1). `--gummi-result` opens the result panel when the map opens again. `KH2RW_GUMMI_RESULT` still gives fixed numbers without a flight.
- `data/examples/bar_list.rs`: a research tool that lists an installed file's BAR entries.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` | PASS (32 test binaries, none failed) |
| Unit tests: rail stepping and goal, rotation slerp, camera 240 behind on a straight rail, distance lookup | PASS |
| Route 1 Level 1, release (`f1`) | PASS: `gm00a.gbx`, map `gm00.map`, 4,499 points; the goal at progress 8,816 (tick 8,817, about 2.5 minutes at 60 Hz) |
| The same with the 3D camera fixed (`f8`) | PASS: the nebula sky and asteroid surfaces draw at ticks 60, 900 and 1,800. Earlier runs drew nothing: the camera had no `Camera3d` and the 2D layer cleared it |
| The world map's Fly → flight → result panel round trip | NOT RUN: unattended runs don't hand over between parts |
| Against the installed game | NOT RUN: the camera's look is judged by eye only |

## Uncertainty

- The stage map is drawn with the field conversion (y and z negated) and no world matrix of its own. That the rail and map line up comes from comparing their bounds and the captures [I].
- The field's turn (modes 1 to 3, set by the stage's events) isn't driven yet; the camera stays in mode 0.
- Not built: the ship and its controls, shooting, enemies and the stage's script tables, the HUD, the goal event, map objects (BOB) and effects, sounds and music. The result's numbers are all 0.
- The flight's glow is off [U].

## Verdict

PASS for the rail, the camera and the stage map, as far as checked; the round trip is NOT RUN.

## Next

#142: the ship (FUN_1401fd150's object, `playerparam.bin`) moving in the field plane, then shooting.
