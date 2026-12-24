# T410 — A battle actor's body-centre codes use its own collision

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("fix issues on github until there's no issues", then "keep working on them"). Issue #156 (item 5, the body-centre codes). Gate: development of boss and enemy effects in the test room; no final gate is inferred.
Prerequisites: T224, T227. Build identity: branch `issue-156-centres` from local `main` at `0fb9406` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `research\boss-01\out\d9\1403b50f0_FUN_1403b50f0.c`, `research\command-deck-20261020\out\d22\1403c9c00_FUN_1403c9c00.c`; runs `c0` (before) and `c1` (after) under `%USERPROFILE%\kh2-issues-out\i156\`.

## What the executable does

FUN_1403b50f0 resolves an effect's bone code on its object:

- 0x4001: the object's rotation, placed at the centre of the first kind-1 (OBJ) entry whose group is on (FUN_1403c9b80, FUN_1403ba550). Without one, at the object's position (+0x670).
- 0x4009: the same for the first kind-9 entry. Without one, the object's own matrix.
- FUN_1403c9c00 places an entry's centre: its offset through its bone's matrix, then its height offset subtracted from the Y-down y. An entry whose bone field lacks bit 14 gets a zero centre unless the object's +0x9b8 bit 10 is set.

The rewrite gave every battle actor Sora's heights (85 and 105 above the root) for these codes, so a boss's body-centre effects sat where Sora's would.

## Changes

- `enemy_combat::centre_offsets`: each battle object's two offsets from its own collision table (the groups on by default), in its turned scene frame; none gives no offset.
- `Game::actor_centres`, filled with the actor's pose each tick and cleared with it.
- `spell_fx`: an actor's 0x4001 and 0x4009 (and the weapon codes' body-centre fallback) use them; party members and the summon keep their own heights, now as offsets.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| Unit tests `the_body_centre_codes_take_the_first_live_obj_and_kind_nine_entries`, `an_actor_anchor_follows_that_actors_root` (generated data) | PASS |
| `--sephiroth-tour`, 1800 ticks, before (`c0`) and after (`c1`), release builds | PASS as a regression: the same 51 effect, hit and act records. Sephiroth's script effects in that span use bone 161 only, so no body-centre code was reached |
| A boss effect on 0x4001 / 0x4009 in a run | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- [I] An entry on a skeleton bone is placed as if on the origin: its bone isn't posed here. FUN_1403c9c00 would give such an entry a zero centre unless +0x9b8 bit 10 is set, and when that flag is set isn't traced.
- The groups are those on by default; a motion or script switching groups isn't followed.
- Motion-triggered actor elements (`drive_fx`'s actor anchor) still ignore bone codes, as T224 left them.

## Verdict

PASS for the rule as traced; no run reached it.

## Next

#156: opcode 0x41 and the tags, the start overlay and tint, the strike direction, dynamic colliders.
