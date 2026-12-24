# T1519: Party mode: the five known limits of T1518 closed

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1519 |
| **Gate** | code mods, party mode (after T1518) |
| **Owner** | Claude, on the owner's request of 2026-12-21 ("fix whats limited") |
| **Prerequisites** | T1518; the mod side is KH2 Multiplayer 0.15 (its MP-014) |
| **Build/source identity** | KH2RW from local main at 7279ac89 plus this change; no exe reading in this task. The original has one player, so all of this is rewrite design. |

## Change

1. **Reaction commands on another game's enemies** (`shared_commands`, `reaction_command`, `boss`).
   - An enemy's message says which commands its shapes and attacks offer, what its script put on the
     player's command records, and which player it is engaged with.
   - The player's own game picks and shows the command by the same rules as alone. His press goes to the
     game that runs the enemy, whose script takes it.
   - What the script asks of Sora (a capture's motion, a move, a turn, his command deck, the camera, HP)
     goes back to that player's game and is done there, in order. The enemy stays with that player until
     its script lets go (`GalleryActor::pin`).
   - A captured Sora's motion is sent as the captor's object and slot, so every game shows it.
2. **Blows show at once on a guest** (`shared_taking`, `shared_fight`, `enemy_battle_hits`). The message
   carries how each enemy takes a blow (defence, caps, weaknesses, its reaction classes, what spares it).
   The striker's game works out the damage number, the HP and the hit motion on the tick the blow lands.
   The running game's word replaces the guess when it comes.
3. **Moving solid objects** (`shared_enemies::Solid`, `area::MapWorld`). The message says which of an
   enemy's or object's collision meshes are on. A guest's game puts the same meshes in its map and moves
   them with the drawn model, so they block, push and carry his Sora.
4. **A hand-over keeps the fight** (`shared_left`, `area_enemies`, `enemy_battle`). A game that takes a
   room over places the enemies where they stood, turned as they were, with the HP they had. The message
   names the fallen ones and the last signals, so a player who came late knows them too.
5. **The host joins a guest's fight.** The mod decides who runs a room (MP-014). It hears the last
   message of the game before it, when a room does change hands.
6. The message shares its 7168 bytes anew: enemies and their lock and body shapes first, attacks get at
   least 1024 bytes, and in a room too full for the rest, item 2's part is left out first (the guest then
   waits for the running game's word, as before).
7. Formats: Sora state 9, enemies 8. Every player needs the same build, and mod 0.15 refuses another.

## Checks

One game was open at a time (the owner's rule), the other player a stand-in program on the same PC, as
in T1518. Logs are private, outside the checkout.

| Check | Verdict |
| --- | --- |
| Unit tests (`cargo test -p main --lib`, `-p code_mods`) | PASS (53 and 53) |
| `cargo clippy -p main -p code_mods --all-targets` | PASS for the changed lines (9 older findings) |
| `rustfmt --check` on the changed files | PASS |
| The real game runs the enemies, the stand-in takes a Dusk's Reversal | PASS: the first ask for his Sora came back 33 ms after the press, with the capture motion; the enemy was engaged with him and let go after |
| The real game as guest: Reversal (its asks replayed from the run above) | PASS: his Sora played the capture from his own kit |
| The real game as guest: a command deck an enemy gives (commands 324 and 325) | PASS: nine presses taken on the drawn enemy and sent |
| The real game as guest: his blows | PASS: all seven had number and HP on the tick they landed. Three had a hit motion at once; for four the enemy's data gave none to show |
| The real game as guest: a solid lift (object 2417) put into the replay, rising under him | PASS: he rode it (28 `sora_rides`; it rose 281, he rose 292) |
| The real game as guest in Free Range: the host leaves six hurt enemies | PASS: all six went on with their HP (7 to 12 of 20 and 32) and where they stood, 0.2 s after the host left |
| The real game runs a room, the host walks in | PASS: it went on running it for 14 s, same run, no enemy placed again |
| The real game as host walks into a stand-in guest's room (a test build of the mod that starts in Free Range) | PASS: it showed the guest's enemies and sent none of its own, and ran the room when the guest left |
| The biggest enemy message in the first run | 1544 of 7168 bytes |
| A solid object that a real script moves, in a party | NOT RUN (the lift was a stand-in's) |
| Bosses' commands and captures in a party | NOT RUN |
| A real press answered by a real second game | NOT RUN |
| Two real games in one party | NOT RUN (waiting for the owner's yes to two open games) |
| Three or four players, two PCs on a LAN, by hand | NOT RUN |

## Uncertainty and known limits

- A press on another game's enemy is answered one trip there and back later: the enemy may have moved
  on, and the press is then refused.
- A hit motion that an enemy's own script picks still waits for the game that runs it.
- An enemy resumed at a hand-over begins its script anew, from the HP and place it had. [I] A boss's phase
  is found again only where its script goes by HP.
- A guest's own story missions still follow the host's enemies.
- The save and world menus do not close at a fall.

## Verdict

PASS at unit and one-game level against a stand-in player; two real games NOT RUN.

## Next

A short two-game party run once the owner allows two open games.
