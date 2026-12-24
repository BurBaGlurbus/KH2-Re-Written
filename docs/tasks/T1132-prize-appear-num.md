# T1132 — Enemy services: `prize_appear_num` drops prizes of one kind (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) in the test room only; no gate moves. Prerequisites: the field prizes
(`player::enemy_prizes::Orb`, T709). Build identity: local `main` at `efed4cc7` plus this change, Rust 1.99.0
Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted
edits were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build,
validated at each run; the install was only read.

Private evidence (outside the checkout): the trap body `research\enemy-ai-20261016\out\traps-all\traps\t1_342_*`;
a plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\g61sp\`,
`g61pd.txt`: FUN_1403dc3d0, the prize table DAT_1405c7390); the script listing
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\B_CA050.lst`; the runs `enemy-rc-t1060\runs\pan1`, `pan2`.

## What was left

#61: `prize_appear_num` (1:342) was forwarded and dropped. The Grim Reaper (B_CA050) calls it from his damage
handler while his W16 state is set: two big MP prizes on a hit, five on a finisher.

## What the game does

- 1:342 (FUN_140431590) reads a vector (a NaN word becomes 0), a kind and a count, and calls FUN_1403dc3d0.
- FUN_1403dc3d0 makes `count` prizes from the prize table's row for that kind (DAT_1405c7390: the nine przt
  kinds, small HP to big drive) at the vector. Each gets the drop's random velocity from the engine's stream. No
  Jackpot or Drive Converter applies.

## Changes

- `enemy_script`: the `prize_appear_num` service becomes `ScriptBrain::prize_orbs` (kind, count, place). Kinds
  past big drive are dropped, and the count is capped at 64.
- `enemy_battle_hits`: each request spawns its prizes with `Orb::spawn` (FUN_1403dc3d0's velocity) at the place.
  Logged as `prize_appear_num`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Roster B_CA050 (`pan1`) | Not reached: the roster's Sora never hit him |
| Port Royal ca01 program 54 with the area's enemies and bosses, Sora attacking (`pan2`, 2400 ticks) | PASS. 22 calls, from tick 473: kind 6 (big MP), count 2, at the Reaper's place on the floor. 43 big MP pickups follow by Sora and the party |
| A finisher's five | NOT RUN: no finisher landed |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The draws come from the room's prize generator, not the engine's shared stream (DAT_140783ca0), as for the other
  drops.

## Verdict

PASS for the change.

## Next task

#61: the stub list's next entries.
