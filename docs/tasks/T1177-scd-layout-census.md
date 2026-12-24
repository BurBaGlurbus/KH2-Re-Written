# T1177 — What the sound banks' layout tables hold: one PointSound per sound, no area layouts (#182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: none (a census); no gate moves. Prerequisites: T472, T522, T823.
Build identity: local `main` at `1aa36b11` plus this probe, Rust 1.99.0 Windows MSVC. Source: the selected Steam
KH2FM build through `ProbeSource`; the install was only read.

Private evidence (outside the checkout): the plain-Ghidra reference list of FUN_14003f810, FUN_14004f860 and the
vtable 0x140619de8 (`issues-pass-20261204\out\lay1.txt`).

## What was left

#182's step 3 asked where an area's sound layout is loaded and what its format is (the `LayoutManager`'s
`AmbientSound`, `LineSound`, `PolygonSound` and the rest), so that a room could place its layout sounds.

## What the install holds

`data` bin `scd_layout_census` (counts only) reads every `bgm/music<NNN>.win32.scd` and `se/se<NNN>.win32.scd` bank
and the offsets header's optional tables:

| Family | Banks | Table +0x10 (layouts) | +0x14 | +0x18 | Layout entries | By type byte (+2) | By size (+0) |
|---|---|---|---|---|---|---|---|
| bgm | 103 | 103 | 0 | 103 | 103 | 3: 103 | 128: 103 |
| se | 426 | 426 | 0 | 426 | 70854 | 3: 70854 | 128: 70854 |

Every sound in every bank has one 128-byte layout entry of type 3, a PointSound, and there is no other kind. These
are the per-sound points the rewrite already models (`audio::spatial`, T522: the PointSound at the emitter, with the
range the game writes over each one's MaxRange, FUN_140046910).

The two constructors #182 named have one caller each (FUN_14003ebe0, FUN_14004eb90) and data references in the engine's
own tables. Nothing in the banks is an ambient, line, polygon or obstruction layout. An area's own sound placement
comes from its `12soundinfo` (T117, T522), which the room already reads.

## Changes

- `data` bin `scd_layout_census`: the counts above. Prints no names or bytes.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p data --bin scd_layout_census --locked -- -D warnings`; `rustfmt --check` | PASS |
| The census on the selected install | PASS (the table above) |
| Banks inside object, event and voice archives | NOT RUN (the census reads only the named bgm and se banks) |

## Uncertainty

- The entries' other fields (past the size and type) were not decoded; only the type byte and size are counted.
- The table +0x18 is in every bank and was not read.

## Verdict

PASS for the census. #182's area-layout step has nothing to place: the banks' layouts are the per-sound points
already built.

## Next

#182: a listening check against the installed game; the system's XAudio2 reverb.
