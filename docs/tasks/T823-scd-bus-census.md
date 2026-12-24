# T823 — The install's sound banks by bus; bus-1 sound effects keep playing under a menu (#182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T823 |
| **Gate** | G-AUDIO, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 9) |
| **Prerequisites** | T815 (bus 1 and the menus' pause) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125d` |

Private evidence: T815's (FUN_140138e80 and the music stream list DAT_140713470).

## What the census found

A new probe, `data` bin `scd_bus_census`, reads `bgm/music<NNN>.win32.scd` and `se/se<NNN>.win32.scd` for NNN 0..999 and counts each bank's sounds by the bus their header names. It prints counts only. 529 banks:

| Family | Bus | Sounds | Banks | Bank numbers |
| --- | --- | --- | --- | --- |
| bgm | 1 | 103 (all music, attribute bit 5) | 1 | 9999 |
| se | 1 | 5486 | 298 | 0..=999 |
| se | 2 | 58764 | 160 | 0..=999 |
| se | 4 | 82 | 5 | 0..=997 |
| se | 5 | 167 | 17 | 0..=998 |
| se | 6 | 80 | 14 | 2..=20 |
| se | 7 | 13 | 9 | 4..=19 |
| se | 8 | 6262 | 268 | 200..=594 |

None of these banks names bus 3: Voices are in the voice files, which this census doesn't read.

## Changes

- T815 counted a clip on bus 1 as music for the menu's pause: halved in mode 2, stopped in mode 1. Bus 1 mostly holds sound effects, though. FUN_140138e80 pauses buses 2, 3 and 5..8, and halves or stops only the music streams on its list.
- The mixer now ducks or stops only the music keys (the room's music streams). A bus-1 sound still takes the BGM volume, and it keeps playing under a menu.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p audio -p data --all-targets --locked` | PASS |
| `scd_bus_census` on the install | PASS (the table above) |
| Listening check against the installed game | NOT RUN |

## Uncertainty

- [U] The voice banks' buses, and the banks inside object and event archives, were not counted.
- [I] The room's music keys stand for the exe's stream list.

## Verdict

PASS.

## Next

#182: the voice and archive banks' buses, and a listening check.
