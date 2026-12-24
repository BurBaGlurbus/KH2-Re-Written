# T1376 — Other players' blows strike this game's enemies

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1376 |
| **Gate** | none moved (mod hooks; no game rule changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-16, to build what the party mode still lacked) |
| **Prerequisites** | T1374 (other players as remote rivals), T1375 (their spells) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `539b4a5c` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): two-game combat run `c1` (both rooms on the enemy combat tour; logs and captures), `run-field.sh` (`COMBAT=1`).

## What changed

1. **`friend_volumes`** (`enemy_battle_hits.rs`): each other player's Sora (a remote rival) is swapped in and his Keyblade and body windows are built as the room Sora's are (`sora_volumes`), at the frame he is shown at, keyed `FRIEND_KEY | slot`. They strike this game's battle enemies with this Sora's numbers. None in a duel (`game.versus`).
2. **Not this Sora's hits**: a friend's hit counts as the party's (`by_party`), and feeds none of this Sora's combo, Drive gauge, Valor EXP or HP drain.
3. **Mods**: the hit event's attacker is −33 for another player's Sora (`who::FRIEND`; SDK `Who::Friend`). `api-reference.md` and `FOR-AI.md`.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --locked` and the release build | PASS |
| `cargo test -p code_mods --locked` | PASS (29) |
| `cargo clippy -p main --lib` (no findings in this change), `rustfmt --check` on the changed files | PASS |
| Two whole games, both rooms on the enemy combat tour (`c1`): the host's enemies took 6 of the guest's blows and the guest's took 11 of the host's (`gallery_hit` with `friend` true), with damage | PASS |
| Full suite | NOT RUN |

## Uncertainty

- Each game still keeps its own enemies: a blow lands where the other player is shown here, on this game's enemy, a few ticks after it landed in his game.
- A friend's blow uses this Sora's strength and abilities, not his.

## Verdict

PASS at build, clippy and two-game run level; the full suite NOT RUN.

## Next task

One set of enemies for the whole party (the host's).
