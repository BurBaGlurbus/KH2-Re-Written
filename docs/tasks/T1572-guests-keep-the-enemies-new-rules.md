# T1572 — A party's guests keep the enemies' new rules

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1572 |
| **Gate** | none of the roadmap's (the KH2 Multiplayer mod's party, MP-017) |
| **Owner** | Claude for burba (multiplayer thread) |
| **Prerequisites** | T1570, T1571; T1549 to T1565 of the enemies' thread |
| **Build/source identity** | KH2RW from local main at bd496905 joined with T1570 and T1571; the mod's MP-017; no exe reading in this task |

## What it is

T1570 and T1571 were written beside T1549 to T1565, which changed what strikes whom and how an enemy
turns. This joins them. The enemies' thread wrote its rules for the game that runs the enemies. In a
party the other players' games only draw them, so each rule needed its other half there. Everything
about a second player is [rewrite design].

## What was changed

One conflict, in `actor_takes_blow` (`enemy_battle_hits.rs`): it says whether the enemy took the blow
(T1570) and asks `strikable` (T1553). Both stand.

| Rule of main | In a guest's game |
| --- | --- |
| An enemy's object turns with its motion's root (T1551) | It is drawn without that turn, which the heading it was sent with already has. While the guest's own flinch of it shows, the turn is drawn: nothing was sent of that yet |
| A script shows and hides the map's groups (T1552) | Which ones it did goes with the room's state, so one who comes in later sees them too |
| Commands go off (T1554) | An enemy with them off offers none |
| Attacks that only meet swings, Sora's swings against the enemies' attacks (T1553, T1562) | His swings meet them before they strike a body, once each, and the game that runs the enemies hears which it turned |
| The battle's allies are on Sora's side (T1563) | He does not strike one, unless the attack heals |
| Sora held by one is held for all (T1565) | Each player's Sora has his own: the scripts after him see what one of them set on him, no others, and his game is told that he is not to be hurt |
| What Sora rides, asked by a script (T1555) | Of another player's Sora: nothing. His game does not say it, and the host's own ride was given for his |

The enemies' message is format 11. Games of format 10 were never given out.

## Unfinished

burba stopped the work on 2026-12-23. A review of the joined code found the faults below. Their fixes
are written and were never compiled or tested: treat them as a draft.

| Fault, in a party only | Fix, not compiled |
| --- | --- |
| What a guest's reports run of a script asked whether the host's Sora is held, not whether the guest is | The shield is set for the player concerned while they run (`enemy_battle_hits.rs`) |
| The player an enemy held leaves, and the next one it is after could not be hurt | Whom it turns to starts without it (`turn_to`) |
| After a fight tried again a guest's map kept the last scene's groups | They follow the host's word both ways (`group_orders`) |
| After a room is taken over, a group made again raised its cleared signal at its first death | The units count the fallen as made (`count_fallen`) |
| One that left alive did not come again after a room is taken over (older than the join) | It is not among the fallen |
| A swing that turned one window of a motion was still struck by the motion's others | They end with it |
| A swing that strikes more than once never turned an attack after its first hit | The hit records tick first |
| A turned attack of a script whose object was gone made its owner recoil (older than the join) | It does not |
| A guest's command was taken from an enemy whose commands had just gone off | It is refused |
| An enemy turned too far for a tick as its motion's blend ended | The yaw waits |

Known and left: if an enemy's reaction motion turns its root, a guest sees it jump round and back over
a few ticks at the end of the flinch his own game showed. No enemy is known to do it.

## Checks

| Check | Result |
| --- | --- |
| Joined with main at ea265112: unit tests of `code_mods` (58), `main` (97), `player` (8) | PASS |
| Joined with main at bd496905, before the fixes above: compiles, `cargo clippy` | Compiles. FAIL for the four older findings named in T1571 only |
| The same state: the mod's host tests (97) | PASS |
| The same state: unit tests of the game | NOT RUN |
| The fixes above: compiling, clippy, any test | NOT RUN |
| A game, alone or with a stand-in | NOT RUN |

## Verdict

Unfinished. Next: compile, clippy and the unit tests of the last commit, then one game with stand-in
guests, then local main.
