# T1252: The Gummi Ship's parts with models of their own, drawn on its body (#142, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1252
- Gate: the Gummi flight's look; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass; coordinator's brief: the Gummi Garage, after the body)
- Prerequisites: T1241
- Build/source identity: local `main` at `f689762f` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g75`..`g82`:
  - FUN_14052e390, FUN_14052e320, FUN_1401e23d0, FUN_1401e2050, FUN_140205c20, FUN_140205f90, FUN_140205fa0;
  - FUN_14052e360, FUN_14052e3a0, FUN_14052e940 and its disassembly (DAT_140623bb4 = 10, DAT_140623c80 = -5,
    DAT_140623a4c = 0.5, DAT_140623b98 = 5);
  - FUN_14052fc70, FUN_14052e420, FUN_14052cd40, FUN_1401e2320, FUN_140232770, FUN_140229e90, FUN_140229ea0,
    FUN_140229eb0, FUN_1401fab30, FUN_14013fcc0, FUN_1401aa7d0, FUN_1402566b0, FUN_14052e860.

  Runs: `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\s142f`..`s142j`.

## What the game does

- FUN_1402061d0 loads the plan's second block list:
  - the +0x0a entries after the first list's +0x08;
  - each is loaded with FUN_1401e23d0 by its record's +0x02, an object id of `50gumientry.bin`.
- FUN_1401fab30 makes each part with FUN_140205c20:
  - FUN_140232770 makes the object by its id: guns 0x1ed..0x1fa (FUN_140201140), and others.
  - FUN_140229e90 sets the part's place on the ship from FUN_14052e940's matrix.
  - When FUN_14052fc70 finds an odd count of mirrors, FUN_140229ea0 turns the part's faces round.
  - FUN_14052e420 gives the part its colour group's texture entry (FUN_14052cd40 on the body, kept at +0x270).
- FUN_14052e940 builds the part's matrix:
  - The turn rows come from entry +1's bits 0..5 (FUN_1402566b0).
  - The mirror bits (entry +2, bits 12..14) scale rows 0..2.
  - The place is:
    - the cell (x|y<<4|z<<8) times 10;
    - plus half of the turned size (+0x09..+0x0b times 10, taken absolute);
    - plus the turn offset of bits 6..7 (the record's +0x28 table), turned;
    - plus (plan +0x02's nibbles) x -5;
    - less (plan +0x04..+0x06) x 5.
  - It places a block the same way the body's builder does (T1241).
- The parts' archives (`obj/G_BL*.mdlx`) hold a model and no texture. Each wears its colour group's texture.

## Built

- `gummi::ship_model::parts(plan, blocks)` gives each part:
  - the object id;
  - the FUN_14052e940 matrix;
  - the colour group;
  - whether it is mirrored.
- `main::gummi_flight::body` reads each part's model with no texture:
  - the type-4 entry, through `model_from_payload`;
  - its UVs through `read_uv_routes` (the integer-truncated profile);
  - its bind pose.
- It draws each part as a child of the ship's holder, at its matrix (y and z negated on both sides, as the body's).
  Each part carries its colour group's texture, unlit. A mirrored part is drawn from both sides.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p main --all-targets --no-deps -D warnings` | PASS |
| `s142f`..`s142h`: why the parts did not load | Found. The archives have no type-7 texture entry, so the textured reader refused them |
| `s142i`, `s142j`: route 1 level 1 flight, unattended, captures at ticks 660..900 | PASS at run level. Highwind's 7 parts draw on the body: G_BL101, G_BL200 x2, G_BL509 x2, G_BL500 and G_BL503. The two G_BL200 propellers sit at the body's back. The guns and the wing parts are at their cells |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] The parts are drawn in their bind pose. Their motions and the objects' own rules (guns turning, propellers
  spinning) are not built.
- [I] The colour group's texture is taken as the part's whole texture, the 4-bit 256x128 picture the body uses. The
  game's use of +0x270 in the part's draw is not traced.
- The G_BL200 propellers draw dark. That may be the group's colours or the part's UVs. It is not compared with the
  game.
- The flown ship is still the Highwind blueprint's (T1241).

## Verdict

PASS at run level for the parts' place and models. #142 and #164 stay open:
- the Teeny ships;
- the parts' motions;
- ship select and the editor;
- a check against the installed game.

## Next

Ship select (FUN_1402437f0 fills the slot FUN_140151c80 reads), so the save's chosen ship is flown.
