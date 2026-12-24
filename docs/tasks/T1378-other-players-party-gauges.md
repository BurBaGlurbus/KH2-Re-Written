# T1378 — Other players on the party gauges

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1378 |
| **Gate** | none moved (presentation for mods; no game rule changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-16: the other players' HP and MP replace Donald's and Goofy's, polished) |
| **Prerequisites** | T1374 |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `eb2f508e` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): two-game fights `g2`, `g3` (`run-field.sh`, `COMBAT=1`), host and guest captures 05 to 09.

## What changed

1. **Party gauges.** After the members, the field's party gauges (GAUGE_FRIEND) show the other players the mods show: HP, MP, a hit, a KO hit or a heal from the change in their HP, with Sora's own face (the gauge sheet's face, scaled to 0.62 for the smaller ring). A gauge whose owner changes is made anew. A player in gauge 0 keeps gauge 1 in its own place (the slide rule of FUN_140182400 counts him as party slot 1). [rewrite design: the original's party gauges are the members']
2. **`other_gauge`** (host API 1.7, group `players`; SDK `players::gauge(slot)`): the centre and radius of the gauge's ring on the mods' HUD canvas, from the ring art's drawn bounds, so a mod can put the player's name by it.
3. `FriendGauge::scale_face`.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --locked` and the release build | PASS |
| `cargo clippy` on `main`, `visual`, `code_mods` (no findings in this change) | PASS |
| `cargo test -p code_mods --locked` (drift test with `other_gauge`), `cargo test -p main --locked other_players` | PASS (29, 2) |
| Two whole games (`g3`): each shows the other player's gauge with Sora's face over its own gauge, the hit face on his hits, the KH2 Multiplayer mod's name to the left of it | PASS |
| Three or four players (gauges 1 and 2), the full suite | NOT RUN |

## Uncertainty

- The 0.62 face scale is chosen by eye against Donald's and Goofy's gauges.
- The KO and heal flashes were not seen in the runs.

## Verdict

PASS at build, clippy and two-game run level; three or four players NOT RUN.

## Next task

Shared enemies for the whole party (host's game runs them), if the owner wants it.
