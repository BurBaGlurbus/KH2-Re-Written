# T851 — Gummi flight: 22 more calls; objects 526, 528 and 529 run (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T851 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 25) |
| **Prerequisites** | T849 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125u` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r25a`, `r25f` (the wrappers);
- `r25c`, `r25d`, `r25q` (the calls' bodies, FUN_1401f26d0, FUN_1401e8140 / FUN_1401e8300 / FUN_1401e8220);
- `r25e.txt` (DAT_140623c48);
- `r25r.txt`, `r25s`, `r25t`, `r25u` (the rail's two matrices, FUN_1401e8a30).

The table is `research\issues-20261102\gummi142\fly2\traps3.txt`.

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g27`, `g28`, `g29` (`.out` / `.err`, captures).

## What the original does

Table 3 (the gummi objects' calls). Unless noted, each call takes the work area and acts on its object:

| Call | Function | What |
| --- | --- | --- |
| 3:43 | FUN_140228eb0 → FUN_1401f2680 | the weapon's reload: +0x88, and its timer +0x8c, set to v |
| 3:44 | FUN_1402289c0 → FUN_1401fd150 | the player's ship's handle |
| 3:45 | FUN_140226c70 → FUN_1401e7580 | the object goes on the rail's frame (obj+0x1f8 bit 1) |
| 3:53 | FUN_140226db0 → FUN_1401e77c0 | an effect on the object's list (+0x1c8, FUN_1402c6b30); a handle |
| 3:60 | FUN_140226f10 → FUN_1401e7510 | the place (obj+8, w 1) given in the stage's frame (a rail object turns it into the rail's, FUN_1401e8300(·, 0)) |
| 3:61 | FUN_140226f50 → FUN_1401e73d0 | the facing (obj+0x28, w 0) in the stage's frame |
| 3:63 | FUN_140226fd0 → FUN_1401e7640 | the place given in the rail's frame (an object not on the rail turns it into the stage's, FUN_1401e8140(·, 0)) |
| 3:67 | FUN_1402270e0 → FUN_1401e6790 | the facing, in the stage's frame, into the place cell DAT_14072fe50 |
| 3:86 / 3:90 | FUN_140214d40 / FUN_140214d50 | obj+0x470 bit 5 / bit 0 |
| 3:87 | FUN_140215890 → FUN_1401f26d0 | each weapon's fire request taken back (+0x9c bit 0) |
| 3:88 / 3:89 | FUN_140215730 / FUN_140215440 | obj+0x470 bit 4 / bit 9 set |
| 3:113 | FUN_1401e63c0 | obj+0x3dc = DAT_140623c48 / v = −1 / v |
| 3:119 / 3:123 | FUN_140229030 / FUN_1402290d0 → FUN_1401e8220(·, 0 / 1) | a place (w 1) or a way (w 0) in the rail's frame of the frame before (DAT_14072979c) into the stage's, into the place cell |
| 3:162 / 3:163 | FUN_140215420 / FUN_140214e50 | obj+0x470 bit 1 set / cleared |

The rail object (PTR_vftable_140729740) holds two matrices. FUN_1401e8a30 copies +0x1c (DAT_14072975c, the rail's frame) to +0x5c (DAT_14072979c) and then moves +0x1c. So +0x5c is the frame before.

3:43's reload: FUN_1401f0f00 counts it down while a fire is asked and sets it again when none is.

## Changes

- `gummi::script`:
  - the 22 calls;
  - the ship's handle (a work area that holds its own handle, as every gummi object does). 3:66 and 3:69 can name it;
  - `Weapon::reload`, `reload_left`;
  - `State::rate_3dc`;
  - `Frame::on_rail_before`.
- `gummi_flight`:
  - keeps the frame before's rail matrix (`last_matrix`);
  - prints each object still short of calls, with the calls it lacks;
  - logs a script's fault while it runs (`gummi_script_fault`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main -p gummi --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight after 3:43–3:113 (`g27`) | PASS, no third type yet; 526 lacks 3:162 / 3:163, 528 / 529 lack 3:119 / 3:123 |
| The same flight with all of them (`g28`, `g29`) | PASS: objects 512, 526, 528, 529, 784, 785, 842 and 1415 run. Starts 144 → 546 (528: 256, 529: 144, 526: 2). Leaves 121 → 330. Hits 122 → 129. No fault at start or while running (`g29`). |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] 3:45: a rail object's places are kept in the stage's frame here, so it does not ride along with the rail as the original's would.
- [U] 3:53: effects are not built in the flight. It answers 0, as an object with no effect list does.
- [U] 3:113's obj+0x3dc, and obj+0x470 bits 1, 4, 5 and 9: what reads them is not traced.
- [I] 3:119 / 3:123 on the first tick use the current frame, since there is no frame before.
- [U] 529 is not among the models loaded for drawing, so it is not drawn. Why its model did not load was not traced.

## Verdict

PASS for the slice: three more enemy types run.

## Next

#142:
- 847 / 1425 / 848 need 3:126, 3:127, 3:130, 3:131, 3:132 (+3:172);
- 524 needs nine calls;
- 529's model;
- 3:45's rail-relative places.
