# T1517: Party mode: enemies hit, push and reward every player as in singleplayer

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1517 |
| **Gate** | code mods, party mode (after T1516) |
| **Owner** | Claude, on the owner's request of 2026-12-21 ("continue on refining this system"), after T1516's report that a fight with another player should work "exactly the same as if it was singleplayer" |
| **Prerequisites** | T1516 |
| **Build/source identity** | KH2RW from local main at 277a737d plus this change; mod KH2 Multiplayer 0.13 unchanged (it carries the bytes as they are); no exe reading in this task. The original has one player, so all of this is rewrite design. |

## Change

1. An enemy's attack hits every player it touches, whichever player the enemy is after. The host's
   game tests every attack on its own Sora and sends it to the others (`shared_fight::EVERYONE`), each
   of whom tests it on his own. The separate pass per player (`attacks_on_others`) is gone. An attack
   goes out only when another player stands within 600 units of its reach.
   - What a script strikes directly, without a shape, stays with the player the enemy is after.
   - The script hears of a hit (OBJ_ATTACK) only for the player it is after, so a grab does not take
     the wrong Sora. A shot ends on whoever it hits.
2. Enemies push every player's body by weight, as they push one Sora (FUN_14040ad70). The host's game
   moves the enemy's part. A guest's game moves its own Sora out of the enemies it draws
   (`shared_enemies::part_from`); each enemy carries its push shapes and weight.
3. Each player gets his own EXP, Drive EXP, journal record, prizes and item boxes from a fallen enemy
   (`shared_rewards.rs`, new). The host's game says what fell; each guest's game rolls and drops it
   by his own abilities. Before, a guest got none. Each reward goes in 60 messages and is taken once,
   by a player who is in the room.
4. `shared_enemies.rs` FORMAT 6. When a message is full, every enemy keeps the same number of struck
   shapes, so none becomes one a guest cannot hit. `KH2RW_TOUR_CAST_REFLECT=1` [test]: the combat tour casts Reflect.

All players need the same build.

## Checks

One game was open at a time (the owner's rule), the other player a stand-in program on the same PC, as
in T1516. Logs are private, outside the checkout.

| Check | Verdict |
| --- | --- |
| Unit tests (`cargo test -p main --lib`, `-p code_mods`) | PASS (41 and 53; three new) |
| `cargo clippy -p main -p code_mods --all-targets` | PASS for the changed files (9 older findings elsewhere) |
| `rustfmt --check` on the changed files | PASS |
| The real game as host: a swing hits a player its enemy is not after | PASS: 5 swings of enemies that were after the other player touched the host's Sora (2 counted); three times the same enemy hit both players within 6 ticks |
| The real game as host: the enemies part from the other player | PASS: 53 pushes |
| The real game as host: a fallen enemy's prizes and EXP go out | PASS: seven enemies over two runs, each one's prize row and defeat heard once |
| The real game as guest, that fight replayed: pushed by the drawn enemies | PASS: 860 pushes (the replay keeps the enemies on him) |
| The real game as guest: the fallen enemy's rewards | PASS: 8 EXP and 4 prizes picked up |
| The real game as guest: Fire, Blizzard and Thunder on the drawn enemies | PASS: their blows were sent |
| The real game as guest: Reflect against a host's enemy | PASS: one attack turned, reported as turned |
| The real game as guest: Magnet | PASS: its blows and hold go out (635 states) |
| The real game as host: another player's Magnet on its enemies | PASS: six struck for 24 to 27; one stayed 182 to 184 units from the centre for the two seconds it held, then went on; two others were pulled part of the way |
| Guard by a guest | NOT RUN: the tour's Sora never guarded. It takes the same path as Reflect |
| Two real games in one party | NOT RUN (waiting for the owner's yes to two open games) |
| The guest runs were made before the last change to how a full message shares its room; the last host run after it | (note) |
| Three or four players, two PCs on a LAN | NOT RUN |
| By hand | NOT RUN |

The combat tour's own verdict fails in the guest runs (exit code 1), as in T1516: its room's enemies are the
host's. It does not judge this change.

## Uncertainty

- On a guest's screen an enemy's flinch, damage number and HP still wait for the host's answer.
- The replayed fight follows the guest around, so his run shows that he is pushed, not how a real
  enemy gives way.
- A guest's Donald and Goofy, if he has them in his room, are not hit or pushed by the host's enemies.
- Minigame prizes (the Coliseum's, Phil's training) stay the host's.

## Verdict

PASS at unit and one-game level against a stand-in player; two real games NOT RUN.

## Next

A short two-game party run once the owner allows two open games.
