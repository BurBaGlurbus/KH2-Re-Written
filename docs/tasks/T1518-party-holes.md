# T1518: Party mode: holes found and closed (menus, falls, hand-overs, Free Range)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1518 |
| **Gate** | code mods, party mode (after T1517) |
| **Owner** | Claude, on the owner's request of 2026-12-21 ("look for any holes for this multiplayer thing and address them") |
| **Prerequisites** | T1517; the mod side is KH2 Multiplayer 0.14 (its MP-013) |
| **Build/source identity** | KH2RW from local main at 15e639d0 plus this change; no exe reading in this task. The original has one player, so all of this is rewrite design. |

## Change

1. **Menus do not stop the field in a party** (`camp_menu::field_running`). Before, one player's camp,
   shop, journal, tutorial or mission window froze the enemies for everyone. Now the field goes on
   while another player is in the room, his own Sora stands, and what happens to him meanwhile (hits,
   heals, MP, items found or used, munny, EXP, abilities learned) is carried into the menu's copy
   (`camp_menu::Underneath`), so its close loses none of it.
2. **A fall is no game over while another player stands** (`game_over::lie`). He lies there and gets up
   with half his HP after 600 ticks of battle, eight times sooner outside one. The game over comes when
   nobody stands. It holds in missions without a game over too. A fall puts his open camp, journal or
   shop away.
3. **The game that runs the enemies can change** (`shared_enemies`, `area_enemies`). Messages name the
   game they are from (`shared_fight::run`) and each enemy's spawn serial.
   - A guest left alone in a room takes it over at once. The ones that fell stay gone, the others are
     placed again at their own places, at full HP.
   - A blow or report names the game it is meant for, so none lands on another game's enemy that has the
     same number.
   - What a game's own enemies left is not said again when it next runs a room.
   - The room's first-entry steps (medals, the player's body) do not run again.
4. **Enemy groups come for every player**: group zones and stream points look at the other Soras too
   (`Area::groups_at`).
5. On a guest: the drawn enemies hold the battle music and state; they appear at once after a room
   change (it could take a second); missions and doors that wait for the spawns no longer wait for
   enemies that never fight there; his own summon's entrance shelters him as it does alone; a move's
   last-hit window and a limit find the drawn enemies.
6. Formats: Sora state 8, enemies 7. Every player needs the same build, and mod 0.14 refuses another.
   `KH2RW_TOUR_FALL=<tick>[,<tick>..]` [test]: Sora falls at those ticks. `KH2RW_TOUR_CAMP_KEYS` also
   works in a party's tour.

## Checks

One game was open at a time (the owner's rule), the other player a stand-in program on the same PC, as
in T1517. Logs are private, outside the checkout.

| Check | Verdict |
| --- | --- |
| Unit tests (`cargo test -p main --lib`, `-p code_mods`) | PASS (45 and 53; four new) |
| `cargo clippy -p main -p code_mods --all-targets` | PASS for the changed files (9 older findings elsewhere) |
| `rustfmt --check` on the changed files | PASS |
| The real game as host, his camp open for 416 ticks | PASS: the clock and the enemies went on, the other player felled some, one hit the host (HP 20 to 18), and the loss was still there after closing |
| The real game as host: a fall in battle while the other player stands | PASS: up after 599 ticks with 10 of 20 HP, no game over |
| The real game as host: a fall with the camp open | PASS: the camp closed on the next tick; up after 599 ticks |
| The real game as guest in Free Range: the host leaves the room mid-fight | PASS: the guest's game sent enemies 30 ms after the host's leaving was sent; the one of six that had fallen was not placed again, five were |
| The real game as guest: his blows and reports after the format change | PASS: reports with the right run |
| Item slots, stock and munny under an open menu | PASS as unit tests only |
| An ability learned, or a fall, under a shop or the journal | NOT RUN |
| Blows in flight at a hand-over between two running games | PASS as a unit test only |
| Groups called by another player's Sora | NOT RUN in the game |
| Two real games in one party | NOT RUN (waiting for the owner's yes to two open games) |
| Three or four players, two PCs on a LAN, by hand | NOT RUN |

## Uncertainty and known limits

- No reaction commands on another game's enemies.
- An enemy's flinch, damage number and HP on a guest's screen wait for the host's answer.
- Moving solid objects run by the host have no collision on a guest.
- A guest's own story missions and "all cleared" signals follow the host's enemies.
- When the party's host walks into a room a guest's game is running, the fight starts over from the
  host's game.
- Enemies placed again at a hand-over have full HP.
- The save and world menus do not close at a fall.

## Verdict

PASS at unit and one-game level against a stand-in player; two real games NOT RUN.

## Next

A short two-game party run once the owner allows two open games.
