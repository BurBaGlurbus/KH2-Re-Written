# T1145 — The sheet's attack level picks the ATKP rows of a boss's motion attacks (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the enemy script engine's sheet natives and the enemies' motion attacks in the test room only; no gate moves.
Prerequisites: T1144. Build identity: local `main` at `8883e7fe` plus this change, Rust 1.99.0 Windows MSVC, a
`perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each run;
the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\sa1.txt` .. `sa8`: FUN_1404312c0, FUN_140431290, FUN_14040f1c0, FUN_1403d25d0 and
its callers, FUN_1403cf830, FUN_1403eafc0, FUN_1403c0010); the disassembled `N_CM020_BTL` script and the spawn list in
`research\enemy-1to1-20261027\runs-20261031\`; the runs `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\runs\alv1`,
`alv2`.

## What was left

#61's list of stubbed services: "`sheet_set_attack_level` (1:358 sets sheet+0x258, reader unknown)". 1:357, which
reads it back, had no handler.

## What the game does

- 1:358 (FUN_1404312c0) stores the second argument's low byte at the sheet's +0x258. 1:357 (FUN_140431290) returns
  it. The sheet is made zeroed (FUN_1403c0010), so the level starts at 0.
- Every class's motion attack range starts its attack through FUN_1403d25d0. That makes a `YS::ATTACK_OBJ`
  (FUN_14040f1c0), which passes the owner's sheet +0x258 to FUN_1403cf830. FUN_1403cf830 reads the attack's ATKP row
  with the key `(id << 8 | level) << 8` (FUN_1403eafc0). The level is the ATKP sub-table.
- `N_CM020_BTL` (hb33, battle 142) sets level 0, 1 or 2 as a value its script computes passes 30000 and 60000. It sets 3
  at 99999. What the value counts wasn't traced.

## Changes

- `enemy::sysobj`: `attack_level`, the sheet's +0x258, starting at 0.
- `traps::sheet`: 1:357 reads it and 1:358 sets it. The 1:358 report in `traps::service` is gone.
- `enemy_battle_hits`: a script brain's motion windows read their ATKP rows from that sub-table. A level whose rows the
  table lacks falls back to 0.
- The `enemy_battle_action` log adds `attack_level`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main -p enemy --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| hb33 battle 142 / map 148, bosses on, combat tour (`alv1`) | PASS. The script sets level 0, its value stays under 30000, and the window attack 1843 hits Sora for 7 |
| The same with a temporary, uncommitted build that kept the set level at 2 or more (`alv2`) | PASS. The level is 2. Window attack 1843 hits for 42 from sub-table 2. Script attack 1965, which names its own sub-table, still hits for 7 then 1. No fault |
| The script reaching 30000 by itself | NOT RUN: the run didn't get there |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The game finds no row for a level whose sub-table lacks the id. Here that falls back to sub-table 0.
- The level is applied to a script brain's motion windows. The rewrite's other brains (Shadow, Dusk, Soldier) never
  set it.

## Verdict

PASS for the change: `sheet_set_attack_level` and `sheet_attack_level` work, and the level picks the ATKP sub-table of
the boss's motion attacks.

## Next task

#61: stealth, the Gambler's card and dice, and the capture form.
