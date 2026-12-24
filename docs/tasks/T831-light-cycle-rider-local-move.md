# T831 — Light Cycle riders: the script's local move read in the object's own axes (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T831 |
| **Gate** | G-AREA, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 14) |
| **Prerequisites** | T829 (the riders spawn after the start event) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125i` |

Private evidence (outside the checkout):
- FUN_140421940 (trap 1:269), in `%LOCALAPPDATA%\KH2FinalRewrite\research\byte-match-20261025\ghidra\ai-traps\`;
- the rider script's listing (M_EX600_LC_ATK, session scratchpad).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\tr-f` (before), `tr-g` (before, with a temporary print of the steer and the move), `tr-h` (after).

## What the original does

- Every frame the rider's main loop asks 1:269 how it stands against Sora: `[side, 0, ahead/behind, distance]` (FUN_140421940).
- Its "choice" act (word 2155) turns that into a move with `obj_set_movement`:
  - with an ahead/behind answer, `(0, 0, ±1)` at 12 (ahead of the aim point: -1, slow down);
  - else, inside the near distance, `(-side, 0, 0)` at 16 (away); beyond the far one, `(side, 0, 0)` at 6 (toward).
- In `YS::ACTION_LIGHTCYCLE` that move is in the rider's own axes (FUN_1404216e0: x sideways, z forward), added to the run speed.

## What the rewrite did

`obj_set_movement` stores its direction as a world direction (y and z turned to +Y-up). The cycle step then read that stored vector as local, so z came out negated: "slow down" (-1) sped the rider up by 12, and the side moves were never reached.

Before (`tr-g`): 1:269 answered -1 every frame. The rider ran at 62 a tick against Sora's 50 and its sideways place never changed (rider 2 stayed 310 units to the side and drew 3,000 to 12,000 units ahead).

## Changes

- `Sysobj::update_cycle` reads the stored move back in the object's axes: the script's local (x, z) is the rewrite's (-x, z), as `native_local` turns them.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| tr02 autoplay (`KH2RW_AREA_ENEMIES=1 KH2RW_CYCLE_TURN=left KH2RW_CYCLE_ATTACK=8`), after (`tr-h`) | PASS for the first straight. Rider 2 kept 160 to 305 units from Sora from tick 360 to 1,140. Rider 1 took four hits (HP 10 → 7 → 4 → 1 → 0 at 333–373) and was destroyed; the mission got its signal at 374 (none in `tr-f`). The riders struck Sora four times (757–1,034). |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- After Sora's first turn (about tick 1,150, just after rider 2 took a hit), rider 2 was 3,700 to 9,200 units away and closed slowly (to about 5,000 by tick 4,620). Where the riders are in the original after a turn is not known: they take Sora's heading only in the "choice" act, not while hit.
- Only the group point's first wave (two riders) came: the next wave waits for rider 2, which the run did not destroy.

## Verdict

PASS: the riders now ride beside Sora, take hits, and one was destroyed.

## Next

#169: the riders after a turn, the later waves, the mission's count and the clear.
