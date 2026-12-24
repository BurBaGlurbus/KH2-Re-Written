# T847 — The black-tint stop's map parts traced (#156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T847 |
| **Gate** | G-EFFECT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 22) |
| **Prerequisites** | T645 (the map effects' stop at a black tint) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125q` (no code change) |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`: `r22a` (FUN_1401625f0, FUN_140162460), `r22b` (FUN_140170fe0, FUN_14016ecb0, FUN_14016f400, FUN_140171550), `r22c` (FUN_1401893f0, FUN_140189960).

## What the original does

At a black tint, FUN_1403f7040 calls the stop FUN_1401625f0; the restart FUN_140162460 undoes each part:

| Stop | Restart | What |
| --- | --- | --- |
| FUN_140170fe0: DAT_140abd471 = 1, FUN_1401893f0(DAT_140abd440) | FUN_140171550: DAT_140abd471 = 0, FUN_140189960 | the two models at DAT_140abd440 +0x8a90 / +0x8a98 lose their +0x118 bit 2 (the restart sets it again) |
| FUN_14016ecb0(group) for each group bit set in DAT_140abcbd8 | FUN_14016f400(group) | every map model in the list at DAT_140abd3b8 (linked by +0x80) whose group (+0x1a8) is one of them gets +0x180 bit 2 (cleared again) |
| FUN_1402bebb0 on the map's effects (DAT_140abcbd0 == 1) | FUN_1402bea70 | the map effects hidden, their sounds muted (T645) |

## Findings

- All of these run only while the tint is black, so nothing they switch can be seen.
- The parts T645 left open (the map group models' +0x180 bit 2, the two models' +0x118 bit 2) change nothing on screen. Their readers were not traced. The sounds, the one effect a player could notice, are already muted (T645).
- The open item can be closed as having no visible effect. It does not need building.

## Checks

| Check | Result |
| --- | --- |
| Side by side with the installed game | NOT RUN (nothing visible to compare) |

## Verdict

PASS by reading: the black-tint stop's map parts are traced, and they have no visible effect.

## Next

#156: unbound script effects; the drive presenter's bound effects; Final Xemnas's object camera; the F_* gimmicks.
