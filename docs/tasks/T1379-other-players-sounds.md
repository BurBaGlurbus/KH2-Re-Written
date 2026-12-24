# T1379 — Other players' footsteps, swings, voices and dust

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1379 |
| **Gate** | none moved (presentation; no game rule changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-16, to use Kingdom Hearts: Connected's own code for two Soras and polish the party mode) |
| **Prerequisites** | T1374 |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `9858c0c4` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): two-game run `g6` (`run-field.sh`, `GUESTAUTO=1 AUTOWHO=host`: the host walks and fights on the room's autoplay, the guest shows him), with a temporary log of his scans.

## What changed

Each other player shown in the room plays his swings, voices, cloth sounds, footsteps and ground dust as the room's Sora's, at the frames he is shown at: `room_sound::sora_sounds` and `room_effects::sora_dust` run with him swapped in, his scans kept on his rival, as KHC's `rival_play::tick` does. His footsteps use the floor material under him in his own game, which his state now carries (state format 4, one byte).

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --locked` and the release build | PASS |
| `cargo clippy -p main --lib` (no findings in this change), rustfmt | PASS |
| `cargo test -p main --locked other_players` (state round trip with the floor byte) | PASS (2) |
| Two whole games (`g6`): the guest's game places the host's footsteps (15 in 700 ticks, material 1 from his state, bank 697) and scans his motions as his actions change | PASS |
| Heard by ear | NOT RUN |

## Uncertainty

- His voice uses the room Sora's voice slot (KHC does the same), so one Sora's line can cut the other's.
- His swings use this game's Keyblade bank.

## Verdict

PASS at build, clippy and two-game log level; heard by ear NOT RUN.

## Next task

Shared enemies, if the owner wants them.
