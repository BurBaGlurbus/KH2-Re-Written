# T403 — A party member's guard shows the attacker's own spark

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("fix issues on github until there's no issues"). Issue #67 (the party guard spark item). Gate: development of combat presentation in the test room; no final gate is inferred.
Prerequisites: T186, T357. Build identity: branch `issue-67-guard` from local `main` at `01968ba` plus T401, T402 and this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `research\issues-20261101\ko\ko-spec.md` section 3 (the clash: FUN_1403d08e0, FUN_1403d10c0 both ways, FUN_1403d61d0, FUN_1403d0f00).

## What the executable does

On a clash FUN_1403d10c0 runs for both attacks of the pair: when an attack's ATKP hit effect names a row of category `(1 << (32 + eff - 1)) | 0x10` in its owner's own container, that row starts at the contact point and the pair is marked, so FUN_1403d0f00 starts no system element, unless the attack's RefactSelf is 2. The system element is 11 for the leader's guard with a refact field, 12 for anyone else's, and 13 for a pass or a bounce.

## Changes

- `party_room::ClawSample::object`: the attacker's objentry id (0 for the room's own enemy).
- A party member's guard raises `EffectRequest::ClashSpark` with the claw's hit effect, as Sora's two guard paths have since T357, keeping its system element 12 or 13 as the fallback.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| A party guard against an attack whose container has such a row, in a run | NOT RUN: the party-hit tour's synthetic claws come from the room's Shadow, whose container has none, so the fallback element is what any run shows |
| Against the installed game | NOT RUN |

## Uncertainty

- FUN_1403d10c0's other direction, the guard's own row in the member's container, is still not built (as on Sora's side): the members' containers were not surveyed for such rows.
- The spark's turn isn't read; it starts with none, as Sora's does.

## Verdict

PASS to compile and regress; the spark itself has not been seen in a run.

## Next

#67: Mickey's revive, positional element sounds, the guard's own row.
