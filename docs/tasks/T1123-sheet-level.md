# T1123 — `sheet_level` answers Sora's level; the other natives that answer 0 (#163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) in the test room only; no gate moves. Prerequisites: the enemy sheet traps
(`enemy::traps::sheet`). Build identity: local `main` at `2c14fb87` plus this change, Rust 1.99.0 Windows MSVC, a
`perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout): the trap bodies `research\enemy-ai-20261016\out\traps-all\traps\
t1_196_*`, `t1_338_*`, `t1_361_*`, `t4_030_*`, `t10_024_*`, `t10_038_*`, `t10_050_*`; a plain-Ghidra headless pass on
a read-only project copy (`research\issues-pass-20261202\out\g163z\`: FUN_14040bb00, FUN_1403fb750, FUN_1403c1be0,
FUN_1403d1ef0, FUN_1401b40e0); the script listings `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\`; the room run
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\mk361` (a build with a temporary print, not kept).

## What was left

#163, the gimmick natives that answer 0. After T1122 the list named 1:196, 1:338, 1:361, 4:30 and 10:24/38/50.

## What the game does, and where each stands

| Native | Who calls it | Here |
| --- | --- | --- |
| 1:196 `area_entrance` | F_AL030 | Already answered by the mission natives (the place's door); the gimmick arm was never reached. Its note is dropped |
| 4:30 `mission_get_max_combo_counter` | F_TT020 (the Grandstander ball picks its effect by it) | Already answered by the mission natives (the combo counter's best); note dropped |
| 1:361 `sheet_level` (FUN_1403c1be0) | N_CM000_BTL's `battle_start`, on Sora's sheet | Now answered: the level byte (+0xf) of the status record the sheet's +0x250 names. For Sora this is his level; an enemy's sheet names none (0) |
| 1:338 `prize_return_ca` (FUN_14040bb00) | F_CA690_BTL, the medallion while held | Still 0: it spawns the medallion's prize return, which the room does not keep |
| 10:24 / 10:38 / 10:50 (a friend's ability, attack finish, MP) | Only Riku's party script P_EH000 | Still 0: party members run on the rewrite's own controller, not on their scripts |

## Changes

- `enemy::traps::sheet`: 1:361 `sheet_level`. On Sora's sheet it asks the host (`service_value("player_level")`);
  any other sheet answers 0.
- `enemy_script::HostFacts::player_level`, filled from Sora's vitals by the battle and summon hosts.
- `enemy::traps::gimmick`: 1:361 leaves `answer_zero`, whose note now names only what is still answered 0.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Mickey's room (`mickey-al03.json`, the Mickey tour) with a print on the answer (`mk361`) | The native was not called: Mickey runs on the rewrite's own controller, and N_CM000_BTL's script is not run in any room today |
| A script reading the level in a run | NOT RUN (no running script calls it) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- That the status record's +0xf is the level is read from the trap's name and the save's character layout; the
  record itself was not traced.
- Party members' sheets answer 0 here; in the game they may name their own status records.

## Verdict

PASS for the change as read from the trap bodies; no running script calls it yet.

## Next task

#163: `obj_set_stealth`'s draw (T1110).
