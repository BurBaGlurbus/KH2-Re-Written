# T1570 — A party's fights, falls and losses, the same in every player's game

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1570 |
| **Gate** | none of the roadmap's (the KH2 Multiplayer mod's party, MP-016) |
| **Owner** | Claude for burba (multiplayer thread) |
| **Prerequisites** | T1517, T1518, T1519, T1529 |
| **Build/source identity** | KH2RW from local main at 755afe2f plus this change; the mod's MP-016; no exe reading in this task |

## What it is

burba, 2026-12-23: close the holes a reading of the party's code had found. Each was checked in the
code again before it was changed. The mod's part of the same work is its MP-016. Everything here is
[rewrite design]: the original has one player.

## What was found and changed

| Hole | Found | Change |
| --- | --- | --- |
| 2 vs 2 and Free for all: a knocked-out Sora stood up with full HP after two seconds | Confirmed | `room_enemy.rs` `ko_refill`: in a duel only the next round's refill stands him up, not the test room's refill, a heal, F6, F11 or the end of a Drive change. A match that ends while he lies there stands him up for the field |
| A boss fight ended for the host and not for guests | Confirmed | `shared_mission.rs` (new): a mission's gauge, count and time going off in the game that runs the room reach the others with how it ended, each once; a guest who comes later gets it once too. The player's own HP floor stays each player's own |
| A beaten boss stood there again at full HP when the runner left | Confirmed | `area_enemies.rs`: a room taken over keeps out everyone beaten there, a boss too. Walking into a room again works as before |
| Hits, signals and drops were lost in a drop of 0.2 s | Confirmed | `shared_said.rs` (new): said again for 80 ticks, taking turns so that a message keeps its size, each taken once by its serial. Blows in a duel for half a second only: a later one would land on a Sora who has moved on |
| The last one down got the game over when the others left the room | Confirmed | Host API 1.21 `players_fall_waits`: he waits while the party goes on together, and stands up as he is taken along |
| Another player's Cure healed by the levels of the one lying there | Confirmed | His state carries his own Magic and spell levels (`other_players.rs`, format 10) |
| Part HP of a boss lost in a take-over | Confirmed | `shared_left.rs` (new): what each part has left goes along. The script's own phase, its helpers and the act it is in do not: see Uncertainty |
| A guest kept a boss's grip on his menu, screen and camera when the runner was gone | Confirmed | `shared_commands.rs` `LeftOn`: what an enemy's script put on this player is kept with the enemy, and taken back when it, its game or its hold on him goes |
| Suction and moving floors only for the runner | Confirmed | The room's belt, its picture's speed and up to four pulls go with the enemies' message (`RoomShows`); the lights a boss turns down too |
| Guests could not hit what a boss's script makes | Partly right: their Keyblade did, in the runner's game; their spells, shots and limits did not, and they saw nothing of it | Up to 16 such objects go with their enemy (`Made`), each guest judges his own blows on them and hears what became of them |
| The same attacks always fell out of a full message | Confirmed | What found no room has its turn in the next one |
| An enemy looked dead for up to a second and stood up | Partly right: its gauge was empty and the lock-on let go; no death motion | A blow the runner's game does not take is answered at once (`REFUSED`), and the guess taken back. A second and a half (90 ticks) is left for a lost answer |

Formats: other players' states 10, enemies 10, duel hits 2. A game of another build is refused when
it joins, as before. Host API 1.21.

## Checks

| Check | Result |
| --- | --- |
| Unit tests of `code_mods` (all 57), the party's and duels' parts of `main` (91) and `player` (7) | PASS |
| `cargo clippy -D warnings` on `main`, `code_mods` and `player` with their tests | One finding, a line's brackets, fixed; run again with T1571's changes (its record) |
| Another player's Cure on one who is down, in the game | NOT RUN |
| A boss fight of two games: its end, a take-over, what its script makes | NOT RUN |
| 2 vs 2 and Free for all with three or four players | NOT RUN |
| Two real games in one party | NOT RUN: one game open at a time |

## Uncertainty

- A take-over in the middle of a boss fight starts its script again: its phase, its helpers and
  what it was doing are in the script's own memory, which is not sent. HP and part HP are.
- A mission's end reaches a guest up to a tenth of a second later than the runner's.
- A duel's blow lost in a drop of more than half a second is not applied.
- Nothing here was seen on two real games.

## Verdict

PASS at unit level; no run of the game. Next: one game with a stand-in guest in a boss fight, then
two real games.
