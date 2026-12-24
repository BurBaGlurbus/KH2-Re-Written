# T411 — Sora's guard starts its own spark too

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("fix issues on github until there's no issues", then "keep working on them"). Issue #67 (FUN_1403d10c0's other direction). Gate: development of combat presentation in the test room; no final gate is inferred.
Prerequisites: T357, T403. Build identity: branch `issue-67-guard-own` from local `main` at `9726b0f` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `research\issues-20261101\ko\ko-spec.md` section 3.

## What the executable does

A clash runs FUN_1403d10c0 for both attacks of the pair, then FUN_1403d0f00 once. For each attack whose ATKP hit effect names a row of category `(1 << (32 + eff - 1)) | 0x10` in its owner's container, the row starts at the contact point and, unless that attack's RefactSelf is 2, marks the pair. FUN_1403d0f00 starts the system element only for an unmarked pair.

T357 and T403 built the attacker's direction. The guard's own direction was missing: a guard whose own ATKP row has such an element (P_EX100_MAGF has one; P_EX100 has none) showed only the system spark.

## Changes

- `EffectRequest::ClashSpark::guard`: Sora's guard attack's hit effect and its RefactSelf-2 test, set on his three guard paths against the room's enemy and his three against battle enemies.
- The clash handler starts that row from Sora's shown kit's container (the kit that owns his own hit sparks), and the system element now starts only when neither row marked the pair.
- A party member's guard passes `None`: the members' containers were not surveyed for such rows.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| A guard in a form whose kit has such a row, in a run | NOT RUN: no tour reaches a guard (as in T357) |
| Against the installed game | NOT RUN |

## Uncertainty

- Which kit's container owns the guard's attack is taken as the shown kit's, as for Sora's own hit sparks [I].
- The spark's turn isn't read; it starts with none, as the attacker's does.
- The party members' own rows are not built.

## Verdict

PASS to compile and regress; no run has shown the spark.

## Next

#67: Mickey's revive, positional element sounds, the party's own rows.
