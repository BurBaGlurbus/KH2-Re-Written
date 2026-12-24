# T1336: Gummi ship attack and ability parts scale shot damage (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1314 (the flown ship's blueprint), T1330 (gun blocks), T1335 (bomb guns). |
| **Build/source identity** | local main after 6b8333ba; installed Steam KH2FM PC exe, selected source validated at the runs. |

## What the executable does

- FUN_140214190 is an enemy taking a player shot. When the enemy can be hurt, it takes the shot's damage (+0x18).
  For record kinds 4 and 7..9 it multiplies by the tick. It then multiplies by FUN_1401ffb20(ship, kind) and
  subtracts the result, truncated to an integer.
- FUN_1401ffb20 picks one sum of the ship's numbers (ship +0x570) by the record's kind:

  | Record kind | Function | Sum |
  |---|---|---|
  | 1, 4, 9 | FUN_140226000 | +0x10 + +0x14 + +0x18 |
  | 2, 3 | FUN_140225f80 | +0x10 + +0x14 + +0x1c |
  | 7 | FUN_140226040 | +0x10 + +0x14 + +0x20 |
  | any other | FUN_140225fc0 | +0x10 + +0x14 |

  The factor is `sum / 100 + 1` (DAT_140623be4, DAT_140623a80), kept within 0.1 (DAT_1406239f8) and 10
  (DAT_140623bb4).
- FUN_1401fb8b0 fills those numbers from the flown blueprint:
  - +0x10 by FUN_140225d20 with FUN_14052f960: each block's `decogumiparam` record (FUN_140528c90, by kind) adds its
    short at +8. Ship select shows this sum as its fifth stat.
  - +0x14 is never added to by the ship-number functions (0x140225c80..0x140226700).
  - For each ability block (FUN_14052de60's count, FUN_14052de00: the block's +0x32), FUN_1402064c0 finds its
    `gumibattle/abilityparam.bin` record (FUN_140206500 loads it; 0x20 bytes from +8, the id at +0). The record's
    shorts are added: +8 to +0x18, +0xa to +0x1c, +0xc to +0x20 and +0x12 to the float at +0x48 (FUN_140225ce0).
    +0x48 is the prize pick-up reach. The other shorts go to +0x30, +0x34, +0x38, +0x3c, +0x40, +0x44 and +0x4c.
- The installed `abilityparam.bin` has 14 records. Ability 137 adds 30 to kinds 1/4/9, 138 adds 30 to kinds 2/3 and
  139 adds 30 to kind 7. Ability 120 adds 40 to the pick-up reach.

## What changed

- `gummi::blueprint::Ability`, `read_abilities` and `Plan::ability_sums`: the abilityparam records and the sum of
  the flown ship's ability blocks.
- `gummi::ship::damage_factor(attack, sums, kind)`: FUN_1401ffb20.
- The flight takes the ship's attack (ship select's fifth stat) and its ability sums from the flown blueprint. Each
  gun's damage is multiplied by the factor for its record's kind and truncated, once at the start (the numbers do not
  change in flight).
- The pick-up reach was the blocks' `decogumiparam` +0x12 sum (T1314). It is now the ability blocks' abilityparam
  +0x12 sum, as FUN_140225ce0 is called only from that loop. `data::gummi_table::blueprint_stat`'s comment no
  longer names +0x12 as the reach.

## Runs

Release build of the rewrite, private run folder outside the checkout, route 1 level 1 with `--plan N`.

The start lines (12 s runs) give each ship's attack, ability sums and gun damages:

| Ship | Attack | Ability sums | Factor (kinds 1/4) | Gun damage before -> after |
|---|---|---|---|---|
| plan 0 | 20 | all 0 | 1.2 | spread guns 35 -> 42 |
| plan 8 | 9 | all 0 | 1.09 | bomb 15 -> 16, spread 35 -> 38 |
| plan 38 | -45 | all 0 | 0.55 | single 53 -> 29 |

Full flights (timeout 220 s), against T1335's runs of the same build without the factor:

| Run | Ship | Hits | Destroyed | Score |
|---|---|---|---|---|
| bf8 (T1335) | plan 8 | 815 | 131 | 43883 |
| dg8 | plan 8 | 758 | 134 | 43963 |
| bf38 (T1335) | plan 38 | 644 | 200 | 57723 |
| dg38 | plan 38 | 990 | 183 | 53813 |

Plan 38's weaker shots need more hits for fewer kills; plan 8's slightly stronger ones kill a few more.

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p gummi -p main --bins --lib --no-deps: no finding in the changed files. Other threads' files still have four.
- A ship with ability blocks flown: NOT RUN (none of the stock plans flown here has one).
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] +0x14 is taken as 0: no writer was found among the ship-number functions, but a write from elsewhere through
  a computed address was not ruled out.
- [I] The factor is applied when the guns are built rather than at each hit. This gives the same result while the
  tick is 1.
- [U] The enemies' hurt flags (bits 1, 2 and 3 of +0x470) are not checked here.
- [U] What the other ability numbers (+0x30..+0x4c) and the flags (abilities 131, 144) do.

## Verdict

PASS at run level; NOT RUN against the game.

## Next

The missile guns 0x1f9/0x1fa (record kind 3, lock-on target DAT_140af8070 picked by FUN_140219900). Then the other
ability numbers.
