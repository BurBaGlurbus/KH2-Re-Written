# T1571 — A party goes further: by programs, over a VPN, and safe on getting up

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1571 |
| **Gate** | none of the roadmap's (the KH2 Multiplayer mod's party, MP-017) |
| **Owner** | Claude for burba (multiplayer thread) |
| **Prerequisites** | T1570 |
| **Build/source identity** | KH2RW from local main at 755afe2f plus T1570 and this change; the mod's MP-017; no exe reading in this task |

## What it is

burba, 2026-12-23, to a list of additions for the party: "do all of that". This is what the game had
to give for them. Everything here is [rewrite design]: the original has one player and no network.

## What was changed

| Part | Change |
| --- | --- |
| Getting up | A Sora who gets up in a party's room (after ten seconds, by a Cure, or taken along to a room of the same world) is not hurt for 120 ticks (`game_over.rs` `UP_SAFE`). Another world's field makes him anew, without them. A duel is as it was: nobody gets up in it |
| `damage_scale` | It rounded down, so a hit of 1 did nothing at any percent under 100. It rounds to the nearest now, and a hit that did something does at least 1 unless the percent is 0 (`mod_rules.rs`) |
| `travel_program`, `area_programs` (host API 1.21) | A room is entered by the map, battle and event programs named, and the field says which its room runs. A player who followed the host came in by his own programs until now: another map, and no mission in a boss's room. From the world map the landing takes them too |
| `net` over a VPN, `net_vpn_ip` (host API 1.21) | Hamachi (25.x), Radmin VPN (26.x) and Tailscale (100.64.0.0/10) are reached and heard, only while a packet to one would leave from this PC's own address in that range and a packet to the internet from another. Which it is the system says (a UDP connect, which sends nothing), four times a second. Anywhere else they are refused as before |
| Taking a room over | A boss in its death when the game that ran it left stands again with 1 HP, unless its mission was over: its script had yet to end the fight (`shared_left.rs` `stand_again`) |
| The enemies' message | Worn parts have room kept for them, so the fullest room is told whole (it was told with no enemies). An object left out of one message keeps what struck it. HP below none is none |
| What a guest gets | EXP at once, wherever he is; prizes and the room's signals once he is in the room, while they are still said. They were taken off the list on his way there and lost |
| What moves a guest | A boss's pull is of its tick and does not add up while his field stands still. No move, jump or place from another game is longer than 1000 a tick or further than 100,000 out: the walls are swept in steps of his own width, so a broken number froze his game |
| Who lies there | takes no command. Drive, a spell, an item or a summon chosen in the command menu stood a knocked-out player up in the middle of a round (`room_simulate.rs`, `Player::cast`) |
| `travel_cancel`, `story_on` (host API 1.21) | A travel the game keeps behind a menu or another load is taken back, so nobody is sent on long after it was right. A mod is told a story game from the sandbox: the mod's boss rush would set a story's flags |
| The end of the game | The mods are ended wherever it is closed, on the title and the world map too, and what a mod sends then is not of its last tick's share (`host.rs`, `code_mods` `end`). The others waited twenty seconds for a player who had gone. A field that hands over to another world exits the same way: `stop_on_exit` now looks after `catch_exit` has taken that |
| His own room | A mod's Hide, with no party, no longer stops the room's own belts |

The VPN part goes against burba's answer of 2026-12-21, which kept those ranges out. The list
agreed to on 2026-12-23 named it. It is a commit of its own (09c97ec6). Taking it back also needs the
mod built again without `vpn_ip` (`this_pc` in its `party_menu.rs`): the game refuses a mod that uses
a function it does not have.

## Checks

| Check | Result |
| --- | --- |
| All unit tests of `code_mods` (58), `main` (96) and `player` (8) on the last commit of this task | PASS |
| `api-tour`, which names every function of the API, checked for wasm | PASS |
| A knocked-out player who chooses Drive or Cure | NOT RUN: by reading only, no test stands a whole Sora up |
| `cargo clippy -D warnings` on `code_mods` and `player` with their tests | PASS |
| The same on `main` with its tests | FAIL: four findings, none in a line of T1570 or T1571: `test_room/boss.rs:60` and `test_room/party_bodies.rs:257` (a very complex type), `test_room/reaction_command.rs:585` (a struct update with no effect), `world_map/made.rs:222` (a closure with nothing to put off). They are on local main too and were left to the threads that work in those files |
| Getting up under an enemy's blows, in the game | NOT RUN |
| A guest entering a boss's room by the host's programs, in the game | NOT RUN |
| Two PCs on a VPN | NOT RUN |

## Uncertainty

- The two seconds are a choice, not a value of the game.
- The other VPNs' ranges (ZeroTier's and most of WireGuard's are private ones) worked before and
  were not tried.
- A room's three programs do not carry what a flag changes in the room afterwards.

## Verdict

PASS at unit level; no run of the game. Next: one game with a stand-in guest who follows into a
boss's room.
