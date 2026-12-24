# T816 — The battle state holds while a limit runs (#163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T816 |
| **Gate** | G-BATTLE, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 6) |
| **Build/source identity** | Steam KH2FM, build 15194255; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\bs`, `bs2.txt`, `bs3` (FUN_1403ab6f0, FUN_1403d8ad0, FUN_1403c5bd0, FUN_1403c5440, FUN_1403d8a90, FUN_1403d83e0).

## Found

#163 listed FUN_1403d8ad0 and FUN_1403c5bd0, "the conditions feeding the battle state FUN_1403ab6f0", as untraced.
- FUN_1403ab6f0 (with the player able to fight, outside battle mode 2): the state's target is 1 when FUN_1403d8ad0, else when an enemy set +0x10000 this frame, else FUN_1403c5bd0.
- FUN_1403d8ad0 is `DAT_142a24cc0 != 0`. Every reader and writer of DAT_142a24cc0 is in the limit manager (0x1403d8240-0x1403d8cf0: FUN_1403d8a90 clears it, FUN_1403d83e0 ends a limit with its partner slots, FUN_1403d8cf0 is trap 2:50's limit camera): it is the running party limit.
- FUN_1403c5bd0 walks a list at DAT_142a23a70 (object handle, a timer, next) for a live object whose class has bit 14 (party) and not bit 22 (summon). FUN_1403c5440 empties the list (with FUN_1403e1410 / FUN_1403e1510 on each object) as an event starts (FUN_1403bf8f0). What fills it was not found.

## Changes

- `test_room::room_music::battle_target` (the room's FUN_1403ab6f0 target, which the music and the Drive gauge read) is battle while `Game::party_limit` runs.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --locked` | PASS |
| A party limit far from enemies in a run | NOT RUN |

## Uncertainty

- [U] FUN_1403c5bd0's list (DAT_142a23a70): what adds to it.

## Verdict

PASS for one of the two terms at build level.
