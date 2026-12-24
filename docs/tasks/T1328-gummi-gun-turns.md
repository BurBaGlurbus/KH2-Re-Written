# T1328: Gummi gun models turn with the view (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1326 (the field's view modes), T1315 (turning parts). |
| **Build/source identity** | local main after b3eb4751; installed Steam KH2FM PC exe, selected source validated at the runs. |

## What the executable does

- The gun constructor FUN_140201140 sets +0x5a0 for some objects:
  - bit 1 (the whole part turns) for 0x1ee, 0x1f1 and 0x1f4;
  - bit 2 (bone 5 turns) for 0x1ef, 0x1f2 and 0x1f5.
- Its other guns never turn: 0x1ed, 0x1f0, 0x1f3, 0x1f9 and 0x1fa.
- Each frame FUN_140202bd0 (whole part) or FUN_140202920 (bone) does the following:
  - It tries the quarter turns `i` = 0..3, each `rot_y(i·π/2)` applied first to the base matrix.
  - It takes the first turn whose forward is within 10° (DAT_1405b2300, an acos by FUN_1402182e0) of the field mode's
    direction, and blends its matrix 0.3 of the way there (FUN_140217d40, DAT_140623a28).
  - The forward is the part's −Z through its matrix (DAT_1405abfd0). For a bone gun it is the bone's +X
    (DAT_140623cb0), through the bone and then the part.
  - The directions are +Z, −X, −Z and +X for modes 0 to 3, for a main-ship gun.
  - With no match the gun keeps its turn.
- FUN_14013f900 is `v · M` in row-vector order.

## Changes [Rewrite]

`main::gummi_flight::body`:
- `spin` marks the six turning guns (whole, or bone 5) with `Spin::gun`.
- `gun_turns` finds each gun's quarter turn per mode from its part matrix (and bone), as above. It is logged at load.
- `PartSpin` keeps each gun's angle. `turn_parts` moves it 0.3 of the way to its mode's quarter turn once per flight
  frame (catching up by frames, so it does not depend on the draw rate).

## Runs

Private run folder `kh2-issues-out/pass-20261215/runs`. Command:
`EXTRA="--plan N" KH2RW_GUMMI_VIEW=700:8000 gummi.sh gqN 690,760`. A Python scan of `gumiblockdata.bin` and
`planinfo.bar` lists the plans that carry these guns: 5 has whole guns, 38 has bone guns.

| Run | Quarter turns by mode (logged) |
|---|---|
| `gq5` | 0x1f4 [0, 1, 2, 3]; 0x1f1 and 0x1ee [0, none, 2, none] (their Y is not the ship's vertical, so they keep their turn in modes 1 and 3) |
| `gq38` | 0x1ef and 0x1f2 [none, 1, none, 3]; 0x1f5 [2, 3, 0, 1] |

- The captures before and after the change to mode 1 show the ship from its side. The non-turning big guns still point
  at the ship's nose.
- Which small gun is which could not be told apart in the captures.

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p main --bins --no-deps: no finding in the changed file. Other threads' files still have four.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The matrix blend is taken as an angle blend about the gun's Y.
- [I] The rotation sense: glam's `from_rotation_y` is taken as FUN_1401aad20's map, as `gummi::rail::axis_rotation`
  takes it.
- [I] The shots still leave along one shared turn (T1326) for every gun. The game fires each gun block along its own
  forward, so guns that do not turn would shoot ahead.

## Verdict

PASS at build and run level for the per-gun quarter turns. Their look is NOT RUN against the game.

## Next

Fire each gun block from its own place and forward (FUN_1401f1b20), so that turned and fixed guns differ.
