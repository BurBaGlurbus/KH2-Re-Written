# T1331: The enemy variants no tour had run, each run in its own room

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (coverage of the roster; no gate moves). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | T1321-T1329; the area enemy tour (`--enemy-combat-tour`, `KH2RW_AREA_ENEMIES=1`). |
| **Build/source identity** | local main at e78884fc (release build of the private tree); installed Steam KH2FM PC exe, selected-source validated at each run. |

## Steps

1. `boss_placements` (data example) found each variant's room; `ard_sets` and a private reader of its `btl` / `map`
   records found the programs that place its set.
2. One run per room, 1800 ticks, `KH2RW_AREA_ENEMIES=1 KH2RW_ENEMY_BOSSES=1 KH2RW_TOUR_SORA_HP=999
   KH2RW_RC_PRESS=*`, with `--enemy-combat-tour`. Configs `.local/test-room/enemy1to1-v-<room>.json`; logs and
   captures in the thread's private run folder (`v-<room>`).

## Runs

| Variant | Room, program | Result |
|---|---|---|
| F_NM080 | nm09, map 55 | Made and running (`idle`); it drops 665 from its placed height onto the Toy Factory belt and rides it. No fault. |
| EH_G_EX120 | eh22, btl 72 | 10 made, all beaten (the dragon's gauge enemies, T920). No fault. |
| M_EX130_AL | al14, btl 111 | Made, `appear` then `come_on_wait`. No fault. |
| B_EX210_EH | eh24, btl 71 | Made, `card_atk`, beaten. No fault. |
| F_WI000 | wi06, btl 56 | 2 made, both `fire_dead` (beaten). No fault. |
| B_MU130 | mu08, btl 79 | Placed twice (x = ±3338) but has no object script, so it stays a still room actor. |
| B_HE110, M_EX660_AL, M_EX800_RAW, F_WI310, M_EX600_LC | he18 171, al14 111, dc00 64, wi03 53, tr02 63 | Assets read, never made in 1800 ticks (a later wave, a script's summon or the race's start). |
| N_AL070_BTL | al14, btl 10 | NOT RUN: the test room refuses al14 entrance 0 (no player spawn there). |

No run reported a script fault or an unsupported trap. Every room's verdict passed but tr02's, whose rejections are
the Light Cycle track's own objects (`light_cycle_race`).

## Checks

- Script faults, unsupported traps, non-finite places in the ten runs: PASS (none).
- The five variants never made, N_AL070_BTL, and B_MU130's behaviour in the game: NOT RUN.
- Compared with the installed game: NOT RUN.

## Uncertainty

- Whether B_MU130 does anything in the game without a script (its class alone) was not traced.
- F_NM080's drop onto the belt looks intended (it lands on the belt's height) but was not compared with the game.

## Verdict

PASS for the five variants that ran (no fault); the rest NOT RUN.

## Next

Reach the variants never made: he18's later waves, al14 from an entrance with a player spawn, tr02 once the race
starts, wi03 and dc00 past their opening.
