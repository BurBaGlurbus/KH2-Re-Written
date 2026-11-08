# T490 — Minigames: the shared base, the Ruins escape, the final ride, 100 Acre Wood, KH2's own board

Owner Claude, 2026-11-07..08, requested by burba in the project thread (issues #170, #171, #172, #173). Gate: development in the test room; no final gate is inferred.
Prerequisites: T211 (reaction command), T317-T322 (missions and boss fights), T330 (place bodies). Build identity: local `main` from `756ce20` to this record, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on read-only project copies (no MCP).

Commit labels: the first commits say T450/T451/T452 (`756ce20`, `a0dd726`, `781c497`, `688a051`, `37e5816`); other threads used those numbers for their own records, so this record carries all of this work under T490.

Private evidence (outside the checkout): `research\minigames-20261107\` — `out\` (base, actions, area load, mission context decompiles, `ard_missions.txt`), `carpet\carpet-escape-spec.md`, `sidecar\sidecar-spec.md`, `pooh\pooh-spec.md`, `skateboard\skateboard-spec.md`, each with its decompiles and data dumps. Runs under `%USERPROFILE%\kh2-issues-out\minigames\` (`r2-al14`, `r3-eh22`, `r14-tt03`, `r15-tt03`). Room configs `.local\test-room\minigame-{al14,eh22,po06,po07,po08,tt03}.json`.

## What the executable does

- **Starting a minigame.** The area load `FUN_1403a3fd0` ends with `FUN_1403fc530(mission)`. The mission number is the one the area's battle program registers with ARD op 0x15 (`FUN_1403a3fa0` → `FUN_1403a2c30` keeps it at the mission context's +0). The switch starts:
  - `MGOarashi` for 3, 0x3a and 0xff (po06).
  - `MGHachimitsu` for 4, 0x3b and 0x100 (po07).
  - `MGJump` for 5, 0x3c, 0x101 and 0x15d (po08).
  - `MG_ALEscape` for 0xe2 and 0x16f (al14).
  - `MG_EHSidecar` for 0x10f and 0x136 (eh22).
  - The Light Cycle for 0x32..0x34 and the world map for 0xc; neither is a `Ti::MiniGame`.

  The start argument is 0 for the `MS?00` mission, 1 for the story `MS?01` and 2 for the `_FREE` replay.
- **The `Ti::MiniGame` base** (`FUN_140549390`) does the following:
  - It reads `minigame/%s.bar`.
  - It keeps one game at a time in `DAT_142b59840`, with a kind at +0x4c (0, 1, 2, 4, 5; 6 when none runs).
  - It makes a slot table (0x800, 0x800 or 0xa0 records) and registers the game's tasks.
- **The Ruins escape and the final ride share one course.** Both read an `MPOP` section list and a `TIAFPBIN` node tree. Nodes are evaluated by `FUN_140558710` and looked up by `FUN_1405585e0`, on the row-vector helpers `FUN_14013f900` / `FUN_14013f850`. Hunny Slider reads the same `MPOP` through the same walker, `FUN_14055c3e0`.
  - The escape advances 0.5 frame a tick. The stick is scaled by 25 with 0.8 inertia, and Sora is clamped to the view box. The escape raises signal 0x15 every second tick past its last frame.
  - The ride follows the rail sections the `eh22_path_*` natives (5:28..5:32) start.
- **KH2's board.**
  - It has four physics modes: ride 0x30, air 0x31, grind 0x33 and hop onto a rail 0x3d.
  - The board script's natives are 6:32/33/34/39/41/48 and 1:302.
  - The board offers Hop On (command 327) through its REACTION shape. `FUN_1403b6a10` refuses a command to the player class whose bit the command's flags carry. Hop On's flags 0xb313 leave it to Sora (class 1, objentry +7) and Roxas (0xe).

## Changes

- **`source/game/minigame`** (new crate):
  - The starter, the base, and `data_entries`.
  - `course` (MPOP/TIAFPBIN reader, node evaluation, the exe's matrix helpers).
  - `agrabah::escape` (`MG_ALEscape`) and `agrabah::carpet` (the field carpet actions).
  - `sidecar::ride` and `sidecar::vehicle` (`MG_EHSidecar`, the Laser/Drain/Megalaser rules).
  - `pooh` (the three games' readers, mission timers and counters, the scripts' clear and fail, prize points, the FREE record rule).
  - 53 tests, all on synthetic bytes. Example `course_run` reads both installed course files and runs them.
- **`player::skateboard`:** the board's modes and natives. The rider's ground is the host's body move (`Ground::settle`). 9 tests.
- **`test_room::minigame_room`:**
  - When an area becomes current with a minigame mission, the room loads the BAR and starts the game.
  - The escape drives Sora and the camera, and its 0x15 goes to the area's entries and to the mission script.
  - The ride takes the view, gives the scripts its sections (`event_path`) and follows each script's `eh22_path_*` walker.
  - The 100 Acre Wood games start their base only.
  - Autoplay keeps the camp shut while a course drives Sora.
  - An area with a minigame mission may have no player spawn.
- **`test_room::skateboard_room`:**
  - The F_TT010 boards are found, drawn and offered (Hop On).
  - Taking the offer mounts Sora. The rider moves him through the map solver, with the board's capture motions.
  - Triangle stands in for Get Off. `KH2RW_BOARD_TOUR=1` runs an unattended tour.
- **Examples in `data`:** `ard_missions` (every area's missions) and `file_dump` (installed files to a private folder outside the checkout).

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p minigame` | PASS, 53 tests |
| `cargo test -p player skateboard` | PASS, 9 tests |
| `cargo fmt --all --check`, `cargo clippy -p main -p player -p minigame --all-targets --locked -- -D warnings` | PASS on a copy of HEAD plus these changes. The shared folder's own tree failed clippy at the time on other threads' code (`crowd.rs`, `drive_fx.rs` `is_multiple_of`; earlier `radar.rs`); those lines were patched in the copy only. |
| `course_run` on the installed files | al_14: 5 sections, 32 nodes, end signal at tick 6701. eh_22: 5 sections of 600/900/600/300/300 ticks. |
| al14 in the room (`r2-al14`) | PASS. The escape starts (mission 226 AL14_MS202) and plays sections 1-4 at ticks 282, 4302, 5762 and 6362, then signals 0x15 at 6702. |
| eh22 in the room, `--boss-fight` (`r3-eh22`) | PARTIAL. The ride starts (mission 271 EH22_MS111) and the dragon B_EX330 runs, but nothing called `eh22_path_*` in 2400 ticks, so the rail held its first section. |
| tt03 board tour (`r14`, `r15`) | PASS: Hop On shown and taken at tick 61, then push, roll, lean, ollie (signal 0x8c), the 87-tick arc, landing, and Get Off at 420; the board is drawn and carried; walls and stairs hold. |
| `cargo build --release --features skate3` | Recorded in the closing comments. |

## Uncertainty

- **What runs the ride's rail:** possibly an object the room skips (B_EX270_SIDECAR, P_EX100_SIDECAR) rather than the dragon. Not traced.
- **The escape's clear:** what the mission script does with 0x15, and the obstacles, are not traced.
- **Unrecovered:** the escape's hits, the carpet in the field (Sora as P_EX100_AL_CARPET), and `al_ca.2ld`.
- **The board:**
  - Its riding range bit and the ollie's take-off frame are stand-ins.
  - Grind needs the rider's rail path (+0xddc), whose writer is unknown.
  - The riding command menu (tricks, Get Off) is not drawn.
- **The 100 Acre Wood games:** their objects (Pooh, Piglet, pods, gophers, balloons) and the `ACTION_PO_*` bodies are not translated, so none is playable yet.
- **Coverage ledger:** `docs/progress/coverage.json` is unchanged. No function here has a qualified acceptance record or a controlled comparison yet.

## Verdict

PARTIAL. The escape plays start to end in the room, and the board can be mounted, ridden, jumped and dismounted. The ride, the clears, grind, tricks, the field carpet and the Pooh games remain open.

## Next

Find who calls `eh22_path_*` and run those objects. Trace the escape mission's clear. Draw the riding menu and its tricks, then trace the rail path for Grind. Translate the 100 Acre Wood objects.
