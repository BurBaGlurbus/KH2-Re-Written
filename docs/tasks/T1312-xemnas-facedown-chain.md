# T1312: Xemnas's skyscraper chain after Facedown (561) runs in the room (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #190 (bosses' reaction commands), follows T409. |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T409, T1311. |
| **Build/source identity** | local main after a49d79b1; installed Steam KH2FM PC exe, selected source validated at every run (source manifest 02). |

## Why

T409 left the chain after 561 open: in its runs Sora stayed in Xemnas's capture for about 1000 ticks and the
follow-up commands 562 to 564 were never offered. Later unattended runs (`xm1` to `xm4`) did not reach 561 at all.

## What the script does (B_EX170, private listing)

- Trigger 11 with 561 (`L215`): Sora's flag 0 set, his direction (0, 0, -1) and position the origin (`L387`), his fall
  and land motions off, capture 252 played on him, Xemnas attached to Sora's bone 0x4002 with flag 1, Xemnas's motion
  213, camera `L9030`, act `rc_invitation_to_dark`, and hook 525 on Sora.
- Capture 252's range 20 offers 562 "Clash" at frames 774..803, 563 "Break Through" at 804..833 and 564 "Finish" at
  834..850: one press, and its timing picks which. Each (562 `L641`, 563 `L735`, 564 `L829`) plays capture 253, 254 or
  255 on Sora, attaches Xemnas again and plays his 214, 215 or 216 with its own camera.
- Hook 525 (`L525`) waits until Sora's capture ends, then gives him motion 4 at the origin with land motion 5 and
  clears flag 0.
- 561 is offered (`L2588`) only when Xemnas's work +148 is set (his `warp_building_front` act has finished) and
  Sora's zone tag is 48. `warp_building_front` comes (`L7871`) after `atk_dark`'s effect 26 (trigger 16, `TR16`)
  found Sora within 500 of Xemnas's hand and inside 135 degrees of his facing (`L1272`); Sora must not be hitting
  him then, since a flinch cuts `atk_dark` before effect 26.

## Changes

- [Tour setup] The area tour's "go to the nearest enemy" placement skips ticks while Sora plays a captured motion
  (`area_enemies.rs`). In run `xm9` it moved him to (1364, 2013, -2766) in the middle of Facedown.

## Runs

Private: `kh2-issues-out/pass-20261215/runs` (`bossrun.sh eh 19 59 208`, bosses on, `KH2RW_TOUR_LOW=1500`,
`KH2RW_TOUR_SORA_HP=999`).

| Run | Aids | Result |
|---|---|---|
| `xm3`, `xm4` | none / guard | no 561: Sora's combos flinch Xemnas in `atk_dark`, so he never warps to the front |
| `xm5` | `KH2RW_TOUR_CHASE=B_EX170:250:30` | the same |
| `xm6` | `CHASE=B_EX170:420:8` | `warp_building_front` six times; Sora never in zone 48 |
| `xm8` | as `xm6` until 655, Sora held in zone 48 from 700 for 3300 ticks | 561 offered and taken at 2665, capture 252; 562 offered at frame 774 and taken (3439), capture 253, Xemnas 214; hook 525 lands Sora (motion 5) at 3613 |
| `xm9` | the hold ends at 2662 | as `xm8`; the tour moved Sora twice during capture 252 |
| `xm10` | as `xm9`, after the change | as `xm8`, and the tour leaves Sora alone from 2665 to 4080 |

## Checks

- rustfmt --check on area_enemies.rs: PASS.
- cargo build --release -p main --locked: PASS.
- Tests: none cover this; the runs are the check.

## Uncertainty

- Nothing was compared with the installed game running.
- 563 and 564 were not taken: the tour presses as soon as 562 shows.
- During capture 252 Sora's object stays near the origin; the climb is the clip's own root bone [I]. No screenshot
  of the climb was checked.
- Xemnas is let go when Sora's motion leaves range 13 (FUN_1403b4980); in the runs his act moved on about 200 ticks
  into the capture while Sora climbed on alone. Whether the game lets him go at the same frame is NOT RUN.
- The tour reaches 561 only with placement aids.

## Verdict

PASS at unattended-run level for the chain 561 → 562 → hook 525. 563, 564 and a comparison with the game NOT RUN.

## Next

#190's other items: Merge (B_EX400), the follow-up motions of Will's 722/723, Riku's side at the final Xemnas.
