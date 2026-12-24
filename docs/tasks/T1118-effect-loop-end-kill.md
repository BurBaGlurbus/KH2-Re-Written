# T1118 — `effect_loop_end_kill` ends an effect's loop instead of cutting it (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) and effects in the test room only; no gate moves. Prerequisites: T1097, T1117. Build
identity: local `main` at `2c30c040` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a
target folder outside the checkout (another thread's uncommitted edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the trap bodies `research\enemy-ai-20261016\out\traps-all\traps\t0_044_*`,
`t0_051_*`, `t0_085_*`; a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g61bb\` .. `g61ee\`: FUN_1402be8a0, FUN_1402be8e0, FUN_1402be8f0, FUN_1402c2830,
FUN_1402be780, FUN_1402be790, and a scan for writes and tests of the element's +0xc bit 0); the script listings
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\`; the roster run `enemy-rc-t1060\runs\lend1`.

## What was wrong

Both script hosts (enemies and party limits) treated 0:85 `effect_loop_end_kill` like 0:51 `effect_kill`: the
effect was cut at once.

## What the game does

- 0:44 `effect_loop_end` (FUN_14041e190 -> FUN_1402be8e0) sets the instance's +0x91 (FUN_1402c2830): the loop ends
  and the effect finishes its parts.
- 0:85 `effect_loop_end_kill` (FUN_14041e1c0 -> FUN_1402be8f0) does the same, and also sets bit 0 of the element's
  +0xc.
- 0:51 `effect_kill` (FUN_1402be8a0) sets bits 0 and 16 and frees the instance at once.
- No reader of bit 0 alone was found in the effect code; bit 16 is what removes an element.
- 126 listings call 0:85. In M_EX500 it sits in a small routine that ends a stored looping effect when an act starts.

## Changes

- `enemy_script` and `party_limit`: 0:85 is `Fx::LoopEnd`, as 0:44. 0:51 alone is `Fx::Kill`.
- `spell_fx` logs `spell_effect_loop_end` the first time an effect's loop is ended.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Roster M_EX500 with `atk_small_a` swept every 200 ticks (`lend1`) | PASS. Element 12 (bone 60, looping) starts at 31; its loop is ended at 409, as the forced act starts. Before, that call cut it |
| Which call ended it | [I] By the listing's reach: 0:85 is reached from `atk_small_a` and `change`, 0:44 only from trigger 16; the end came on the act's start |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- What bit 0 of the element's +0xc does on its own was not found.

## Verdict

PASS for the change: `effect_loop_end_kill` lets a looping effect finish as the game does.

## Next task

#61: positioned effects outside the enemy's own container.
