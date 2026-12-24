# T1516: Party mode: each player's own game judges his blows and the enemies' blows on him

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1516 |
| **Gate** | code mods, party mode (after T1381 shared enemies, T1450 lock-on) |
| **Owner** | Claude, on the owner's report of 2026-12-21 ("attacking and reciving damage is really delayed ... it should work exactly the same as if it was singleplayer") |
| **Prerequisites** | T1381, T1450, T1455 (a duel's blows are already judged this way) |
| **Build/source identity** | KH2RW from local main at 5d1fead9 plus this change; mod KH2 Multiplayer 0.13 (its record MP-012); no exe reading in this task. The original has one player, so all of this is rewrite design. |

## Cause

Read from the code; the old build's delay was not measured live.

- The host's game decided whether an enemy hit a guest. It used the guest's Sora as shown on the
  host's screen: sent every 2nd tick and shown at least 4 ticks late. The hit then went back with
  the next enemies message. About 10 ticks at best.
- After a hitch the shown Sora could stay up to 30 ticks behind: his playhead moved one tick a tick
  and only jumped past 30. This is taken to be the "really delayed" part (inferred).
- A guest's blows on enemies took the same late path before any spark, sound, combo or Drive
  feedback showed on his screen, and his spells did not reach the host's enemies.

## Change

- `shared_fight.rs` (new): the messages between a guest's Sora and the host's enemies.
  - Each enemy attack on a guest goes to his game as it is this tick (shapes, the enemy's numbers).
    His game tests it on his own Sora with the same code as his own room's enemies
    (`sora_takes_shared`), and tells the host what came of it, for the enemy to hear.
  - His blows, spells included, are tested in his game on the enemies as drawn there
    (`drawn_takes_hit`), with spark, sound, combo and Drive at once. The host's enemy takes the blow
    with the guest's numbers (`actor_takes_blow`).
  - Blows and reports ride on the end of the player's state, again in 12 states; the host takes each once.
- `enemy_battle_hits.rs`: the hit code split so that both games run the same steps.
- `shared_enemies.rs` FORMAT 5: each enemy carries its struck shapes and how it takes a blow; the
  host's hits on guests are gone from the message.
- `other_players.rs` FORMAT 7: shown 2 ticks late instead of 4, and catches up after a hitch.
- Limits: a player's state 2048 bytes (was 512), a room's enemies 7168 (was 4096), in the host API, the SDK and the
  docs.

All players need this build and the mod of the same version.

## Checks

One game was open at a time (the owner's rule). The other player was a stand-in program that speaks
the mod's packets on the same PC. Its logs and the program are private, outside the checkout.

| Check | Verdict |
| --- | --- |
| Unit tests (`cargo test -p main --lib`, `-p code_mods`) | PASS (38 and 53; the test of a state's most bytes now asks for 2049) |
| `cargo clippy -p main -p code_mods --all-targets` | PASS for the changed files (9 older findings elsewhere) |
| `rustfmt --check` on the changed files | PASS |
| The real game as host: the other player's blows on its enemies | PASS: 19 sent, 19 landed; the answer came back in 8 to 63 ms, mostly 33 |
| The real game as host: its enemies turn on the other player, their attacks go to him, his reports are heard | PASS: 13 attacks, 10 reports sent, 10 taken |
| The real game as guest: hits on this Sora from the host's enemies | PASS: 8 hits, the counted ones taking HP. For 5 of the 7 that could be timed the report was back 35 to 48 ms after the attack first touched him; the other two took 102 and 141 ms (the stand-in's touch test is one rough sphere, and one was an attack's second hit) |
| The real game as guest: this Sora's blows on the drawn enemies | PASS: 9 of 9 and 4 of 4 sent |
| Two real games in one party | NOT RUN (waiting for the owner's yes to two open games) |
| Guard and Reflect against a host's enemy, Magnet and other spells, by a guest | NOT RUN in game (the message only, in unit tests) |
| Three or four players, two PCs on a LAN | NOT RUN |
| By hand | NOT RUN |

The combat tour's own verdict failed in three of these runs (exit code 1): `area_enemies_verdict` with
0 actors, as the enemies were dead or were the host's. It does not judge this change.

## Uncertainty

- On a guest's screen an enemy's flinch, damage number and HP still wait for the host's answer (one
  trip there and back). The spark, sound and his own feedback do not.
- The replayed fight was moved along with the guest, so his hits there show the timing, not his dodging.
- An enemy that is after one player does not hit another player it swings through (as before).

## Verdict

PASS at unit and one-game level against a stand-in player; two real games NOT RUN.

## Next

A short two-game party run once the owner allows two open games; guarding and spells in it.
