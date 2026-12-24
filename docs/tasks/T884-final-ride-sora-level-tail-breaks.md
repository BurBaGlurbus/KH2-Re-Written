# T884 — Final ride: with a late-game Sora the tail breaks without forcing; the second phase stalls on the gauge (#171)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T884 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 37) |
| **Prerequisites** | T581, T883 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126g` |

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\ride-b.*` (T883, level 1) and `ride-c.*`. `ride-c` settings: `minigame-eh22.json`, `--boss-fight --autoplay`, `KH2RW_AREA_ENEMIES=1 KH2RW_RIDE_TOUR=1 KH2RW_TOUR_SORA_LEVEL=50`, no forced part breaks, 12000 ticks.

## What held the ride back (T883's run)

- **Damage.** The test room's Sora is level 1 with strength 3, and the vehicle's attacks take Sora's numbers: every Laser and Megalaser hit did 3.
  - The one Megalaser of the run hit the tail 30 times, 90 of its pool's 120.
  - Its gauge enemies (10 HP) were left at 7.
- **The gauge.** The Energy gauge filled once (29 absorbed shots by tick 1807) and then stayed at 45: no more absorbable shots came.

## Changes

- `KH2RW_TOUR_SORA_LEVEL=<n>` [Tour setup; not a rule of the original]: at tick 1 Sora takes the EXP to level `n` from the level table (`prize_room::grant_exp`), and the level and strength are logged (`tour_sora_level`). The point is to try a late fight with a late-game Sora; the final battle is never fought at level 1.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| `ride-c`: level 50, strength 31 | Megalaser hits do 19. The gauge filled by tick 1424, and the one Megalaser broke **the tail without forcing**: 7 hits × 19 ≥ 120. Signals followed at 3182 and 3309, and the next phase's units (points 99 / 100) came at 2630–3137 |
| The second phase | Stalled: 5 more shots absorbed (gauge 30) by 2801, then no more waves and no second Megalaser. Nothing else broke by 12000 |
| The win | NOT REACHED |

## Findings for the stall

- The gauge enemies never die. The first Laser hit takes them from 10 to 1 and every hit after does 0.
- That is `Object::kill_veto` (FUN_1403d35f0): their active patterns hold the floor against attacks without ATKP flag 0x20 ("can kill").
- So something else must clear them in the game. Perhaps the Megalaser's beams, if they carry that flag, or the dragon script's own cues. That was not read this round.
- The Laser's search (500–5000) never reaches the dragon, which rides about 100000 ahead. So only the Megalaser damages its parts.

## Uncertainty

- [I] Level 50 is a typical story-clear level, not the game's requirement.
- [U] What clears or recalls the gauge enemies so the next wave fires.

## Verdict

PARTIAL: the first part breaks without forcing at a late-game level. The ride stops at the second phase. #171 stays open.

## Next

#171:
- ATKP 1709 / 1711's flags (can the beams kill the gauge enemies);
- the dragon script's cue that sends the next wave;
- then an unforced run to the win.
