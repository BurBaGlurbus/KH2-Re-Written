# T1143 — Beast's Castle: Mushroom XIII's orbs (`prize_appear_xaldin`) drop and fill the score (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the enemy script engine's services and the field prizes in the test room only; no gate moves. Prerequisites:
T1142 (the prize pools). Build identity: local `main` at `6822aa73` plus this change, Rust 1.99.0 Windows MSVC, a
`perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each run;
the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\xp1` .. `xp5`: FUN_14042ace0, FUN_14042ad40, FUN_14042ac50, FUN_1403fb2b0, the
container's vtable and the template at 0x1405d61e0); the disassembled `M_EX350_03` script and the spawn list in
`research\enemy-1to1-20261027\runs-20261031\`; the extracted `00objentry.bin`; the run
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\runs\mush1`.

## What was left

T1142: "1:363 calls a different container (FUN_14042ad40, class 0x10), and it is still read as `prize_appear`". The
mushroom's script therefore asked for prize table row 1, which is not what the game drops.

## What the game does

- 1:363 (`prize_appear_xaldin`, FUN_140431610) zeroes NaN words in its vector and calls FUN_14042ad40. That makes
  `args[1]` prizes in `PRIZE_M_EX350_03`'s pool (objentry 0x9d1, class 0x10, DAT_142af8b90).
  - The pool is placed only in bb13's battle 10, the mission BB13_KINOKO_XAL.
  - `M_EX350_03` (Mushroom XIII there) calls 1:363 once per hit, at its own place.
- The template (0x1405d61e0) is group 0 of `obj/PRIZE_M_EX350_03.mdlx`, centre 22.8 high, with the same sounds as
  the other pools. FUN_14042ad40 sets each prize's life to 120 ticks.
- Container slot 44 (FUN_14042ac50) is the Space Paranoids one with another reward: a prize Sora takes flies into him,
  and FUN_1403fb2b0(1) adds 1 to the running mission's count 0.

## Changes

- `enemy::traps::service`: 1:363 is now `prize_appear_xaldin`. Only 6:1 is still `prize_appear`.
- `struggle_orbs`:
  - `OrbModel::Mushroom` with its centre and life.
  - `pool_spawn` and `pool_tick` serve both pools.
  - A Mushroom prize taken adds 1 to count 0 while the mission runs.
- `enemy_script`: `pool_prizes` carries the pool with each request (it was `tr_prizes`).
- `drive_room`, `room_load` and `drive_fx` load and draw `obj/PRIZE_M_EX350_03.mdlx`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main -p enemy --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| bb13, battle 10, combat tour (`mush1`) | PASS. Mission BB13_KINOKO_XAL starts. Each hit drops one orb from the mushroom (382 in 1800 ticks), and the model loads. Sora takes them: count 0 goes 1, 2, 3 … 100 by tick 1762 |
| The orbs and the count on screen (shots at the tour's capture ticks) | PASS. Purple orbs fall from the mushroom and trail behind it. The SCORE readout shows 007, then 066 |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] FUN_14042ac50 calls FUN_1403fb2b0 with one argument. The count index is taken as 0, the value the caller's
  register is read to hold.
- FUN_1403fb2b0's other test (FUN_1403a3b50) isn't carried out.
- Where the count tops out, and what the mission does at 100, were not looked at.

## Verdict

PASS for the change: Mushroom XIII's orbs drop where the game drops them, and each one taken adds to the mission's
count.

## Next task

#61: `sheet_set_attack_level`, stealth, card/dice, the capture form, the bg conveyor/uvscroll.
