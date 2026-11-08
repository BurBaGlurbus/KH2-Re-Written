# T490 — Minigames: the shared base, the Ruins escape, the final ride, 100 Acre Wood, KH2's own board

Owner Claude, 2026-11-07..08 (continued 2026-11-08), requested by burba in the project thread (issues #170, #171, #172, #173). Gate: development in the test room; no final gate is inferred.
Prerequisites: T211 (reaction command), T317-T322 (missions and boss fights), T330 (place bodies). Build identity: local `main` from `756ce20` to this record, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on read-only project copies (no MCP).

Commit labels: the first commits say T450/T451/T452 (`756ce20`, `a0dd726`, `781c497`, `688a051`, `37e5816`); other threads used those numbers for their own records, so this record carries all of this work under T490.

Private evidence (outside the checkout): `research\minigames-20261107\` — `out\` (base, actions, area load, mission context decompiles, `ard_missions.txt`), `carpet\carpet-escape-spec.md`, `sidecar\sidecar-spec.md`, `pooh\pooh-spec.md`, `skateboard\skateboard-spec.md`, each with its decompiles and data dumps. Runs under `%USERPROFILE%\kh2-issues-out\minigames\` (`r2-al14`, `r3-eh22`, `r4-eh22`, `r14-tt03`..`r16-tt03`, `r1-tt04`, `r1-al00`). Room configs `.local\test-room\minigame-{al00,al14,eh22,po06,po07,po08,tt03,tt04}.json`.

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
  - The riding menu (`FUN_1404064d0`) shows the mode's three commands.
  - Rails are spawn points of kind 10: their zone keeps the point's id as the player's rail (`FUN_1403fe320` case 9, +0xddc), and the rider's route is that point's walk path (`FUN_1403b9de0`).
- **The field carpet.** Sora rides it as the carpet body P_EX100_AL_CARPET (0x4ff), in `ACTION_CARPET` (state 10).

## Changes

- **`source/game/minigame`** (new crate):
  - The starter, the base, and `data_entries`.
  - `course` (MPOP/TIAFPBIN reader, node evaluation, the exe's matrix helpers).
  - `agrabah::escape` (`MG_ALEscape`) and `agrabah::carpet` (the field carpet actions).
  - `sidecar::ride` and `sidecar::vehicle` (`MG_EHSidecar`, the Laser/Drain/Megalaser rules).
  - `pooh` (the three games' readers, mission timers and counters, the scripts' clear and fail, prize points, the FREE record rule).
  - `pooh::objects` (each game's objects and the player's actions: Balloon Bounce's trampoline, bounce, Tigger and Roo, balloons, MPZ8 prizes, MSQ2 waves and camera; Hunny Slider's lanes, Pooh and the gopher; A Blustery Rescue's walk, its Grab / Rescue / tornado commands, Piglet and Pooh).
  - 73 tests, all on synthetic bytes. Example `course_run` reads both installed course files and runs them.
- **`player::skateboard`:** the board's modes and natives. The rider's ground is the host's body move (`Ground::settle`). 9 tests.
- **`test_room::minigame_room`:**
  - When an area becomes current with a minigame mission, the room loads the BAR and starts the game.
  - The escape drives Sora and the camera, and its 0x15 goes to the area's entries and to the mission script.
  - The ride takes the view, gives the scripts its sections (`event_path`) and follows each script's `eh22_path_*` walker.
  - The ride's deck: the command menu shows Laser, Drain and Attack (sheet mode 0xb). The vehicle's rules give cooldowns and the 3-shot volley; each Laser shot (ATKP 1342, radius 150) flies and homes, and joins the attack volumes (`enemy_battle_hits`).
  - The escape's carpet (AL14_CARPET) is drawn at its course node.
  - The 100 Acre Wood games start their base only.
  - Autoplay keeps the camp shut while a course drives Sora.
  - An area with a minigame mission may have no player spawn.
- **`test_room::skateboard_room`:**
  - The F_TT010 boards are found, drawn in their stand pose, and offered (Hop On); a ridden board is carried under Sora's feet.
  - Taking the offer mounts Sora. The rider moves him through the map solver, with the board's capture motions.
  - The riding menu runs the board script's cases: Jump, Get Off, and the tricks with their motions and points; held tricks score while their motion lasts; Spin and Air Walk hop (`Rider::jump_direct`). Triangle is also Get Off.
  - The score signals (0x8c points, 0x97 combo end) go to every script.
  - Kind-10 zones name the rail (`area::Request::Rail`). Grind (523) is offered on the manager's record 1 and runs `skateboard_ride_edge`.
  - `KH2RW_BOARD_TOUR=1` runs an unattended tour.
- **`test_room::carpet_room`:** the field carpet (N_AL010_BTL) is drawn under Sora. While Sora wears P_EX100_AL_CARPET, `agrabah::carpet` drives him: the ride, the boost after aligned running, and the jump, all through the map solver. Its numbers are the body's PRTY record and 03system `sstm`. `KH2RW_CARPET_TOUR=1` runs it.
- **Examples in `data`:** `ard_missions` (every area's missions) and `file_dump` (installed files to a private folder outside the checkout).

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p minigame` | PASS, 53 tests |
| `cargo test -p player skateboard` | PASS, 9 tests |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS on a copy of HEAD at `9e380da` (earlier runs on intermediate HEADs needed other threads' lints patched in the copy only). |
| `course_run` on the installed files | al_14: 5 sections, 32 nodes, end signal at tick 6701. eh_22: 5 sections of 600/900/600/300/300 ticks. |
| al14 in the room (`r2-al14`) | PASS. The escape starts (mission 226 AL14_MS202) and plays sections 1-4 at ticks 282, 4302, 5762 and 6362, then signals 0x15 at 6702. |
| eh22 in the room, `--boss-fight` (`r3-eh22`) | PARTIAL. The ride starts (mission 271 EH22_MS111) and the dragon B_EX330 runs, but nothing called `eh22_path_*` in 2400 ticks, so the rail held its first section. |
| eh22, 6000 ticks (`r4-eh22`) | The dragon calls no `eh22_path_*` native. It is taken to wait for the Sidecar objects the room does not run (B_EX270_SIDECAR type 9, P_EX100_SIDECAR, P_EH000_SIDECAR) [I]. |
| tt03 board tour (`r14`, `r15`, `r16`) | PASS: Hop On shown and taken at tick 61, then push, roll, lean, ollie (signal 0x8c), the 87-tick arc, landing, and Get Off at 420. The board is drawn and carried; walls and stairs hold. The riding menu reads Jump / Get Off / Heelflip; Heelflip scores 10 and Method Grab 50. Hop On is refused to the Roxas-days place body (class 0x1b), as the exe refuses it. |
| tt04 grind tour (`r1-tt04`, map 234, battle 76) | PASS: the Sandlot bench's zone names rail 2664. Grind is offered (record 1, priority 203) and taken at tick 92: hop, grind from 96 (20 points), jump off at 108, land at 198. |
| al00 carpet tour (`r1-al00`) | PASS for the ride: tuning read from the install (walk 12, boost 80, inertia 0.9, drag 0.95), boost after 60 aligned ticks (tick 180), and a jump at 300 that lands at 351. The carpet object is not drawn, and the boost motion (2) is not in the body's set. |
| al14 past the end (`r3-al14`, `r4-al14`) | PASS: the mission's script takes 0x15 and calls `Complete(-1)` (`mission_dead_boss`, clear sound 44). The carpet is drawn under Sora along the course. |
| tt03 holds (`r17-tt03`) | PASS: Method Grab scores 50, then +20 twelve frames later. |
| al00 carpet model (`r2-al00`) | PASS: N_AL010_BTL is drawn under Sora. |
| eh22 ride deck (`r5`..`r12-eh22`, `KH2RW_RIDE_TOUR=1`) | PARTIAL. Laser volleys fire (3 shots, 8 frames apart, every 40 ticks) and the shots fly. The room has one actor for B_EX330 (its controller, at the origin) and no made object with HIT spheres to home on or hit, so no hit lands and the rail does not move. The dragon's rail acts (`broken_tail`, `broken_rcannon`, ...) start when its sheet pools empty (sheet_hp(1) == 0, ...). |
| `tools\Build-Launcher.ps1 -Skate3` (release, Skate 3 on) | PASS in the shared folder. |

## Uncertainty

- **What runs the ride's rail:** the dragon's acts `broken_*` (B_EX330 script words 463.., acts at 5141, 5197, 7376, ...) play the rail sections when a part's sheet pool reaches 0. The room does not yet make the dragon's parts hit targets, so the vehicle's shots cannot empty them. The shots' homing target is a stand-in [I].
- **The escape's clear:** what the mission script does with 0x15, and the obstacles, are not traced.
- **Unrecovered:** the escape's hits, the carpet object beside the riding body, CARPETBLOW, getting off the carpet, and `al_ca.2ld`.
- **The board:**
  - Its riding range bit and the ollie's take-off frame are stand-ins.
  - The walk path's header bytes (id, flags) are read from the route reader's fields [I].
  - Trick holds (Method Grab +20 every 12 frames, Handstand +5 every 6) and Spin's jump are not run.
- **The 100 Acre Wood games:** their objects and actions are translated (`pooh::objects`). The room does not run them yet: it would replace Sora's physics with the bounce mode, offer the games' reaction commands, spawn the waves from the ARD groups through MGIF, and draw balloons, Tigger, Roo and the trampoline. None is playable in the room.
- **Coverage ledger:** `docs/progress/coverage.json` is unchanged. No function here has a qualified acceptance record or a controlled comparison yet.

## Verdict

PARTIAL. In the room, the escape plays to its mission clear; KH2's board mounts, rides, jumps, does tricks (held ones included), grinds and gets off; and the field carpet rides, drawn. Still open: the ride's rail (the dragon's parts as targets) and the Pooh games in the room.

## Next

Make the dragon's parts hit targets so the vehicle's shots empty their pools and the rail acts run. Wire `pooh::objects` into po06–po08, Balloon Bounce first.
