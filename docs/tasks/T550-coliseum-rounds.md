# T550 — Olympus Coliseum: a cup's rounds follow one another

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project thread ("work on more issues on the github", issue #175). Gate: development of the field in the test room; no final gate is inferred.
Prerequisites: T454 (cup menus and records), T318 (mission scripts). Build identity: branch `issues-coliseum-struggle` from local `main` at `01546675` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a read-only project copy.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\coliseum-rounds-20261110\` (decompiles `d\r1`..`d\r18`, vtable slots `vt-mission.txt`, the signal-raiser scan `calls-aabe0.txt`, refs `refs-units.txt` / `refs-unitnew.txt`) beside T454's `coliseum175-20261107\`. Runs: `%USERPROFILE%\kh2-issues-out\cups\` (`r2.jsonl`, `r3.jsonl`, configs `cup-he09-r1.json`, `cup-he09-titan10.json`).

## What the executable does

- A round's mission script calls `trap_area_set_next_entrance` (1:299): the stored jump place `DAT_140717028` becomes the current place with the door one on. Its `trap_area_entrance` (1:196) reads the current door (the round).
- `trap_mission_complete` (4:3) ends the mission with signal 7 and the round as argument, or 0x9c when the mission is of kind 0x1e and the area's signal-7 entry for that round names a story flag already set (a cup cleared again). `trap_mission_dead_boss` ends it with 0x10. FUN_1403a41e0 plays the kind-2 overlay when the mission has one; the clear overlay follows only for 0x10, 0x9c, or a code an entry answers with +4 bit 0x40 clear; the clear overlay is the kind-13 record's own, else 00battle.bin's. At the end FUN_1403a3540 raises the code to the area (missions of kinds 2, 25, 32 and a repeat clear open choice menu 0x1a instead).
- he09's signal-7 entries: argument 10 (50 for the Hades Paradox Cup) sets the cup's story flag and jumps to its he13 ceremony; any other argument jumps by kind 3 to the stored place, the next round.
- The mission's counts (`YS::MISSION_COUNT` ×3) and combo counter (`YS::COMBOCOUNTER`) come from records of kinds 5 and 7: first value, maximum, warning level. A count is held within 0 and its maximum and raises 0xe at 0 and 0x7b at the maximum when shown. The combo holds for the frames each add gives and drops to 0 after; its best is kept. Natives 4:5, 4:6, 4:18, 4:20, 4:29, 4:30, 4:33, 4:41, 4:43, 4:44 work on them.
- The world work (DAT_142ae7cc8, `trap_worldwork_get` 1:298) outlives a mission: the cup's score (+4), best combo (+0xc), kills (+0x10) and double-score rounds (+0x14) carry between rounds; the cup's Yes clears +4, +0xc and +0x14..+0x1b (FUN_1403e68f0) and applies reset kind 0xc.
- `PRIZE_COLOSSEUM` (objentry 0x859, set `b_z0`): every kill's drop (FUN_1403dc170) ends with its scoring, one point per scaled prize count and ten per big prize (half the combo, at most six), doubled rate in double-score mode, into count 0 and the world work.
- Units (DAT_142ae8130): one per spawn point of a registered set. A counted enemy's death lowers its unit's count; the unit's last raises 3 and the area's last raises 2 (FUN_1403fed40). The cup missions win a round on 2.
- With `trap_status_no_gameover` Sora's fall raises 0x5a instead of the game over (FUN_140403300); the cup missions fail on it.
- `trap_worldflag_set` (0:19) marks and queues a world event (save +0x4038).

## Changes

- `enemy::world`: the place record (`Place`, `set_place`, `place`, `set_next_entrance`, `next_place`), the counts, combo and world work in the shared `Teamwork`, the world work's handle, `MissionState::world_events`.
- `enemy::traps::mission`: 0:19, 1:196, 1:298, 1:299 and the count and combo natives (the stubs they replace in `service` and `gimmick` removed).
- `main::area`: kind-3 jumps use the stored place.
- `test_room::boss`: records of kinds 5, 7 and 13, the mission's kind, the end code and its overlays, the end signal raised to the area's entries (with story events on), the combo's hold each frame, world events applied, the Coliseum's kill scoring.
- `test_room::area_enemies`: units and signals 3 / 2; enemies placed again when the same place reloads.
- `test_room`: the place record and the Coliseum prize flag set as a place becomes current; the old place's mission dropped.
- `test_room::world_menu_room`: the cup's Yes clears the world work and applies reset 0xc. `test_room::game_over`: 0x5a under no-game-over.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` (whole workspace) | PASS |
| New tests: counts, combo, world work, place natives, Coliseum points | PASS |
| P&P Cup round 1 in the room with signal 2 forced at tick 600 (`r2.jsonl`): Complete(1) → end 7 → entry → kind 3 to entrance 2 → round 2's mission and its six M_EX550 placed | PASS |
| Titan Cup round 10 (`r3.jsonl`): Complete(10) → flag 0x1841 → he13 program 0xb5 → event 302 handed over | PASS |
| A round won by killing its enemies (units' signal 2 from real kills) | NOT RUN |
| A repeat clear (0x9c) | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The unit count's writer (FUN_1403fe590) is not traced: a placed enemy of objentry type 4 or 0x15 joins its point's count. The death test's second condition (+0x9f0 record +0x30 below 100) is not modelled.
- [I] FUN_1403f4b10(1) is taken as 00battle.bin's second type-22 entry. The signal argument of 0xe / 0x7b is the count's number (the Struggle scripts tell the two sides apart by it).
- [I] FUN_1403fb330's count is taken as count 0. The Coliseum's prizes are not drawn and do not fly to Sora; only their points are kept.
- [Not built] choice menu 0x1a (a repeat clear and missions of kinds 2, 25, 32), the round banner (event op 0x50), the HUD for counts and combo, the he13 gift list, Retry/Give up (0x8b / 0x8d).

## Verdict

PARTIAL: a cup runs round after round to its ceremony in the room, with its records, score and combo kept; the HUD, banner, prizes' flight and the repeat-clear menu are open.

## Next

The round banner and the count/combo widgets; the 0x1a choice menu; a round won by real kills.
