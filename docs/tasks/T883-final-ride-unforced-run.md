# T883 — Final ride: a run with Laser, Drain and Megalaser only, no forced part breaks (#171)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T883 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 36) |
| **Prerequisites** | T581 (merged in round 35) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; local main `2edc2c52` plus branch `issues-pass-20261126f` (no code change for this) |

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\ride-b.*`. Settings: `minigame-eh22.json`, `--boss-fight --autoplay`, `KH2RW_AREA_ENEMIES=1 KH2RW_RIDE_TOUR=1` (Drain every 80 ticks, Laser between, Megalaser taken when offered), no `KH2RW_RIDE_TOUR_BREAK`, 12000 ticks.

## Checks

| Check | Result |
| --- | --- |
| The tour's commands | 148 Laser (617), 148 Drain (618), 3 Megalaser (655); 444 vehicle shots; 29 shots absorbed by Drain |
| Hits | 65 on enemies |
| Mission signals | 1442 and 1623 |
| A part break or the win | **NOT REACHED in 12000 ticks**: no part of the dragon broke, so the phases after the tail never came |

## Findings

- With the tour's own commands, the Energy gauge filled for only 3 Megalasers in 12000 ticks.
- The Laser and Megalaser hits did not empty the tail's pool. T581 had seen one Megalaser take it from 120 to 24.
- So "Done when" (the ride from start to end, with the enemy's attacks hitting the vehicle) is met only with the forced part breaks of round 35.

## Verdict

FAIL for the unforced run. #171 stays open.

## Next

#171:
- where the Laser shots and the Megalaser beams meet the tail's shapes (their reach against the part pools' target shapes);
- how often the original fills the gauge.
