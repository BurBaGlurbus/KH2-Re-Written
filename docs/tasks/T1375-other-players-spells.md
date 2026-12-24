# T1375 — Other players' spells

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1375 |
| **Gate** | none moved (mod hooks; no game rule changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-16, to build what the party mode still lacked; T1374 left other players' spells unshown) |
| **Prerequisites** | T1374 (other players as remote rivals), KHC's `rival_play.rs` `tick` (how a rival's cast runs on his own magic, `retag_calls`) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `cf78b44e` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): two-game run `f7` (logs, room captures), `run-field.sh`.

## What changed

1. **The state carries casts** (format 2): each state lists the spells this Sora began in the last 30 ticks (ticks before the state, magic type), found from his magic's cast serial after he moves.
2. **A cast begins on the other player's own Sora here**: when a state that lists it becomes the shown one, the rival is swapped in and `magic_room::request` runs as for the room's Sora (cast effect, voice, sound), with the room Sora's target and action clock kept (KHC `rival_play::tick`).
3. **Releases at the shown frames**: each tick the rival's spells run on his own magic (`magic_room::tick`) after `Player::follow_cast` (new, player crate) releases his cast at the frames he was shown at since the last tick and ends it once he shows another motion. His effect calls are tagged as his (KHC `retag_calls`: his key bits, bound to his object).

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --locked` and the release build | PASS |
| `cargo test -p main --locked other_players` (state round trip now with casts) | PASS (2) |
| Two whole games on one PC (`f7`): each game's room logs `other_player_cast` (`ok` true) for the other's Fire, Blizzard, Thunder and Cure, then the spell's release (`spell_release`) and its effects under his tagged keys | PASS |
| `cargo clippy` on `player` and `main` (no findings in this change) | PASS |
| Full suite | NOT RUN |

## Uncertainty

- The spell uses this game's spell levels for the other player (his own levels are not sent).
- Whether his spells hurt this game's enemies follows the room's spell hits for rivals; each game still keeps its own enemies.
- Items, summons, thrown Keyblades and Drive form shots of other players are still not shown.

## Verdict

PASS at build, clippy and two-game run level; the full suite NOT RUN.

## Next task

Other players' items and summons; one set of enemies for the whole party.
