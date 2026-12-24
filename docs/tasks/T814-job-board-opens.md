# T814 — Twilight Town's job board: which gate raises 0x62, and the board opens (#174)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T814 |
| **Gate** | G-MENU (world screens), no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 4) |
| **Prerequisites** | T453, T455 (the world screens and the job board) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g_*`, `jb*`.

## Found

- T455 left open which object raises 0x62 (the job board). The `area_start` log now lists the area's gates (signal, command): in tt06 (`area-tt06-s.json`) there is one, signal 98 (0x62) from command 383 (0x17f, a kind-0x7f command whose argument is the signal) on a placed object's REACTION shape. tt05 and tt07 have none. The spawn records' own signal tables hold no 0x62 or 0x65 in tt02-tt13 (`ard_sets` now prints each signal record's id, argument and kind).
- The board never opened in a run: `world_menu_refused` with "message 0xb51 absent". Its rows name three description lines each, and the US `msg/us/tt.bar` has no third line for any of them (0xb51, 0xb54, 0xb57 are absent; the file goes 0xb50, 0xb52, 0xb53, 0xb55, ...).

## Changes

- `test_room::world_menu_room::load` reads the screen's lines with `load_messages_optional`; an absent line is drawn empty [I].
- `area_start` logs `gates`; `data` example `ard_sets` prints the spawn signal records.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --locked` | PASS |
| tt06 with `KH2RW_TOUR_WORLD_MENU=60:62` | PASS: HELP WANTED opens with Mail Delivery, Cargo Climb and Grandstander, NEW badges and the first job's poster text (`jb2`) |
| Picking a job (`--party-camp-tour`, `KH2RW_TOUR_WORLD_MENU=60:62 KH2RW_TOUR_KEYS=80:4,100:4,120:64,140:4`) | PASS (`jb6`, round 5): the first press only settles the list (as any press before it settles), decide opens "Choose this Job?" on No (the record's default), Left moves to Yes, decide closes the screen at 171 and raises 0x3c; the area entry jumps to tt06 program 195 and TT06_LETTER_02 starts. Round 4's `jb3` had pressed decide only once in the confirm (its first press was the settle) and caught Yes mid fade-in, which looked like one row |
| The job from the board to its pay (`jb7`, the same with `KH2RW_TOUR_SIGNAL=700:123`) | PASS: the mission starts from the board's answer; the end signal at 700 ends it, NEW RECORD at 701, the wage paid (munny 0 to 50) |

## Uncertainty

- [U] Where 0x65 (the Seven Wonders notebook) is raised: not in tt05, tt06, tt07.

## Verdict

PASS: the board opens, a job is picked and started from it, and it pays at its end (the letters themselves forced by the end signal, not delivered).
