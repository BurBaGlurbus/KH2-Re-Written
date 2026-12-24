# T1315: Gummi ship engines and spinners turn (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode), follows T1314. |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1256 (ship parts drawn), T1314. |
| **Build/source identity** | local main after 2ec10578; installed Steam KH2FM PC exe, selected source validated at every run (source manifest 02). |

## Why

The ship's parts were drawn in their model's first pose and never moved, so propellers stood still.

## What the executable does

- FUN_140232770 builds a part's object by its object id. The RTTI names give the classes: gb::DECOGUMI (base),
  DECOGUMI_GUN, DECOGUMI_LOCKONGUN, DECOGUMI_ENGINE (0x247..0x24e, 0x2b6), DECOGUMI_PHYSICAL (0x25b, 0x25c, 0x26b),
  DECOGUMI_SHOTGUN, DECOGUMI_DRAIN and DECOGUMI_SWORD. Slot 1 of each vtable is its frame step.
- DECOGUMI_ENGINE's step (FUN_14023eba0) reads one bone's matrix (FUN_1401a7950), multiplies a turn of
  `rate * DAT_140717480` into it on the left (`rot * bone`, FUN_14013f850, so the turn is about the bone's own axis)
  and writes it back (FUN_1401a8830). Nothing resets it, so the turn adds up each frame:

  | Objects | Bone | Axis | Rate per frame |
  |---|---|---|---|
  | 0x247, 0x248 | 4 | X | 1.3439 (DAT_1405b64f0) |
  | 0x249, 0x24d | 5 | X | 1.3439 |
  | 0x24a | 2 | Y | -0.3665 (DAT_1405b64f8) |
  | 0x24b, 0x24c | 2 | Y | -0.19199 (DAT_1405b64f4) |
  | 0x24e, 0x2b6 | 2 | X | -0.19199 |

  The axes are FUN_1401aac80 (X, FUN_1401411b0), FUN_1401aad20 (Y, FUN_140141270) and FUN_1401aadc0 (Z,
  FUN_140141320).
- DECOGUMI_PHYSICAL's step (FUN_14023f200) turns the whole part's matrix the same way: 0x25b about Z at 0.5236
  (DAT_1405b50a0), 0x26b about Z at 0.05236 (DAT_1405b22fc), 0x25c about Y at 0.5236 times a value from
  FUN_140206250(0) (not traced).
- The base step (FUN_140229750) only moves a part that has been knocked loose; the engine also starts an effect
  (FUN_1402c6e00) in a state FUN_1401ffe40 / FUN_1401ffdf0 report (not built).

## Changes [Rewrite]

- `gummi_flight::body`: `spin` holds the table above. A part's triangles carried by the turned bone (or its children,
  by their rigid weights) go into a child entity whose transform is `pivot * turn(angle) * pivot^-1`, with the
  bone's bind matrix as the pivot and `angle = rate * flight tick`. Whole-part spinners turn all their meshes.
- `turn_parts` runs after `body::draw`. The load logs each turning part, its corner count, its axis and the middle
  of its turned corners.

## Runs

Private: `kh2-issues-out/pass-20261215/runs`.

| Run | Arguments | Result |
|---|---|---|
| `sp3` | route 1-1, default ship | G_BL200 (0x247) turns 432 corners; bone 4's X axis is (0, 0, -1) through the origin, and the turned corners' middle is (0, 0, -6.8), so the blades turn in place |
| `sp5` | route 1-1, a save that has seen the tips; captures 800, 801 | the Highwind's black blades are at different angles in the two frames, about the same hub |

## Checks

- rustfmt --check on the changed files: PASS.
- cargo build --release -p main --locked: PASS.
- cargo clippy -p main -- -D warnings: BLOCKED (two errors in the data crate, in files this change does not touch).
- Tests: none cover this; the runs are the check.

## Uncertainty

- The direction of the Y and Z turns may be mirrored: the rewrite's model frame and the exe's stored bone frame
  differ by the y/z flip FUN_1401a7950 applies (X turns are the same either way). The Highwind's engines turn
  about X.
- No side-by-side capture against the installed game.

## Verdict

PASS at build and unattended-run level for the turning; 0x25c, the engine effect and the guns' aim NOT RUN.

## Next

The guns' aim (DECOGUMI_GUN FUN_140202bd0, DECOGUMI_LOCKONGUN FUN_140203640), the engine effect, the ship pictures.
