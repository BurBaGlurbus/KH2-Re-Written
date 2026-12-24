# T940 — A script attack's own combo group reaches the hit record (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T940 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (enemy scripts thread, 2026-11-26) |
| **Prerequisites** | T190 (script attacks hit Sora), T853 (the gap list) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/enemy-scripts-940` off local main 919db751 |

Private evidence: plain headless Ghidra decompiles in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t940\a.c\` (FUN_1403cf830, FUN_1404371b0, FUN_1403cf490).

## What the original does

- `attack_new(ai, id, group, extra)` (2:10, FUN_140432250) calls FUN_1404371b0, which calls the attack constructor FUN_1403cf830 with the script's third argument as its last parameter.
- FUN_1403cf830 sets the attack's combo group (+0x24):
  - the ATKP row's combo byte (+0x2c) when it is not zero;
  - else the group it was given, when that is not negative;
  - else a new one from FUN_1403cf490 (DAT_142a24afc + 1, back to 0x100 past 0x1000_0000).
- `attack_new_combo_group` (2:67, FUN_140432b80) calls the same FUN_1403cf490. The scripts' groups and every other new attack group come from one counter.
- The hit record (FUN_1403cf600, `combat::HitRecord::hit`) counts a hit of the record's last group as the next of a combo, and on a player-type victim locks other groups out for 30 frames. So a script that hands several attack objects one group (a barrage) lands them as one combo on Sora. With a group each, the second object inside 30 frames was locked out.

## Before

The engine kept the script's group on the attack (`Attack::group`), but the room never read it. Every script attack took the row's byte or a fresh group from the room's counter. Each script's world also counted `attack_new_combo_group` from 0, apart from the room's counter, so its numbers could collide with the room's or another script's.

## Changes

- `enemy_script::ScriptAttack::group` carries the attack's +0x24 as the script gave it. `take_strikes` also returns it for `attack_strike`'s attacks.
- `enemy_battle_hits::allocate_in`: FUN_1403cf830's rule (row byte, else the given group, else a new one). Script attack and direct-strike candidates use it.
- `ScriptBrain::combo_counter` / `set_combo_counter`: the room hands its group counter (`EnemyRuntime::next_group`, which starts at 0x100) to each enemy script before it runs and takes it back after.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| The same roster run as T941 (`run1.sh`, private) | PARTIAL: 3 hits on Sora, all motion windows (groups 257, 259 and 260; 258 went to the script's counter between them). No script attack landed, so the script-group path was not seen. M_EX060 got no slot. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] A new group is taken when the attack first meets a target, not when it is made, so the counter's order differs from the game's. Groups stay unique either way.
- Summons, party limits and the other script worlds still count their own groups. Only the battle's enemy scripts share the room's counter.

## Verdict

PASS at build level. The run is NOT RUN. #61's "combo groups" box is done in code.

## Follow-up: the final ride's napalm (reported by the #171 thread, T922)

Since T940, nearly every napalm contact on the final ride counts: 120 of 125, against 46 of 1334 before. The ride is lost at 250 HP. Checked against the game:

- B_EX330 makes each napalm shot in a block from `memory_alloc` (0:47, zeroed): the constructor at word 5497 and the thread at 5542. The shot's `attack_new(ai, 279, block+100, 0)` (word 5657) passes the block's +100 as the group.
- The constructor takes the `attack_new_combo_group` result (word 5351) as its first argument but never stores it. Word 5526 `push.d.pop 100` only reads +100 and drops it (opcode 3 in `enemy::script` is a load). So the group is 0 in the script itself, and every shot shares group 0.
- FUN_1403cf830 keeps a group of 0 (only a negative group gets a new one). FUN_1403cf600 (decompiled again, `h` in `research\enemy-scripts-t940\`) counts a hit whose group equals the record's last group, so each shot's new attack id counts. That matches `combat::HitRecord::hit`.

So T940 follows the game here. The win before it rested on every shot taking a fresh group, which the 30-frame group lock then turned away.

What else limits napalm hits is not found. T922's own open item fits: the napalm's EH_G_EX120 never leave, and nothing can hit them, so shots keep coming. Not checked: the record's first last-group value, and whether Sora is protected from damage on the ride.

## Next

- #61: search kinds 4 and 6 (T941), then the gap list (`tools/enemy_service_gaps.py`).
