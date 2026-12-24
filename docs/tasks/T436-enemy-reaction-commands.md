# T436 — Enemies' reaction commands: what a press does on Sora's side

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("start making all
reaction commands on enemies first then bosses 1:1 using ghidra"). Gate: combat and HUD (P19/P20
work); no gameplay gate moves. Prerequisites: T211 (the reaction command manager), T262–T322
(enemies and bosses on their own scripts), T409 (zone tags). Build: local `main` at `04ce86e` plus
this change, built in a private clone (other threads had unfinished edits in the shared folder);
package 0.1.2, Rust 1.99.0 Windows MSVC, release for the runs. Source: the selected Steam
KH2FM build 15194255, validated at each run; the install was only read. Plain headless Ghidra
(`analyzeHeadless`, read-only project copy), no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (`out/x1`..`x11`
decompiles, `out/d1`..`d8` data dumps, `out/op_*.txt` operand scans, `out/refs1.txt`,
`out/inventory2.txt` the installed inventory, `coverage.md` the per-command table, `runs/` the
roster runs, `rcsum.py`, `tr11.py`, `roster.sh`) and
`%LOCALAPPDATA%\KH2FinalRewrite\research\reaction-enemies-20261107\out\script_grants.txt`.

## Inventory

`cargo run -p data --release --example reaction_inventory -- <Steam-root> <manifest>` prints the
751 `cmd` records with their reaction fields and, for every objentry model, the REACTION shapes of
its collision table, its capture slots (the captured rig and the range triggers inside) and the
motion ranges 20/25/26 of its own clips. A scan of the 797 object scripts finds the script grants
(`command_override`, `command_override_top`, `attack_set_rc`, `player_set_exec_rc`,
`obj_set_special_command`). Enemies and bosses (objentry types 4 and 21) grant about 60 commands
through shapes and about 40 more through scripts; 214 motion sets hold captures of Sora's rig
(`0010`), in slots 252..276.

## What the executable does on a press

Triangle makes a request (FUN_1403d7f30) that Sora's update runs the same tick
(FUN_1403d6fc0). For a reaction record (dispatcher case not 1, 2, 3 or 0x16d) it first calls
FUN_1403aa180 when the object is the leader (+0x6c8 bit 7, set only by his constructor
FUN_1403a7a40), then vt+0x138, FUN_1403a8b10, whose default branch:

1. counts the use (FUN_1403a1590, +0x26, up to 999) — T211;
2. stops when the target is no longer in the object list (FUN_1403bfb70) — T211;
3. sets the combo counters +0xd74/+0xd75 to 1/1 (FUN_1403d7c60) — **new**;
4. applies the record's +0x25 — **new**: 1 is FUN_1403b4da0(obj, 0) when the physics mode
   object's id (+8 of the table at 0x140750d30) is not 0, i.e. the ground mode, whose enter
   (FUN_140409ab0) and the air mode's exit change no motion; 2 zeroes the velocity
   (+0x20..+0x2f) and calls the mode's vt+0x18 with a zero vector (FUN_140409ad0 → FUN_1403cbb00,
   then mode 1): a take-off with no height or speed. Both clear the knock-slide (+0xd24..+0xd33);
5. sends trigger 11 to the target's script (FUN_1403b5fa0) — T211.

FUN_1403aa180: the record's +0x1d camera 1 starts the watch camera on the command's target
(FUN_140176310: camera mode 3, the target reference copied to 0x140abe4f0), 3 on the target of
the +0xdc8 record. Mode 3's update (FUN_140176380) ends it (FUN_1401656f0) when the target is
gone or when the camera's followed object is in a command range 0..2 again (FUN_1403bfb30;
Sora's class slot vt+0x78 is a bare `ret`). Scripts' `camera_watch` (FUN_140430b80) is the same
FUN_140176310, so the end rule is theirs too.

FUN_1403ba070's no-control test for a record with flag bit 1 is the whole of FUN_1403ba9a0: an
air physics mode (the mode object's +0xc bit 0), a no-gravity range (+0x18c & 0x1000020) or
+0x120 bit 23. Most enemies' commands have flag bit 1, so they are refused (and shown dimmed) in
the air.

## Changes

| Change | Where |
|---|---|
| `Player::reaction_executed(action)`: combo 1/1, the +0x25 action, the knock-slide | `game/player/src/lib.rs` |
| `Player::no_control` is FUN_1403ba9a0 (adds the air mode); `in_command_range` for the camera | `game/player/src/lib.rs` |
| The press runs Sora's side before the target's trigger 11, and camera 1 starts the watch | `test_room/reaction_command.rs` |
| The watch camera ends when Sora can act again (as well as when its object goes) | `test_room/boss.rs` (`watch_anchor`) |
| Sora's kit keeps the captures of up to 32 objects (64 slot ids each), not 8 | `test_room/boss.rs` |
| The roster tour takes the reaction commands its enemy offers (Triangle every 2 ticks, Attack held while one shows) and loads its models' captures; `KH2RW_TOUR_RC_MASH=1` makes an area run press the same way [tour setup] | `test_room/enemy_battle_tour.rs`, `reaction_command.rs`, `boss.rs` |
| Research example: the installed reaction-command inventory | `data/examples/reaction_inventory.rs` |

## Runs

Roster tours (`KH2RW_TOUR_ROSTER=1`, `KH2RW_TOUR_MODELS`=4 models per run, 720 ticks each) in
the debug arena, 37 ordinary enemy models in all.

| Enemy | Command | Result |
|---|---|---|
| Dusk (M_EX990) | 69 Reversal | taken; its script's `dusk_surprise` captured Sora into 242 then 241, Sora behind it and back to Idle after 39 frames |
| Hook Bat (M_EX520) | 105 Bat Cry | taken; capture 252 played |
| Surveillance Robot (M_EX770) | 27 Snag | taken; captures 252, 253, 256 |
| Sniper (M_EX920) | 286 Warp Snipe | taken; captures 252, 253 |
| Surveillance Robot | 28 Sparkle Ray | shown as the partner's command in mode 7; Triangle does nothing with mode 7 (FUN_1403b2340, as T353 read it) |
| Large Body, Soldier, Minute Bomb, Silver Rock, Fat Bandit | 37, 34, 311, 328, 533 | shown; every press fell outside Sora's windows (mid-combo, after a finisher's lockout, or in the air) |
| The other 27 models | — | their scripts did not enable a reaction shape within the slot |

## Checks

All in the private clone with only this change's files copied in:

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS (at `fadfcb1` and again at `04ce86e`) |
| `cargo test --locked` | PASS, 1,314 tests (at `fadfcb1`); `-p player` 297 again at `04ce86e` |
| `cargo build --locked --release -p main` | PASS (the runs' build) |
| `python tools/progress.py` and its tests | PASS |
| Roster runs above | PASS for the four enemies named; the rest NOT RUN as far as a press |

## Uncertainty

- Nothing was compared with the installed game running; the behaviour comes from the executable
  and the install's data.
- Action 1 in the air: the ground mode's own update finding no floor is not traced; the room lets
  Sora fall from where he is with no speed [I]. Action 2 on the ground is taken as a take-off that
  lands at once [I].
- +0x120 bit 23 (the third no-control test) is not kept [U].
- Camera 3 (the +0xdc8 record's target; Dragoon's 113 and B_EX130's 647 Jump) is not done [U].
- Sora's kit holds the captures of the objects spawned in the area the room loads with; an area
  reached later, an enemy summoned in, and the Drive forms have none, so their enemies' commands
  run their script but cannot move Sora. That needs the kit rebuilt with an area's captures.
- Most enemies' commands were not reached by the roster (their scripts enable the shape only in
  states a 720-tick slot did not produce), so those have run only as far as T211's unit tests.

## Verdict

PARTIAL. Sora's side of every enemy's reaction command (combo counters, the record's action,
knock-slide, camera 1 and the watch's end) and the air refusal follow the executable; four
enemies' commands ran end to end in the room. Camera 3, area-change captures and the bosses are
open.

## Next

T439: bosses' reaction commands (the B_* scripts in `coverage.md`), and the kit's captures
for an area reached after the room loads.
