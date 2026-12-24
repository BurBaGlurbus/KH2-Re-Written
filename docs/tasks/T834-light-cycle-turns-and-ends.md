# T834 — Light Cycle: the second rider at Sora's turn, and the ride's ends (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T834 |
| **Gate** | G-AREA, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 15) |
| **Prerequisites** | T831 (the riders ride beside Sora) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at local main d7b4b702 (no code change) |

Private evidence: the rider script's listing (M_EX600_LC_ATK, session scratchpad): its act table, "choice" (word 2491), "attack" (2118), the approach (2155) and the leave test (1714).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\tr-h` (turning left), `tr-i` (taking no turn).

## What the original's script does

- **"choice"** picks "attack", "charge" or "guard" (by entry id or at random). Each runs the approach (word 2155) with its own near and far distances: attack 100 / 150, charge 200 / 300.
- **The approach** takes Sora's heading every frame (`trap_obj_dir` → `trap_obj_set_dir`). It returns once the rider is between the near and far distances.
- **"attack"** then plays motion 201 to its end, with no heading change, before "choice" again.
- **Moving toward Sora.** Riders close a gap along Sora's heading only when they are ahead of him, or more than the lead (100 × the step, 5,000 units) behind. Inside that band only the sideways steps run.

## Findings

- **The second rider after Sora's first turn** (`tr-h`). It started "attack" (motion 201) at tick 1,141. Sora took the left turn at 1,144, and the rider was struck at 1,148. Through motion 201 it kept its old heading, so it rode on and ended up 3,700 to 9,200 units away. That is the script's own order: motion 201 holds the heading. Back in the approach, a rider within 5,000 units behind Sora closes in only sideways, so it stays behind. No change was made.
- **Game over** (`tr-i`, no turn taken). Sora rode into the wall after the turn prompts (648–734), played motion 30 at 1,198, and the game over started at 1,199 (`game_over_start`; `current_event` with `game_over`). One ending of the Done when works.
- **The count.** The HUD shows 5, then 4 after the first rider is destroyed (`mission_counts` counts `[4,0,0]`; the capture shows "4 HEARTLESS").
- **The clear** is still not reached. The second rider stayed right behind Sora (about 200 units) in `tr-i` and was never struck by the autoplay's swings, so the next wave never came.

## Checks

| Check | Result |
| --- | --- |
| tr02 autoplay with left turns (`tr-h`), event order at the turn | PASS (as described) |
| tr02 autoplay taking no turn (`tr-i`) | PASS: game over after the crash at 1,199 |
| The clear (count to 0) | NOT RUN: the run did not destroy the second rider |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- Whether the original's second rider also stays behind after such a turn is not known without the installed game. The rewrite follows the script.
- [U] "mode_battle" and its leave test (distance above work +56, or +60 when culled) are in the act table, but no path from "choice" reaches them.

## Verdict

PASS for the findings; #169 stays open for the clear.

## Next

#169: destroy every wave in a run (an autoplay that strikes the rider behind Sora), then the clear.
