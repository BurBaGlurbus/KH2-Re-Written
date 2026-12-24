# T1377 — Other players' item use, and the field's whole place for mods

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1377 |
| **Gate** | none moved (mod hooks; no game rule changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-16, to build what the party mode still lacked) |
| **Prerequisites** | T1374, T1375 |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `f49f152c` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): two-game runs `f10`, `f11` (the host on the room's autoplay walking through Twilight Town's doors and using a Potion and an Ether; the guest following), `run-field.sh` (`GUESTAUTO=1 AUTOWHO=host`).

## What changed

1. **Item use** (state format 3): a state lists the item commands begun in the last 30 ticks (ticks before, slot). The other games run the item command on that player's rival on his own items (`item_room::request`), fire its use at the motion's frame trigger as he is shown (`Player::follow_shown`, which now also does what `follow_cast` did) and start the sparkle on his object. `ItemRt::using` is readable.
2. **`area_entrance` gives the whole place** (host API 1.7, not yet released): world × 65536 + area × 256 + entrance, read together. The KH2 Multiplayer mod had paired the new area (read elsewhere) with the old area's entrance for a moment after a door, so guests followed the host to entrance 0. SDK `session::place()`.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --locked` and the release build | PASS |
| `cargo test -p main --locked other_players` (state round trip with casts and uses) | PASS (2) |
| `cargo test -p code_mods --locked` | PASS (29) |
| Two whole games (`f10`): the guest's room logs `other_player_item` (`ok` true) for the host's Ether | PASS |
| Two whole games (`f11`): the host walks from area 2 to 4 and 6; the guest travels to (2, 4, 0) and (2, 6, 1) and lands on the host's own spawn points | PASS |
| `cargo clippy` on `main`, `player`, `code_mods` (no findings in this change) | PASS |
| Full suite | NOT RUN |

## Uncertainty

- The item's heal on the other player is shown by his state's HP, not by this game's heal.
- The sparkle starts at his object, not his raised hand.

## Verdict

PASS at build, clippy and two-game run level; the full suite NOT RUN.

## Next task

Name tags; one set of enemies for the whole party.
