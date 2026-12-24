# T1529: Other players and the enemies they run, shown evenly over an uneven network

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1529 |
| **Gate** | none of the roadmap's (the KH2 Multiplayer mod's party, MP-015) |
| **Owner** | Claude for burba (multiplayer thread) |
| **Prerequisites** | T1517, T1518, T1519 |
| **Build/source identity** | KH2RW from local main at 425f3d81 plus this change; the mod's 0.16; no exe reading in this task |

## What it is

burba asked, 2026-12-22, for whatever a public co-op project for the original game could give to
the multiplayer mod. It is GPL-3.0-or-later and this game Apache-2.0: only ideas and notes on the
game's behaviour were taken from a written list of them, its code was neither read nor copied. The
list with a verdict for each is in the mod's MP-015. What follows is the part that belongs in the
game. All of it is [rewrite design]: the original has one player.

## Change

- `shared_clock.rs` (new): when to show what another game said. A clock of this game's own runs a
  tick a tick behind the other's, by as much as the last second and a half of arrivals needed (one
  to six ticks), and makes up a twentieth of its error a tick. With nothing newer a thing goes on
  at its last pace for six ticks, then stands; what it was carried too far is taken back in small
  steps. Never across a room or a warp.
- `other_players.rs`: the other Soras are on it (their own glide before followed the newest state).
- `shared_enemies.rs` (format 9): the message is now parts of at most 1,152 bytes, each of use
  alone, with a list of who is there: an enemy is gone when the list says so, not when a packet
  was lost. Up to 24 enemies a tick, those longest untold first; far ones that did not change
  every other tick. Late parts fill in what has not been shown yet. Motions blend into each other
  as they do in the game that runs them, flinches too.
- `shared_cues.rs` (new): the sounds, looping sounds, voices and effects their scripts start,
  numbered, said several times and played once, at the tick they belong to. The sounds of their
  motions and the sounds of hits on them are played from this game's own files.
- Who they go after: another player only when he is 300 nearer; a boss not in the four seconds
  after it chose, nor in the two after its attack reached him.
- `other_players::raised` (untested): a Sora who is down gets up when another player's Cure reaches him, or
  his item for the whole party, with what it heals and no less than half. Standing players are not
  healed by it: not asked for.
- `code_mods`: `enemies_show` can be called several times a tick and keeps the order.
- Test aid `KH2RW_TOUR_SHARED_TRACE=1`: each tick's places of what is shown for others.

## Checks

| Check | Result |
| --- | --- |
| Unit tests of the shared parts, 34 and 1 (a network that delays, reorders, loses and holds back; a full crowd in parts; cues once each; targets) | PASS |
| `cargo clippy` on `main`, `code_mods`, `player`; `rustfmt --check` on the touched files | PASS for the touched code |
| One real game as host, a stand-in guest | PASS: 2,110 ticks of enemies told, none missing, biggest packet 1,113 bytes, about 12 kB a second; the stand-in's hits were answered |
| One real game as guest, a stand-in host over a fake network (15 ms, up to 50 more, 2% lost, held 90 ms every 4 s), the PC busy with other builds | PASS for the places: half were exactly where the host had them, 95% within 1.5 units, the worst 8.3 (914 places); as even as in the host's own game (0.56 and 0.56). FAIL for the wait, see below |
| The same run after the wait was fixed | NOT RUN: stopped at burba's word; the fix is unit tested only |
| A downed Sora got up by another player's Cure or item (`raised`) | NOT RUN, and no unit test |
| Full test suite | NOT RUN (project rule) |
| Two real games together, a real LAN or Wi-Fi, three or four players | NOT RUN |

A simulated minute of a running Sora, old way and new (unevenness: how much one tick's step
differs from the last, in units; a jump is a change over 9):

| Network | Unevenness | Jumps in 55 s | Ticks behind |
| --- | --- | --- | --- |
| Wired | 0.20 to 0.20 | 0 to 0 | 1.0 to 2.0 |
| Wi-Fi with 3 ticks of jitter, 2% lost, short stops | 4.85 to 0.22 | 406 to 6 | 1.9 to 4.4 |
| Bad: 6 ticks of jitter, 8% lost, longer stops | 5.42 to 0.22 | 559 to 3 | 5.1 to 9.6 |

The first guest run found a fault: after a long frame of this game everything counted as late, and
the enemies were shown up to 15 ticks behind for a second and a half. The clock now goes by the
usual fast arrival and not the single fastest (`a_long_frame_of_this_game_costs_no_wait`).

Evidence: private run folders `h1`, `g1`, `g2`.

## Uncertainty

On a wired network everything is shown one tick later than before. How it looks to the eye over a
real Wi-Fi is not known. The 300 units and the seconds are the listed project's notes, not the
exe's.

## Verdict

PASS at unit level, and at one-game level for all but the last fix of the wait and `raised`, which are
NOT RUN. Next: those two, then a real game of two over a home network.
