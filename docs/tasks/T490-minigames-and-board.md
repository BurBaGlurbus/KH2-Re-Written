# T490 — Minigames: the shared base, the Ruins escape, the final ride, 100 Acre Wood, KH2's own board

Owner Claude, 2026-11-07..08 (continued 2026-11-08), requested by burba in the project thread (issues #170, #171, #172, #173). Gate: development in the test room; no final gate is inferred.
Prerequisites: T211 (reaction command), T317-T322 (missions and boss fights), T330 (place bodies). Build identity: local `main` from `756ce20` to this record, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on read-only project copies (no MCP).

Commit labels: the first commits say T450/T451/T452 (`756ce20`, `a0dd726`, `781c497`, `688a051`, `37e5816`); other threads used those numbers for their own records, so this record carries all of this work under T490.

Private evidence (outside the checkout): `research\minigames-20261107\` — `out\` (base, actions, area load, mission context decompiles, `ard_missions.txt`), `carpet\carpet-escape-spec.md`, `sidecar\sidecar-spec.md`, `pooh\pooh-spec.md`, `skateboard\skateboard-spec.md`, each with its decompiles and data dumps. Runs under `%USERPROFILE%\kh2-issues-out\minigames\` (`r2-al14`, `r3-eh22`, `r4-eh22`, `r14-tt03`..`r16-tt03`, `r1-tt04`, `r1-al00`, `r1`..`r3-po08`, `r1`..`r8-po07`, `r1`..`r2-po06`, `r13`..`r16-eh22`, with each area's spawn sets in `po06-sets.txt` / `po07-sets.txt`). Room configs `.local\test-room\minigame-{al00,al14,eh22,po06,po07,po08,tt03,tt04}.json`.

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
  - `course::path::node_tangent` (FUN_140558490, the path direction A Blustery Rescue's scroll reads).
  - 74 tests, all on synthetic bytes. Example `course_run` reads both installed course files and runs them, and prints Hunny Slider's frames and the po_06 path.
- **`player::skateboard`:** the board's modes and natives. The rider's ground is the host's body move (`Ground::settle`). 9 tests.
- **`test_room::minigame_room`:**
  - When an area becomes current with a minigame mission, the room loads the BAR and starts the game.
  - The escape drives Sora and the camera, and its 0x15 goes to the area's entries and to the mission script.
  - The ride takes the view, gives the scripts its sections (`event_path`) and follows each script's `eh22_path_*` walker.
  - The ride's deck: the command menu shows Laser, Drain and Attack (sheet mode 0xb). The vehicle's rules give cooldowns and the 3-shot volley; each Laser shot (ATKP 1342, radius 150) flies and homes, and joins the attack volumes (`enemy_battle_hits`).
  - The escape's carpet (AL14_CARPET) is drawn at its course node.
  - The ride's deck rows carry the names from `eh.bar` (Laser, Drain); the shots home on the nearest target shape of the battle actors [I].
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
- **`test_room::pooh_room`** (the 100 Acre Wood games):
  - **Balloon Bounce (po08):** po_08's MCF2, MGIF, MSQ2 and MPZ8 and the mission record are read. The sequencer starts the waves, and the balloons of each named ARD set are made from their MGIF rows and drawn. Sora bounces in the bounce mode, Bounce (565) is offered on the manager's record 1, scores go to the mission's counters, and the mission's rules end the game. `KH2RW_POOH_TOUR=1` takes every Bounce.
  - **Hunny Slider (po07):** the slide steps the MPOP records on the MCF2 speed. At the start and on each record it shows the record's background group and hides groups 0..15 otherwise (FUN_1405462b0).
    - Each frame the TIAF nodes are evaluated at the slide position. The record's node sub 1 is the camera (FUN_140543e00, 60 degrees). Sora, Pooh (0x65e) and the sled (0x661) are placed in sub 2's frame (FUN_140543ca0).
    - They are put onto the floor by the frame's y ray (FUN_140544be0), and kept between the walls that the ±600 rays find (FUN_140544690), with Pooh 70 apart.
  - **Bodies (`6114a307`):** each game dresses Sora in its b_40 player object (PO06/07/08_PLAYER, 0x35b..0x35d, through `drive_room::set_outfit`). The kit takes every motion those sets hold (`drive_room`), so Balloon Bounce's bounce motions (3/4/5, 154..156) and the slide's hit and leans (0x0e, 0x98/0x99) play.
    - The slide plays the lean for Sora's sideways speed (FUN_14054bf10, blend 8).
    - Tigger (0x6a2) and Roo (0x6a3) hop beside Sora from po08's `m_00` set (`HopperState`) and are drawn. `carpet_room::object_model` now poses a model in its first motion slot that holds one (their sets have only slots 3..5).
  - **Later passes (`7dfbdca5`, `4bad4f45`, `01546675`, `07cd001a`):**
    - **A Blustery Rescue, the walk:** FUN_140543480 keeps the vertical (FUN_1401a8e60 copies all four lanes; the translation had zeroed it). MGOarashi's slot 8 (FUN_1405427e0) makes the wish (stick x, stick y, 0), so Sora floats on the stick in the scroll plane. The invented view clamp is gone.
    - **A Blustery Rescue, the drifters:** Piglet drifts on his MGIF row (FUN_14055aa30 / FUN_14055a050). The spots and the blown props drift and bob (`blustery_rescue::BlownProp`, FUN_140559b60).
    - **Hunny Slider:** honey drops, hazards (hit, stun, Pooh knocked off), the gopher with Grab (498), and Save (461), all from the area's sets.
    - **Decoded routines (`712261ae`..`ce7f9b59`):**
      - **The trampoline sheet:** FUN_140546ab0 -> FUN_1402e1110, a 21 x 41 grid on the rope, FUN_1402e1b40's Gaussian row profile, `tram` TIM2.
      - **The prizes:** `common::Prize::step` translates FUN_1404290d0. They are taken via FUN_140429610, score in FREE (FUN_140547ce0), and are drawn from obj/PRIZE_PO.mdlx.
      - **The course-4 drop:** FUN_14054d5b0.
      - **The party:** the 100 Acre Wood keeps a new world's party row (FUN_1403e2e10), and members not in a world's row stay out of the field (`MemberRt::away`).
      - **The reaches:** from the objects' collision records (mdlx type 23).
      - **The move speeds:** FUN_1403a8fa0's request; FUN_1403b89a0 divides the action's step back out.
      - **The Wee tornado's pull:** FUN_14055bdb0.
    - **Animated objects (`5586fae5`):** Tigger, Roo, the slide's Pooh and sled play their motions (each part's mesh rebuilt from `npcs::Anim` frames every tick). These objects keep their motions at their own ids. Balloon Bounce's Pooh stands at his spawn in motion 0.
  - **A Blustery Rescue (po06):** the camera scrolls along po_06's path (FUN_1405422b0: the path-direction speed rule, eye +150, 40 degrees). Pooh (0x61d), Piglet (0x61e), the Wee/Giant spots (0x7ef/0x7f0) and the blown props come from the area's spawn sets and are drawn.
    - Sora's offers follow FUN_14054ae70. Grab (496) takes Pooh's hand and lets the scroll run; Rescue (497) on Piglet sends 0x1f1, and the mission clears. The tornado spots offer Wee/Giant Tornado (578/579) and run the player's tornado modes.
- **Examples in `data`:** `ard_missions` (every area's missions) and `file_dump` (installed files to a private folder outside the checkout).

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p minigame` | PASS, 74 tests |
| fmt, clippy, `cargo test --workspace --locked --no-fail-fast` on a copy of `6114a307` (and the other threads' commits up to it) | PASS: fmt and clippy clean; 1593 passed, 0 failed. |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --workspace --locked --no-fail-fast` on a copy of `1a216101` | PASS: fmt and clippy clean; 1565 tests passed, 0 failed. A first `cargo test --locked`, run while a game run loaded the machine, failed `visual::frame_limit::locked_frames_run_one_tick_each_and_stay_on_real_time` (a real-time pacing test); it passed in the unloaded workspace run. |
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
| po08 Balloon Bounce (`r1`..`r3-po08`, `KH2RW_POOH_TOUR=1`) | PASS. The waves spawn and Bounce is offered and taken; the story mission completes at the 10th bounce. |
| po07 Hunny Slider (`r1`..`r8-po07`) | PASS to the clear. `r1`..`r3` showed only sky, because the record's background group was hidden; `r4` drew the slope; in `r5` Sora was off screen past the stand-in walls.<br>`r6`: walls found at about ±150..±300 and Pooh drawn on the trail.<br>`r8`: records 1-8 in order (ticks 1999, 2210, 3921, 5662, 5843, 6024, 7015), then MissionComplete at 7136 from the last record's clear segment. Sora is not checked by eye on screen (he sits at the wall, just off the frame edge, in `r6`). |
| po06 A Blustery Rescue (`r1`, `r2-po06`) | PASS to the clear. Pooh, Piglet, 11 spots and 113 props were loaded. Grab was taken at 155 and Rescue at 4716, giving MissionComplete; the scroll speeds up on the path's vertical stretches. Sora's vertical move is the stand-in. |
| po06 lift, Piglet, props (`r5`..`r12-po06`) | PASS to the clear: Grab at 154, Rescue at 4601 (`r7`, `r8`, `r12`). Sora and Pooh are seen flying among the props. |
| po07 drops, hazards, gopher, Save (`r12`, `r13-po07`) | `r12`: 10 hits, then MissionFailed at 4868, as MS201's counter runs out. `r13` (the tour dodges): 9 hits, Saves after each, Grab once (it took the next hit), then MissionComplete at 7136. |
| animated objects (`r7`, `r8-po08`, `r14-po07`) | Tigger is seen animated beside Sora and the slide's Pooh in his lean. In po08 the party's Donald stands on the map's trampoline; the room does not hide the party in the minigame [not traced]. |
| trampoline, prizes, drop, party (`r9`..`r16-po08`, `r15`..`r17-po07`, `r13`, `r14-po06`) | Sheet spawned (41 nodes, 256 x 128 `tram`). Prizes: 3 thrown per pop and 12 taken (`r11`); their sprites are not confirmed in a capture. Drop at 5263 (`r15-po07`). No party on the trampoline and no friend gauges (`r16`). Clears unchanged: slide 7136, Rescue 4601. The Wee pull did not come up in a tour. |
| eh22 ride, dragon placement (`r13`..`r20-eh22`) | FAIL. The shots fly toward target shapes 30,000–60,000 units from Sora and end after 90 frames without a hit. The rail stays on its first section.<br>`r18`..`r20` (`KH2RW_RIDE_DEBUG`): the dragon (actor 1) stays at its ARD spawn, the origin, with root translation 0. Its five target shapes (groups 2..6, radius 5000: tail, cannons, wings) are posed by the motion 9,000–76,000 units out. The homing bombs it makes (entry 180) now appear around the camera. |
| po08 bodies, Tigger, Roo (`r4`..`r6-po08`) | PASS for the motions: after the body loads (tick 67), every bounce motion plays (only the 3 asked before it missed). Tigger is seen at the view's edge; Roo is not seen in the two captures. |
| po07 leans (`r9`..`r11-po07`) | PASS: PO07_PLAYER worn at tick 60; Sora is drawn leaning on the sled beside Pooh on the trail (`r11` capture 1). |
| po06 body (`r3`, `r4-po06`) | Worn at tick 14. Sora shows at the screen's edge at tick 1500 (`r4`); the clamp is now 400. The deck still showed "Grab" after the hand was taken [not traced]. |

## Uncertainty

- **What runs the ride's rail:** the dragon's acts `broken_*` (B_EX330 script words 463.., acts at 5141, 5197, 7376, ...) play the rail sections when a part's sheet pool reaches 0. The shots' homing target is a stand-in [I]. The shots never reach the dragon's target shapes:
  - Sora rides at z ≈ +114,000. The dragon's actor stays at the origin, and its target shapes sit 30,000–60,000 units away, at z +67,000..+76,000 (`r13`..`r16-eh22`). That is where the rail ends in the file's own coordinates, before the evaluator's y/z flip.
  - The dragon's script turns its made parts (objects 512..) to yaw π with `obj_set_xyzrot` (8:2). Applying that turn did not move the shapes (`r16-eh22`), so the change was not kept.
  - The scripts' `camera_apply_pos` (1:252, FUN_140430bf0) now answers with the course camera while a course holds the view (`5b4c11f2`). Before that it answered nothing, so the dragon's script put its made objects at the origin. With the fix (`r17-eh22`), the dragon's body actor still stays at the origin, and its target shapes stay where they were.
  - What the script shows (`B_EX330.lst`):
    - `broken_tail` (word 7376) plays section 0, and `next_path` (7170, `eh22_path_move_next`) would start the first section, but nothing in the dragon's script starts `next_path` by name.
    - The dragon's own goal position `W4240` is its spawn point.
    - The vehicle's Laser aims through a searcher of range 500..5000, so in the original the tail must be within about 10,000 of Sora at the start.
    - Here it is about 47,000 away; section 0's end (game z ≈ 57,000) would bring Sora near it.
  - Searched and ruled out as what starts the first section:
    - The mission script `EH22_MS111` (only clear and fail).
    - The area's `evt` program (empty, 56 bytes), and ARD op 0x1d (a party reset).
    - B_EX350 (no script) and the vehicle's script (no path traps).
  - The dragon's init sets `status_set_lockon_ratio(1e8)` and `obj_pattern_reset(obj, 15)`. If the exe picks acts from an object's table itself (the 100-weight `next_path` entry), our enemy crate has no such picker. That exe routine is not traced.
  - The vehicle's Laser shot (B_EX270_SIDECAR words 609..1233) aims at its position + direction × 100000, starts at speed 25, gains 3 per frame after 10 frames, and ends after 90 frames or a hit: about 12,000 of travel.
  - No act picker exists: act table rows hold priorities and handler words, no event opcode starts an act, and only "appear" exists as a name in the exe. No script in the install names `next_path`: not the vehicle, Sora's or Riku's ride bodies, B_EX350, the mission script or the area programs.
  - The only `+0x6c8 |= 0x80` writer (the ride's screen-clamp gate) is the player's constructor FUN_1403a7a40, and no code names objentry 0x88d.
  - The dragon's world placement relative to the rail frame, and what starts the first section, are not traced, so the parts cannot be made hittable yet.
- **The escape's clear:** what the mission script does with 0x15, and the obstacles, are not traced.
- **Unrecovered:** the escape's hits, the carpet object beside the riding body, CARPETBLOW, getting off the carpet, and `al_ca.2ld`.
- **The board:**
  - Its riding range bit and the ollie's take-off frame are stand-ins.
  - The walk path's header bytes (id, flags) are read from the route reader's fields [I].
  - Trick holds (Method Grab +20 every 12 frames, Handstand +5 every 6) and Spin's jump are not run.
- **The 100 Acre Wood games** play in the room, with these gaps:
  - **Balloon Bounce:**
    - (Done in `712261ae`; kept for the record.) The trampoline sheet was not drawn. FUN_140546ab0 draws MGJump +0x114, a grid mesh, through FUN_1402e1110 with the `tram` texture (TIM2, po_08 type 10), placed by DAT_140601900..950: origin (0, -300, 0), box ±1000 × ±20 × ±1000, turned π about y. Sora bounces at that height, above the map's blue sheet, so he looks to stand behind it.
    - Pooh does not bounce in the original: he watches and plays reactions (POOH_CHEER / POOH_SPECIAL), and his set holds only slot 0.
    - The prizes' pickup reach is a stand-in [I]: the descriptor radius + 60, since the player's vt+0x198 test is not traced.
  - **Hunny Slider:**
    - Sora's sideways speed is a stand-in (8 per frame) for the engine's mode-3 movement [I].
    - The walls are cast in the course frame, not in the frame turned to the floor's normal [I].
    - The reach radii (drops 120, hazards 150, Grab and Save 200), the drops' kinds by size, and Pooh's place while off the sled are stand-ins [I]. Pooh's knock body (FUN_14055d090) and the gopher's reaction (FUN_140561600) are not traced.
    - Not in: Pooh's hits, the pods' motions, the sled's and Pooh's leans, the course-4 drop, and the light sets.
  - **A Blustery Rescue:**
    - The move speed is the room's PRTY walk/run (2 / 8). Whether the worn body's own PRTY record (PO06 moveset 58) replaces Sora's is not checked.
    - The camera is not too high. Its path (y/z flipped as the evaluator does, confirmed by `m_11`'s props at y -10,700 meeting it later) frames the floating props 9..17 m above the ground where Sora and Pooh spawn, so Sora must rise into view. ACTION_PO_OARASHI's walk zeroes the vertical, and the blown speed (MCF2 +0x10/+0x14/+0x18) is 0 in the install, so the lift is elsewhere and not traced.
    - The shape-5 reach radii are a stand-in (200) [I], and Pooh's place at Sora's hand is [I].
    - Piglet's and the props' screen test uses a 4:3 aspect [I]. Each prop starts drifting once it first comes on screen [I]: what holds them until then is not traced.
    - The pull toward the Wee spot (FUN_14055bdb0) is not translated, and the balloon is not carried.
- **Coverage ledger:** `docs/progress/coverage.json` is unchanged. No function here has a qualified acceptance record or a controlled comparison yet.

## Verdict

PARTIAL. In the room:

- The escape plays to its mission clear.
- KH2's board mounts, rides, jumps, does tricks (held ones included), grinds and gets off.
- The field carpet rides and is drawn.
- The three 100 Acre Wood games each play to their mission clear, with the stand-ins and gaps listed above.

Still open: the ride's rail. The dragon's target shapes are not where its parts are drawn in the rail's frame, so no shot lands. The ride is not on the launcher, because it does not play through.

## Next

Trace how B_EX330 and its made parts are placed relative to the eh22 rail frame (its spawn, `obj_set_xyzrot` 8:2, and any per-frame carry like ACTION_EH_SIDECAR's slot 7). Then make the parts hittable, run the ride to its end, and add it to the launcher's boss page.

For the 100 Acre Wood games:

- Hunny Slider: the hazards, honey pots, gopher, Save/Grab and lean motions, and the mode-3 sideways speed.
- A Blustery Rescue: Sora's rise in the wind, Piglet's drift and the props' blow.
- Balloon Bounce: Tigger, Roo and the trampoline's drawing.
