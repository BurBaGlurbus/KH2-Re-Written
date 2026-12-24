# T854 — A Shadow rides a moving lift in the Cavern of Remembrance; where F_TR100 is placed (#156, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- **ID:** T854
- **Gate:** G-ENEMY, no gate advanced
- **Owner:** Claude (issues pass 2026-11-25, round 26)
- **Prerequisites:** T850 (`KH2RW_FIELD_GIMMICKS`, `gimmick_census`), T641 / T660 (riding, `KH2RW_TOUR_RIDE_BODY`)
- **Build/source identity:** Steam KH2FM, build 15194255, source manifest 02.
  - The rewrite is at branch `issues-pass-20261125v`.
  - The runs used the round-25 release launcher, `KH2RW-g.exe`, built from 9dd4c842. This round changes nothing it runs.

Runs (outside the checkout), in `%USERPROFILE%\kh2-issues-out\pass-20261125\`: `gim-hb22.*`, `gim-eh07.*`, `gim-hb23.*`, `ride-hb22a.*`, `ride-hb22b.*`, `gim-tr02m.*`, `gim-tr02r.*`. The room files `gim-hb22.json`, `gim-hb23.json` and `gim-eh07.json` are in the main checkout's ignored `.local\test-room\`.

## Changes

`gimmick_census`, for research only:
- A name ending in `*` is a prefix, and a fourth argument keeps one area.
- For the named model it counts (point kind, point flags, spawn type).

## Findings

- **Lift candidates.** The script survey's action names point to F_HB050 / F_HB050_23 / F_HB060 / F_HB140 (`move_go`, `moves_up`, `moves_down`), F_EH000 / F_EH010 (`up`, `down`) and F_NM130 (`lift_all_red`).
- **hb22 (Cavern of Remembrance), map program 0** (`gim-hb22`). Its `m_51` set places four F_HB050 and two F_HB060. Each has one solid collision mesh (`object_colliders`).
  - The two F_HB060 rise and fall on their own, with no switch.
  - One goes up and down by 480 to 1550 (1286 → 2618 → 1074 → 2614 → 1062), about 8 a tick, with a period near 480 ticks.
  - The F_HB050 settle after a short move.
  - hb22 has no battle sets, so no enemy stands there.
- **The riding check** (`ride-hb22b`):
  - **Setup:** `KH2RW_FIELD_GIMMICKS=F_HB050,F_HB060`, `KH2RW_AREA_ENEMIES=1`, `KH2RW_TOUR_ROSTER=1`, `KH2RW_TOUR_MODELS=M_EX010`, `KH2RW_TOUR_SLOT=3000`, `KH2RW_TOUR_RIDE_BODY=260,5,a1`, `--enemy-combat-tour`, 1200 frames.
  - **The drop:** the roster's Shadow (object 301, actor 1) is dropped at tick 260 above lift actor 5's largest floor. It lands at tick 315 and rides mesh (5, 0).
  - **The carry:** its height follows the lift down, 8 a tick, 2698 → 2330 by tick 365, with the floor under it named every tick.
  - **Walking on it:** from tick 345 it walks on the lift toward Sora while still carried.
  - **Leaving:** at 369 it steps off the edge and falls to the cavern floor (1030).
  - This is an ordinary enemy riding a moving mesh in a run, the item #164 carried over from #155.
- hb23's F_HB050_23 / F_HB140 move once and stop; their scripts wait for switches. eh07 at map 0 placed nothing.
- **F_TR100.** Every one of its 656 placements is spawn type 2 (zone pop-in):
  - 284 are on group points (kind 2), 114 of them disabled at the start;
  - 372 are on kind-9 points, which the area skips ([U] FUN not traced).
  - A 3000-tick driven race (`gim-tr02r`, the T840 aids) brought only the riders' groups, so none of F_TR100's zones was reached. It still has not spawned.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p data --bins --locked -- -D warnings` | PASS |
| hb22 lifts spawn and move (`gim-hb22`) | PASS |
| An enemy riding a moving mesh (`ride-hb22b`: 55 ticks on (5, 0), carried 368 down) | PASS |
| F_TR100 spawned | NOT RUN: its zones were not reached |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The drop is a tour aid. In the game no Shadow stands in hb22.
- [U] Whether the F_HB060 lifts run on their own in the game, or wait for a switch the room does not send, was not traced.

## Verdict

PASS: #164's enemy-riding item is shown in a run. F_TR100 is still not reached.

## Next

- #156: F_TR100's group zones on the race track, and the area's kind-9 points.
- #164: tick the enemy-riding item.
