# T414 — A hit on a party member binds the victim element to them

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("keep working on them", then "yes keep going"). Issues #155 and #67 (the follow-up T413 left open). Gate: development of combat presentation in the test room; no final gate is inferred.
Prerequisites: T413. Build identity: branch `issue-155-member-victim` from local `main` at `14c3848` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): T413's (`research\issues-20261106\out\d10`, the census `census2.tsv`); run `v3` under `%USERPROFILE%\kh2-issues-out\i156\`.

## What the executable does

FUN_1403d12c0 picks the victim row by the victim: category `| 0x400` when it is the player character (+0x6c8 bit 7), `| 0x800` for anyone else, so a party member hit takes the attack container's 0x800 row, bound to that member, each victim holding its own at +0xd34 (T413). Sora's own attacks and the Keyblades' containers have no victim rows (census), so enemies hit by Sora get none.

## Changes

- `HitVictim` (Sora or a party member by index) replaces T413's flag on `EffectRequest::EnemyHit`; the party's hit path names its member.
- A member's victim row starts with owner `MEMBER_VICTIM_OWNER + index`, so each member's last one fades on its own.
- `drive_fx::Anchor::Member`: an element bound to a party member follows the member's root and heading.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| `--sephiroth-tour`, `KH2RW_SEPH_TOUR_LOW=300:850`, 3600 ticks, release (`v3`) | PASS: Sora's victim element as in T413 (five starts, now logged with the victim) |
| A party member hit by an attack whose container has a 0x800 row, in a run | NOT RUN: the party tours fight the room's Shadow, whose container has none, and the Sephiroth fight has no party |
| Against the installed game | NOT RUN |

## Uncertainty

- A member's bound element follows the member's root and heading, not its bones [I], as the battle actors' do.
- Map containers' 0x800 rows (mu and nm maps) belong to map attacks; whether those reach members here isn't checked.

## Verdict

PASS to compile and regress; the member path has not been seen in a run.

## Next

#155: body pushes (enemy against enemy, party, immovable modes), the rest of edge refusal, riding platforms, ranges at motion start.
