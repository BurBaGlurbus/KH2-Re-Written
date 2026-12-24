# T1178 — No cutscene motion holds a face range trigger (#202)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: none (a census); no gate moves. Prerequisites: T987, T992, T993.
Build identity: local `main` at `e32219f4` plus this change, Rust 1.99.0 Windows MSVC. Source: the selected Steam
KH2FM build through `ProbeSource` (`verify_full_source`); the install was only read.

Private evidence (outside the checkout): the census output `%USERPROFILE%\kh2-issues-out\pass-20261204\texranges.txt`.

## What was left

#202 (from T987) kept open "the face range trigger in a scene that has one": the event player builds range trigger
0x17 (a motion asks a texture animation in place of the idle one, FUN_14040d810 → FUN_1403cd890), but no run had
played a scene with one.

## What the install holds

`event_census --texture-ranges` reads, for each of the 951 events in the install's ARDs, every motion its actors load
or play (`anm/us/<dir>/<actor>/<file>.anb`, the path the event player reads), and counts each range trigger by id:

| Events | Motions read (per event) | Range triggers by id |
|---|---|---|
| 951 | 21896 | 0x04: 7; no other |

No event motion has a range trigger 0x17. The reader finds range records in these files (the seven 0x04), so the
count is not a read failure. The faces in scenes come from the event's own texture animation records, which T987 built.
The range trigger 0x17 is a field motion's (Sora's, T992), and runs in rooms.

## Changes

- `data` example `event_census`: `--texture-ranges` lists the events whose motions hold range trigger 0x17 and prints
  the range triggers by id.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p data --example event_census --locked -- -D warnings`; `rustfmt` on the file | PASS |
| The census on the selected install | PASS (the table above) |

## Uncertainty

- A motion that an event names but the install lacks under that path is skipped without a count. 21896 were read.

## Verdict

PASS. #202's face-range item has no scene to run: no event motion holds one.

## Next

#202: the sync and subtitle reports, which need the scene, the moment, the frame rate and the direction of the error.
