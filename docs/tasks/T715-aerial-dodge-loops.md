# T715 — The Aerial Dodge plays and loops until the landing

Owner Claude, 2026-11-14, burba: the aerial dodge animation did not loop correctly and stopped midway. Goal: play
and loop motion 202 as the original does, with its loop range and end frame. Gate: presentation and state of the
Aerial Dodge (its arc, speed and once-per-airtime rule are unchanged). Prerequisites: the growth abilities
(`growth.rs`, `locomotion.rs::aerial_dodge`). Build identity: local `main` after `16e758ec`. Source: the selected
Steam KH2FM build, validated by each run; the install was only read.

Evidence, private and outside the checkout: the existing headless Ghidra decompiles of the 0x1403a..0x1404 range
(drive-magic research): FUN_1403cb9f0 (the dodge), FUN_1403cb680 (mode 1's per-frame), FUN_1403cb610,
FUN_1403cbb00 / FUN_140409ad0 (the mode's launch), FUN_1403cbd30 (the mode's entry), FUN_1403cb8b0 and
FUN_1403c6740 (the motion clock); the mode 1 table at 0x1405ccf10 read from those files' caller lists. Three
`--magic-form 4 --form-moves --magic-tour` runs (Master Form has Aerial Dodge), before and after; their logs are
quoted below and were deleted after review.

## What the original does

- FUN_1403cb9f0 starts motion 0xca (202) with blend 0, relaunches the arc through the physics mode's vt+0x18
  (FUN_140409ad0 → FUN_1403cbb00), then sets obj+0x118 = 4 and clears obj+0x124 bit 1 (the dodge is used).
- FUN_1403cbb00 clears obj+0x124 bit 0. FUN_1403cb680 only swaps the motion for FALL near the apex
  (FUN_1403cb610) while that bit holds; only the mode's entry (FUN_1403cbd30) sets it. A jump enters the mode, so
  it gets FALL near the apex; the dodge stays in the mode, so motion 202 is never swapped and plays to the landing.
- FUN_1403c6740 wraps every motion's time when it reaches FrameEnd (`end <= t`, then `t - end + FrameReturn`) and
  holds FrameEnd only when there is no loop span. Master Form's 202 has FrameReturn 4 and FrameEnd 12 (60 Hz
  ticks), so it plays 0..11 and then repeats 4..11.

## Cause

- `airborne` swapped the dodge for FALL once the apex was within 5 ticks, as for a jump.
- `motion_frame` held the dodge on its last frame (12) instead of looping it, so it froze there for 9 ticks first.
- `Clip::looped_frame` showed FrameEnd once before wrapping and then repeated FrameReturn + 1..FrameEnd − 1 (one
  frame short) for every looping motion.

## Change

- The apex FALL swap is for Jump and High Jump only.
- `motion_frame` loops the Aerial Dodge (not the lion's ground dash, which shares the id).
- `looped_frame` wraps at FrameEnd to FrameReturn, as FUN_1403c6740 does.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p player -p main --all-targets --locked -- -D warnings`, release build | PASS |
| Before: the dodge (tick 1170 of the moves) reaches frame 12 at 1181, holds 12 to 1190, then FALL from 1191 | FAIL (the report reproduced) |
| After: motion 202 plays 0..11 and repeats 4..11 until the landing (about 70 ticks), no FALL | PASS |
| Side-by-side with the installed game's own dodge | NOT RUN |
| Unit tests | NOT RUN: none of the remaining tests cover motions |

Verdict: PASS for the dodge's motion. Uncertainty: FUN_1403cb8b0 (mode vt+0x28, called by FUN_1403b4780 on
obj+0x120 bits 23/24) would play FALL (obj+0x118 = 4) mid-dodge; what sets those bits is not traced, and nothing
was ported for it. Next: trace those bits if the dodge should ever hand over to FALL before landing.
