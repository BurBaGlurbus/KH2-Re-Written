# T1241: The Gummi Ship's body built from its blocks, drawn in the flight (#142, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1241
- Gate: the Gummi flight's look; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass; coordinator's brief: the Gummi Garage, the ship built from blocks)
- Prerequisites: T1232
- Build/source identity: local `main` at `fe8fc6e4` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g56`..`g74`
  (FUN_14052c3e0, FUN_140529ac0, FUN_14052b4e0 and its disassembly, FUN_140528fb0, FUN_14052e820, FUN_1405299a0,
  FUN_140529470, FUN_1405290d0, FUN_140142120, FUN_14013f850, FUN_14013f900, FUN_1401aa7d0, FUN_1401ab220,
  FUN_1402061d0, FUN_1401fa590, FUN_14052e320, FUN_14052e390, FUN_140151c80, FUN_140151cc0, FUN_140151ca0,
  FUN_140151d30, FUN_1402437f0, FUN_1402654f0, FUN_140200650, FUN_140200910, the constants DAT_140623b98,
  DAT_140623bb4, DAT_140623a4c, DAT_1406239f8, DAT_140623eb0, the six direction vectors and the 26-cell table at
  0x140600520) and `files\` (attachdata.bar, gumiblockdata.bin, planinfo.bar, gumiblock tex/knt/clt/pxl, private
  copies); runs `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\s142a`..`s142e`

## What the game does

- FUN_1401fa590 opens the flight's ship. FUN_14052c3e0 reads two files:
  - `gumimenu/attachdata.bar`: 47 block shapes, "at00".."at70";
  - `gumiblock/tex.bar`: its "knt" (the "base" and "user" texture templates), "clt" (128 16-colour CLUTs and one
    256-colour CLUT) and "pxl" (65 4-bit 256x128 pictures and one 8-bit 512x256 picture).
- FUN_1402061d0 builds a body with FUN_140529ac0 for the ship (FUN_140151c80) and its two Teeny ships
  (FUN_140151cc0). The ship select fills those slots (FUN_1402437f0). For the plan's second block list (+0x0a
  entries after the first), FUN_1401e23d0 loads each block's own object.
- FUN_140529ac0 walks the colour groups 0..15. In each group it takes every entry of the plan's first list (+0x08
  entries of 4 bytes at +0xd8) whose group byte (+0xe0 table) matches.
  - The entry's byte 0 is the block's record. A record whose kind (+0x08) is over 3 is skipped. Otherwise its
    shape is the attachdata entry named at +0x3c.
  - The matrix is built in this order:
    - The mirror bits (entry +2, bits 12..14) negate rows 0..2.
    - The turn (entry +1 bits 6..7) adds an offset from the record's +0x28 table, if it has one.
    - Rows 1 and 2 of a turn matrix come from entry +1's bits 3..5 and 0..2, picking from six axis directions.
      Row 0 is their cross product. The block's matrix is the mirror matrix times the turn.
    - The block moves to its cell: the cell number times 10, plus the origin. The origin is 5 - (plan +4..+6 + plan
      +2's nibbles) x 5.
    - A block bigger than one cell (+0x09..+0x0b) also moves by half its turned size, less 5.
  - Each corner is welded (squared distance 0.1 or less) to a corner already stored in the 26 cells around the
    block's cell. The block's own cell then keeps its welded corners.
  - Each of the shape's six sides lays down its strip records, 0x18 bytes each: the corner, the flag, the UV and
    the normal. An odd count of mirrors swaps flags 0x20 and 0x30. Each side also keeps its sorted welded "attach"
    corners as a key.
  - The shape's own list (+0x68) lays down its strip records too.
  - Two sides with the same key face each other. Both get flag 0x10, so they draw nothing.
  - Then the strip is tidied: a corner is dropped when it and the next two draw nothing, and the trailing corners
    that draw nothing go. The strip is cut into VIF packets, one texture (the colour group) per packet.
- FUN_14052b4e0 builds the body's 16 textures. Group `g` takes:
  - the CLUT of the plan's byte +0x12 + 4g;
  - the picture of its byte +0x13 + 4g;
  - the "base" template's first environment: TEX0 PSMT4, 256x128, uploaded as CT32.

  Highwind's groups all use picture 0 with different CLUTs.

## Built

- `gummi::ship_model` (source/game/gummi/src/ship_model.rs) is FUN_140529ac0's geometry, translated from the
  decompile:
  - `build(plan, blocks, shapes)` returns the welded positions and the strip;
  - `Body::triangles` turns the strip into triangles, reading the flags as the map reader does;
  - `material(plan, group)` gives a group's CLUT and picture.
- `main::gummi_flight::body`:
  - It builds the Highwind blueprint's ship [I].
  - It decodes each group's picture through its CLUT (`decode_stored_indices`, 4-bit, CT32).
  - It draws one unlit textured part per group, kept at the ship's place in the rail frame and turned by its bank
    and roll [I].
  - The body is hidden once the ship is destroyed.
- The flight's header notes no longer say the ship is not drawn.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p main --all-targets --no-deps -D warnings` | PASS |
| Highwind's body built off line (temporary example, removed) | PASS. 238 welded corners, 782 strip corners, 458 triangles; extents x -30..30, y -20..10, z -35..30 |
| `s142a`..`s142e`: route 1 level 1 flight, unattended, captures at ticks 300..1200 | PASS at run level. The log says the body was built (same counts). The captures show the ship textured red, orange, yellow and white. It sits at the screen's centre at play's start (tick 660), moves with the unattended stick, and is in its corner by tick 1000 |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] The flown ship is the Highwind blueprint's (item 0xd2). The game flies the one the ship select left in its
  slot, and the select is not built.
- [I] The ship's draw matrix (+0x240) is not traced. The body uses the rail frame's axes at the ship's place, turned
  by bank + roll about the frame's forward axis. FUN_140200650 turns the ship's axes by that sum about its +0x468,
  which is taken as forward. Which end is the nose, and the turn's sign, are not confirmed against the game.
- [I] A 16-colour CLUT is read in its stored order (CSM1, 8x2). Alpha 0x80 is taken as full.
- The body is drawn unlit. Its packets carry normals (y and z negated in the packet), and the game's light on it is
  not traced.
- Not built:
  - the Teeny ships;
  - the second block list's objects (guns, engines and other parts with their own models);
  - the textures' 8-bit layer and "user" template;
  - the opening's fly-in look;
  - the ship's break on destruction.
- The turn offset table holds three entries. A turn of 3 reads past it, into the next record's table, as the exe
  does.

## Verdict

PASS at run level for the body and its textures. #142 and #164 stay open:
- the ship's other blocks;
- the Teeny ships;
- ship select and the editor;
- a check against the installed game.

## Next

The plan's second list's objects (FUN_1401e23d0 by the record's +2 id), then ship select (FUN_1402437f0) so the save's
chosen ship is flown.
