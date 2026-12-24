# T1330: Each Gummi gun fires from its own place (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1326 (field modes), T1328 (gun turns). |
| **Build/source identity** | local main after 67e2a1eb; installed Steam KH2FM PC exe, selected source validated at the runs. |

## What the executable does

The gun factory FUN_140201140 gives each main-ship gun part gun blocks through FUN_140203330. Each block starts with:
- its position at the part's origin and its direction;
- the part's missile record (FUN_1401f0290);
- the part's decogumiparam attack (s16 +6) as its damage;
- a burst of 2 shots, 6 frames apart (FUN_1401f2620, DAT_140623b9c).

| Object | Missile | Blocks: direction (row vector, from (0, 0, -1)) |
|---|---|---|
| 0x1ed, 0x1ee, 0x1ef | 5, 6, 7 | one, along -Z |
| 0x1f0 | 8 | two: turned +10° and -10° about Y (DAT_1405b2300, DAT_1405b53a8) |
| 0x1f1 | 8 | three: the first tipped -15° about X (DAT_1405b53ac), each next one turned 120° about Z (DAT_1405b50a8) |
| 0x1f2 | 8 | four: the first turned 20° about Y and then 45° about Z (DAT_1405b22ec, DAT_1405b402c), each next one 90° more about Z (DAT_140623ab0) |

- 0x1f3..0x1f5 make another block class (FUN_1401f07c0: missiles 9, 10 and 11, bursts 14/2 and 36/1). 0x1f9 and 0x1fa
  use FUN_1402031d0 (kinds 0x47/0x48, missiles 12 and 13).
- On a main ship, FUN_140202bd0 sets each block's flag 0x100 (FUN_1401f2590), checked with FUN_140229d00.
- With that flag, FUN_1401f1b20 places the muzzle at the part's origin through the part's matrix. The direction is
  the block's own direction through the field's matrix (FUN_1401e9200 on FUN_1401e98a0), normalised and reversed
  (FUN_14013fcc0 by -1).
- The fire button triggers every block (FUN_1401fd040 → FUN_1401fbbd0).
- FUN_1401411b0, FUN_140141270 and FUN_140141320 are the right-handed X, Y and Z turns.
- FUN_1401aad20 and FUN_1401aadc0 multiply the turn on the right of the current matrix (FUN_14013f850), so the Y turn
  applies before the Z turn.

## A correction to T1328

- The bone-gun aim FUN_140202920 turns by Y (`i·π/2`) and then always by Z (π/2): the register XMM6 holds
  DAT_140623ab0, which the decompile hid.
- It reads and writes the bone through FUN_1401a7950 and FUN_1401a8830, which negate the y and z columns.
- With no match it blends back to the bone's own matrix.
- With the twist, bone guns 0x1ef and 0x1f2 find a turn in all four modes; without it they found one in two.
- The model turn is now a slerp toward the target turn. [I] The exe blends the matrices.

## Changes [Rewrite]

- `gummi::ship::gun_blocks`: the table above.
- `main::gummi_flight` holds `GunBlock`s, one per block of the plan's single and spread guns. Each has its place, its
  missile record, its part's attack and its own burst. Each fires from the ship plus its place, along the field-turned
  reversed direction. The old shared gun and its separate turn are gone.
- [I] A ship with no single or spread gun keeps one record-5 stand-in gun at its middle, as before. Its other guns'
  block kinds are not built.
- `main::gummi_flight::body`:
  - `ShipBody::guns` lists the gun parts' places.
  - The bone guns' turn includes the Z twist.

## Runs

Private run folder `kh2-issues-out/pass-20261215/runs`. Command:
`EXTRA="--plan N" KH2RW_GUMMI_VIEW=700:8000 gummi.sh gsN 760,1100`. Each run lasted to tick 9582.

| Run | Gun blocks logged | Hits (`gummi_hit`) |
|---|---|---|
| `gq5` (before) | one stand-in | 58 |
| `gs5` | 0x1f1's three at (-35, 10, 10); 0x1ee's one at (35, 10, 10), damage 41 | 140 |
| `gq38` (before) | one stand-in | 58 |
| `gs38` | 0x1ef's one at (-30, -15, -10), damage 53; 0x1f2's four at (30, -15, -10) | 183 |

Turns logged in `gs38`: 0x1ef [0, 1, 2, 3], 0x1f2 [0, 1, 2, 3], 0x1f5 [none, 3, none, 1].

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p gummi -p main --bins --no-deps: no finding in the changed files. Other threads' files still have four.
- The shots' look in the captures: NOT RUN. The shots are too small to tell apart.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The field's matrix is read as the field turn's `to_rail`.
- [I] The ship's bank and roll are left out of the muzzles, as for the body.
- [I] A bone gun's model turn is the target rotation in the bone's own space, with the y/z flip only in the aim test.

## Verdict

PASS at build and run level. The look and the comparison with the game are NOT RUN.

## Next

The lasers (0x1f3..0x1f5, FUN_1401f07c0) and the side guns (0x1f9/0x1fa, FUN_1402031d0).
