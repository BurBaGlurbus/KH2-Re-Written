# T882 — Light Cycle: leaning the stick only on the swing press, tried and dropped (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T882 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 36) |
| **Prerequisites** | T880 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126f` (no code change kept) |

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\cyc-e.*` (as T880's `cyc-c`, with the aid changed).

## Tried

The aid leaned the stick only on the press's tick, then waited 20 ticks before pressing again. The aim was to stop the sideways drift that took `cyc-c` into a wall.

## Checks

| Check | Result |
| --- | --- |
| `cyc-e` | 0 riders destroyed. Sora was hurt during a swing at 1701 and the game over started at 1713 |
| T880's continuous aid (`cyc-c`, for comparison) | 3 destroyed, wall crash at 4300 |

## Verdict

FAIL for the try. The change is reverted and T880's aid stays. Runs of the same aid vary a lot from try to try (`cyc-b` 2, `cyc-c` 3, `cyc-d` 0), so more rounds on an unattended clear are not well spent.

## Next

#169: the clear played by hand (the recipe in #169), as the owner's check.
