# T838 — Light Cycle: two refinements of the brake aid tried and dropped (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T838 |
| **Gate** | G-AREA, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 17) |
| **Prerequisites** | T836 (`KH2RW_CYCLE_BRAKE`) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125l` (no code change kept) |

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\tr-m`, `tr-n` (compare `tr-k` from T836).

## What was tried

All runs: tr02 autoplay with `KH2RW_AREA_ENEMIES=1 KH2RW_CYCLE_TURN=left KH2RW_CYCLE_ATTACK=8`.

| Run | Aid | Riders destroyed | Count at the end | End |
| --- | --- | --- | --- | --- |
| `tr-k` (T836) | brake while a rider is behind within 20,000 | 4 | 1 | game over at 7,490 |
| `tr-m` | brake only while the rider is more than 60 units behind, within 6,000 | 1 (1,078) | 4 | game over at 7,491 |
| `tr-n` | as `tr-k`, and the stick leans toward the nearest rider within 600 so the swing goes its way | 1 (438) | 4 | game over at 7,267 |

Neither refinement helped. In `tr-n` the second rider rode 127 to 619 units from Sora for the whole run and was never struck (4 hits in all, against 18 in `tr-k`). Both changes were dropped; T836's aid stays as it was.

## Findings

- **The wall.** The game overs near tick 7,490 are Sora's crash motion (30) at the end wall of the straight after the second left turn, near (-17,100, 50,300). No turn prompt comes on that straight. They are not a mission time limit. The same wall ended `tr-j`, `tr-k` and `tr-m`.
- **Reach.** The autoplay's swings reach a rider only in some places beside Sora. Where they connect is not traced (the swing motions' attack shapes).

## Checks

| Check | Result |
| --- | --- |
| The count reaching 0 and the clear | NOT RUN: no run destroyed every rider |
| Side by side with the installed game | NOT RUN |

## Verdict

FAIL for the clear: not reached.

## Next

#169:
- trace where Sora's cycle swings strike (motions 0xb8 / 0xb5 attack shapes), and aim the autoplay there;
- or take a different turn so the run stays off that straight's wall;
- then the count reaching 0 and the clear.
