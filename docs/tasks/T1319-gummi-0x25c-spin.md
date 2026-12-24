# T1319: The 0x25c Gummi part turns (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1315 (spinning parts). |
| **Build/source identity** | local main after 738c5f62; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

- gb::DECOGUMI_PHYSICAL's step (FUN_14023f200) turns object 0x25c about its own Y axis (FUN_1401aad20). Each frame it
  turns by the frame time × DAT_1405b50a0 (π/6) × the float at +8 of FUN_140206250(0).
- FUN_140206250(k) searches DAT_140af0780's records (count at +4, 0x20-byte records from +8, key at +0) for key k.
  DAT_140af0780 points at DAT_140af07c0, which FUN_140206280 fills from `gumibattle/systemparam.bin` at the flight's
  start (FUN_1401e1ab0).

## Changes [Rewrite]

`gummi_flight::body`:
- `system_rate` reads record 0's float from `gumibattle/systemparam.bin`;
- `spin(0x25c)` turns the whole part about Y at π/6 × that value;
- `spin` and `part_models` take the value.

## Runs

| Run | Result |
|---|---|
| `sy1` (private run folder) | `Gummi systemparam: 2 records, record 0's rate 1`, so 0x25c turns 30° a frame, as fast as 0x25b. |

## Checks

- cargo build --release -p main --locked: PASS. cargo clippy -p main --bins --no-deps: no finding in the changed file.
- A flight with a 0x25c part: NOT RUN (the test ships carry none).
- Compared with the installed game: NOT RUN.

## Uncertainty

- Whether something else changes record 0 during a flight was not searched: only the loader writes the table's
  pointer.
- The Y turn's direction carries T1315's mirroring note.

## Verdict

PASS at build level; the turn itself NOT RUN.

## Next

A blueprint with a 0x25c part, to watch it turn.
