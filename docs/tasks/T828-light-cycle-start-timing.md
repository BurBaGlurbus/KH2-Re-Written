# T828 — Light Cycle: the rider's start motion on the original's timing (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T828 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 12) |
| **Prerequisites** | T540, T820 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125g` |

Private evidence (outside the checkout): the rider script's listing (`M_EX600_LC_ATK`, disassembled into the session scratchpad from `research\enemy-1to1-20261027\runs-20261030\bdx\`); FUN_140421940 in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r10h\`. Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\tr-c` (before), `tr-d` (after).

## What the original does

- TRPLAYER's init (FUN_140402fe0) plays the start motion 0x2c as the place loads. That motion lasts 150 frames (300 ticks), the length of the race's start event.
- The enemy riders' script (M_EX600_LC_ATK) starts their own cycle action (1:268). Every frame it then asks `trap_obj_get_lightcycle_movement` (1:269) for the player object (`trap_sysobj_player`) with a lead of 100.

## What the rewrite did

The rider's body only swaps in once its kit is built, which was tick 193 in `tr-c`. The start motion then ran its full 300 ticks, so Sora rode from about tick 490, about 160 ticks after the start event had ended at 330.

## Changes

When the cycle starts late, `drive_room` starts 0x2c as far in as the place has run (`Player::frame` = the place's tick, at most the motion's end) [I]. The rider then rides when the start event ends, as the original's does.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo build --release -p main` | PASS |
| tr02 autoplay (`KH2RW_AREA_ENEMIES=1 KH2RW_CYCLE_TURN=left KH2RW_CYCLE_ATTACK=8`) | PASS for the timing: 0x2c from the swap and the ride from tick 300 (was about 490). The two riders stay 15,600 to 25,200 units away on routes of their own to tick 4,320, so no swing meets them and the count stays 5. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The original builds the rider's body before the place plays, so nothing in it matches a late body. This catches the motion up to where it would be.
- [U] The riders still ride from their spawn at tick 30, during the start event. Whether the original holds them then, and how their routes bring them to the player, is not traced.
- Before the body swaps in, the autoplay's stick still walks Sora on foot. That is the rewrite's own late kit, not the original.

## Verdict

PASS for the start timing; the race's clear stays open.

## Next

#169: the riders' "choice" act and their path against the player's.
