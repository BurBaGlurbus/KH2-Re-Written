# T1348: Damage in no-game-over battles: the special battle scale (#216)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #216; Coliseum rounds (T550-T558). |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | the damage formula (`player::combat::damage_with`), the world work (`trap_worldwork_get`, T550). |
| **Build/source identity** | local main after 75c03b88; installed Steam KH2FM PC exe. |

## What the executable does

- FUN_1403c12f0 (damage) has a term between the difficulty term and the Antiform term:
  - It applies when the damage is above 0 and DAT_142a11400 bit 17 is set. FUN_140430920 (`trap_status_no_gameover`,
    1:317) sets that bit.
  - Then `n = *(FUN_1403f7d80() + 8) + 1`. FUN_1403f7d80 returns the world work at DAT_142ae7cc8, the block that
    `trap_worldwork_get` (1:298, FUN_1404317c0) hands to scripts. +8 is a word that only scripts write, through that
    address.
  - With n above 1:
    - On a player-class target (FUN_1403ba720) with obj+0x6c8 bit 7, the controlled leader, the damage is `n` times
      smaller, but at least 1.
    - On any other target, enemies and party members included, it is `n` times larger.
- FUN_1403c10e0 applies the same term to a value its caller passes. It is reached only through a function pointer
  (DATA references at 0x142bb76c8 and in the exception tables); that caller is not traced.
- DAT_142a11400 is one status word for the whole game. FUN_1403abab0 clears it.

## What changed

- `player::combat`:
  - `battle_scale(damage, scale, leader)` is the term.
  - `TargetState` gains `leader` and `battle_scale` (1 = off). `damage_with` applies the term after the difficulty
    term and before Antiform, as the exe orders them.
- `enemy::world`:
  - `battle_scale(teamwork, on)` gives world work word 2 plus 1 while the status is on.
  - `set_no_gameover` is the copy of the mission's bit that every object's damage reads. The rewrite keeps a status per
    script; the exe keeps one word.
  - `World::battle_scale` serves the script enemies' damage.
- Hits on Sora (`enemy_battle_hits`, `room_enemy`) pass `leader: true`, and hits on party members (`party_room::hits`)
  pass `leader: false`. All of them take the scale from the fighters' world work.
- `boss::mission_tick` copies the mission's bit each tick. Leaving the place, with its mission, clears it.

## Checks

- `cargo clippy -p player -p enemy -p main --lib --no-deps --locked`: no findings in the changed code. Four warnings
  remain in code outside this change.
- rustfmt on the changed files: PASS.
- A Coliseum run: NOT RUN. Which cup scripts write world work +8, and to what, is not listed yet. Without such a
  script the scale stays 1, so nothing changes.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The mission's script world and the fighters share one world work (`enemy_script::fighters_teamwork`), as the
  Coliseum's points already assume.
- [Not built] FUN_1403c10e0's caller.

## Verdict

PASS at build level; NOT RUN in a cup.

## Next

- List the cup scripts that write world work +8.
- Run that round and compare a hit with the installed game.
