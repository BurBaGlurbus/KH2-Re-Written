# T429 — A party member's guard sparks from its own container

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("yes do all of that": the remaining issues). Issue #67 (the party members' own guard rows). Gate: combat effects in the test room; no final gate is inferred.
Prerequisites: T403, T411. Build identity: branch `issue-67-guard-rows` from local `main` at `0de5c57` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): runs `h1`, `h2` under `%USERPROFILE%\kh2-issues-out\i67\`.

## What the executable does

FUN_1403d10c0 starts each side's own guard spark on a clash: the attack's hit-effect row in its owner's container, and the guard's row in the guarding character's container. A row marks the pair unless its attack's RefactSelf is 2, and the system element (FUN_1403d0f00) plays only for an unmarked pair. T411 built the guard's direction for Sora; T403 built the attacker's direction for the party.

## Changes

- `EffectRequest::ClashSpark` gains `member`: the guarding member's container and effect owner. With it, the guard's row is looked up there instead of in Sora's shown kit.
- `party_room::receive` passes the member's guard row (its ATKP hit effect and RefactSelf) and its own container (`PartyKind::pax`, owner `MEMBER_VICTIM_OWNER + index`), so a member's guard can start its own spark and mark the pair.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` | PASS |
| Party-hit tour, generated room (`h2`) | PASS for the run, but it logs no `party_guard`, so the member guard path was NOT RUN; in tt05 (`h1`) the room had no party |
| Against the installed game | NOT RUN |

## Uncertainty

- No run reached a member's guard. Whether P_EX020 / P_EX030 containers hold rows for their guards' hit effects isn't checked.
- The owner byte of a member's spark (`0xe8 + index`) is the rewrite's own, as T413's victim effects use.

## Verdict

PASS for the build and tests; the member guard spark is NOT RUN in play.

## Next

#67: Mickey's revive of Sora, and positional element sounds.
