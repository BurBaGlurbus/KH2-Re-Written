# T1040 — Day 1 missions end: window close, mission exit and lock-on signals (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1040 |
| **Gate** | story progression (#189); no gate advanced |
| **Owner** | Claude (story chain thread, 2026-11-27) |
| **Prerequisites** | T500 (New Game chain to tt07), T364–T368 (story signals), T318 (mission scripts in the VM), the field tutorial window |
| **Build/source identity** | Steam KH2FM build 15194255, source manifest 02; rewrite branch `wt/story-chain` from local main `5a0a5b3d` |

## What the original does

Traced with plain headless Ghidra 12.1.4 on a read-only project copy; private outputs under the research folder `story-chain-20261127\out\` (tut1..tut8, ex1, ex2, s9e, ser, ca1).

- Every YS window's close, its vtable slot +0x38 (`FUN_1403bc150` / `FUN_1403bc170`, in WINDOW, WINDOW_CREDIT, WINDOW_BALLOON, WINDOW_TALK, WINDOW_CHECK, WINDOW_TUTORIAL and WINDOW_SYSTEM_TUTORIAL), sets state 4 and calls `FUN_1403aabe0(0x22, message)`; the message is the window's +0xb0, stored by the base constructor `FUN_1403bb0e0` from its fourth argument. A system tutorial calls the slot itself after its last page (`FUN_1403bce30` → `FUN_1403bcb90`).
- Mission native 4:22 (`FUN_1404334f0`, `trap_mission_exit`) runs the end sequence, tears the mission down (`FUN_1403a3460`: `DAT_142a0ff68` = 0) and raises `FUN_1403aabe0(0xf, arg)`.
- The lock manager raises `FUN_1403aabe0(0x9e, serial)` as a manual lock engages (`FUN_1403dd650` state 2, `FUN_1403dcd70`), the serial being the locked object's spawn record +0x1e (`FUN_1403b5bf0`).
- The Day 1 Market Street missions (decoded from `msn/us/TT07_MS10x.bar` type 3 with a private decoder): TT07_MS101 opens tutorial 0x3d7c, opens 0x3d7d on signal 82 (the kind-3 zone of the area's `a10_` set) and exits when 0x3d7d closes; TT07_MS103 opens 0x3ea6, opens 0x3ea8 when the window of message 0x4421 closes and exits when 0x3ea8 closes; TT07_MS105 opens 0x3ece, opens 0x3ecf on signal 0x9e (a lock-on) and exits when 0x3ecf closes. Each exit's 15 answers the area's entry 15 (events 104 and 108).

## What changed

- `boss::mission_tick`: a mission script's 1:296 calls go to the field's tutorial window; the script's 1:301 sees whether a tutorial window is up; `MissionCall::Exit(arg)` stops the script and raises (0xf, arg) to the area's entries (it only marked the mission cleared before).
- `field_tutorial`: the window remembers its message; a tutorial window, a script balloon and the field talk window (`field_npcs`) raise (0x22, message) as they start to close.
- `room_simulate::lock_on`: (0x9e, serial) as the lock engages, with the se000 #7 sound.

## Checks

Runs: `room … story-tt07-95.json` / `story-tt07-99.json` (tt07 programs 95 and 99, story flags 0x816..0x81a / 0x81e and 0x8db set by the config), `KH2RW_STORY_EVENTS=1`, `--autoplay` (windows page every 120 ticks), `--frames 900`; outputs under `%USERPROFILE%\kh2-story-out\r4`, `r5`.

| Check | Result |
| --- | --- |
| Build, `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| tt07 95: Roxas is the body (memt row 3 through 0x8db) | PASS (`members` player 0x5a) |
| tt07 95: tutorial 0x3d7c opens at start; its close raises (0x22, 0x3d7c), which the mission ignores | PASS |
| tt07 95: signal 82 (raised by `KH2RW_TOUR_SIGNAL=400:82`, standing in for walking into the zone) opens 0x3d7d; its close ends the mission with Exit(-1); 15 fires entry 15: flag 0x81b, event 104, jump to tt07 entrance 0 | PASS |
| tt07 99: tutorial 0x3ece; signal 0x9e (`KH2RW_TOUR_SIGNAL=400:158`) opens 0x3ecf; its close exits; entry 15: flag 0x81f, event 108, jump to tt04 programs 81 | PASS |
| A real lock-on raising 0x9e in tt07 99 | NOT RUN (the unattended run has no lock input) |
| Walking into the `a10_` zone raising 82 | NOT RUN (same; the zone path exists since the area's kind-3 points) |
| TT07_MS103's message 0x4421 window | NOT RUN: which window shows 0x4421 is not traced; the talk window now raises 0x22 on close |
| The whole chain from New Game through Market Street | NOT RUN |
| Unit tests | NOT RUN (none cover this; the suite is kept small on purpose) |

## Uncertainty

- The mission's HUD widgets stay after the exit (FUN_1403a3460 also frees them).
- The tour signals stand in for the zone and the lock; the field's own paths to them were not driven here.
- The script NPCs' talk (libretto through object scripts) is not the field talk window that now raises 0x22.

## Verdict

PASS for the slice: TT07_MS101 and TT07_MS105 run from start to their story events.

## Next

The Sandlot (TT04_MS106..108, the first fight), the Woods and the Mansion (TT14_MS109/110), who shows message 0x4421 in tt07 97, and a New Game run through Market Street with real input.
