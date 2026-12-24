# T817 — `progress_is_second` reads flag 0x102b's word (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T817 |
| **Gate** | G-SCRIPT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 6) |
| **Prerequisites** | T813 (the scripts' progress flags) |
| **Build/source identity** | Steam KH2FM, build 15194255; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): FUN_14039a980 in `%LOCALAPPDATA%\KH2FinalRewrite\research\boss-01\out\d3\`, FUN_14039ac80 beside it.

## Found

0:70 `trap_progress_is_second` (FUN_14041db90 -> FUN_14039ac80) answers `DAT_1409ab5c4 >> 11 & 0xffffff01`. FUN_14039a980 reads the progress flags from DAT_1409ab540, 8 words a world: DAT_1409ab5c4 is word 0x21 (world 4, word 1), and its bit 11 is flag 0x102b, the flag `area::progress` already knows as the second visit's (its 0x102b rule). It answered 0 always.

## Changes

- 0:70 answers from word 0x21 of the progress words the host hands the scripts (T813), with the executable's shift and mask; `enemy::world::progress_word_value`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p enemy --locked` | PASS |

## Verdict

PASS at build level.
