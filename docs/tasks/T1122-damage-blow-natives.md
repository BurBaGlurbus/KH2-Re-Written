# T1122 — `damage_blow_up` and `damage_blow_speed` answer the hit's knockback (#163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) in the test room only; no gate moves. Prerequisites: T455 (the Grandstander ball's
`obj_tt_ball_blow`), the enemy damage record (`sys.damage_knockback`). Build identity: local `main` at `f3867bcb`
plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout
(another thread's uncommitted edits were in the working tree; this change touches none of their files). Source: the
selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the trap bodies `research\enemy-ai-20261016\out\traps-all\traps\
t2_032_*`, `t2_033_*`; the script listings `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\`; the roster run
`enemy-rc-t1060\runs\ball1`.

## What was left

#163, the gimmick natives that answer 0: 2:32 and 2:33 returned 0.

## What the game does

- 2:32 `damage_blow_up` (FUN_140431fa0) and 2:33 `damage_blow_speed` (FUN_140431fe0) take an object, follow its
  damage record to the attack row and return that row's signed halfword at +0xc or +0xe as a float: the last hit's
  knock-up and knock speed (ATKP +12, +14).
- Only the Grandstander ball's script (F_TT020) calls them: each hit blows the ball by them (`obj_tt_ball_blow`).

## Changes

- `enemy::traps::gimmick`: 2:32 and 2:33 answer the object's `damage_knockback` lanes as floats, which the damage
  code already stores from the hit's attack row.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched file | PASS |
| `perf-diag` release build | PASS |
| Roster F_TT020 (`ball1`) | NOT RUN in effect: the roster does not make the ball (it is a field gimmick, not a battle enemy); no actor came up |
| The Grandstander job in Station Plaza, hitting the ball | NOT RUN: the job's room setup is not reachable from a room config today |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The answer is taken from the damage record the rewrite keeps for the object; whether the game's record could
  hold a different row at the time the script asks (for example after a hit that did no damage) was not checked.

## Verdict

PASS for the change as read from the trap bodies; the run that would show the ball hop by it is NOT RUN.

## Next task

#163: the other natives that answer 0; `obj_set_stealth`'s draw (T1110).
