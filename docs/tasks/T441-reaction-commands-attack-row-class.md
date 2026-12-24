# T441 — Reaction commands: an enemy's Attack-row command, the player's class, area-change captures seen

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("start making all
reaction commands on enemies first then bosses 1:1 using ghidra"; "keep going"); follows T440.
Gate: combat and HUD (P19/P20 work); no gameplay gate moves. Prerequisites: T436–T440. Build:
local `main` at `d0dda89` plus this change, built in a private clone; package 0.1.2, Rust 1.99.0
Windows MSVC, release for the runs. Source: the selected Steam KH2FM build 15194255, validated
at each run; the install was only read. Plain headless Ghidra (T440's decompiles); no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (runs `sbx1`,
`lk15L5`, `bb15J`, `eh10P`..`bb15P`, `coverage.md`).

## What the executable does

- **Records 0 and 2.** While a deck is built, FUN_1403b0f20 / FUN_1403b1840 put the manager's
  record 0 (FUN_1403b2660(mgr, 0)) in place of the row whose command has icon 1 (Attack), and
  record 2 in place of command 0x51 (Limit), with the record's target and kind. A script fills
  them with `command_override` on record 0 or 2: Xaldin (B_EX130) puts Jump (647) in the Attack
  row after Learn, with his teamwork counter as the priority.
- **The player's class.** FUN_1403b6a10 compares record flag bits 10..13 with the player object's
  class (FUN_1403b5c10, the entry's +7): 1 for every P_EX100 object, 14 Roxas, 20 lion Sora. A
  worn body changes it; the room had it fixed at 1.

## Changes

| Change | Where |
|---|---|
| A battle actor's records 0 and 2 take the Attack and Limit rows (names from the command table), and a pick runs on the actor | `test_room.rs` (menu), `reaction_command.rs` (`enemy_record`, `ENEMY_RECORD`) |
| The reaction search's class is the player object's on screen | `reaction_command.rs`, `drive_room.rs` (`shown_class`) |
| Tour aid `KH2RW_TOUR_LOW_PERCENT=<p>`: from `KH2RW_TOUR_LOW` bosses are held at that share of pool 0 instead of 1 HP [tour setup] | `enemy_battle_tour.rs` |

## Runs

| Run | Result |
|---|---|
| `sbx1` (sandbox area walk from hb08) | entering hb09 registered Morning Star's and Neoshadow's captures, hb19 Armored Knight's; each kit was in 33–35 ticks later; Armored Knight's Rising Sun (300) was taken and its capture 252 played from the rebuilt kit: T439's area path seen in a run |
| `bb15J` (Xaldin) | Learn (649) taken 3 times, each followed by Jump (647) in the Attack row, picked and carried out, captures 252, 253, 254 each time |
| `lk15L5` (lion Sora) | the class now allows Leap (495), which still was not offered: its attack is made only while a range 0x10 holds on another of Groundshaker's objects (slot 151, empty in B_LK120's own set) [U] |
| `eh10P`, `hb34P`, `eh20P`, `eh22P`, `hb33P`, `dc07P`, `bb15P` (bosses held at 25 %) | Xigbar, Zexion, the final Xemnas, Sidecar, B_EX400 and B_EX420 still reached no command |

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 1,339 tests |
| `cargo build --locked --release -p main` | PASS |
| `python tools/progress.py` and its tests | PASS |

## Uncertainty

- Nothing was compared with the installed game running.
- A picked record runs one tick after the press, as T439's deck rows [I]; the record's priority
  (Xaldin's counter) is not kept or shown [U].
- The remaining bosses' commands depend on fight states the tours did not reach; their scripts
  have not been traced to those states.

## Verdict

PARTIAL. Enemy records 0/2 and the player's class follow the executable; Xaldin's Learn/Jump and
an area-change capture ran in the room. Xigbar, Zexion, the final Xemnas, Sidecar, B_EX400,
B_EX420 and Groundshaker's Leap are open.
