# T715 — The Aerial Dodge loops until FALL takes over near the apex

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba: the aerial dodge animation did not loop correctly and stopped midway. Goal: play
and loop motion 202 as the original does, with its loop range and end frame. Gate: presentation of the Aerial
Dodge (its arc, speed and once-per-airtime rule are unchanged). Prerequisites: the growth abilities (`growth.rs`,
`locomotion.rs::aerial_dodge`). Build identity: local `main` after `16e758ec`. Source: the selected Steam KH2FM
build, validated by each run; the install was only read.

Evidence, private and outside the checkout: the existing headless Ghidra decompiles of the 0x1403a..0x1404 range
(drive-magic research): FUN_1403cb9f0 (the dodge), FUN_140409ad0, FUN_1403cbb00, FUN_1403b4da0, FUN_1403cbd30
(the relaunch and mode re-entry), FUN_1403cb680 and FUN_1403cb610 (the apex FALL), FUN_1403b4780 / FUN_1403b4980
/ FUN_1403cb8b0 (the no-gravity end), FUN_1403c6740 (the motion clock); the mode 1 table at 0x1405ccf10 read from
those files' caller lists. `--magic-form 4 --form-moves --magic-tour` runs (Master Form has Aerial Dodge) before
and after; their logs are quoted below and were deleted after review.

## What the original does

- FUN_1403cb9f0 starts motion 0xca (202) with blend 0 and relaunches the arc through mode vt+0x18
  (FUN_140409ad0): FUN_1403cbb00 sets the new arc and clears obj+0x124 bit 0, then FUN_1403b4da0(obj, 1) leaves
  and re-enters mode 1 at once, and its entry FUN_1403cbd30 sets bit 0 again. The dodge then sets obj+0x118 = 4.
- With bit 0 set, FUN_1403cb680 calls FUN_1403cb610 once the apex is within 5 ticks; with obj+0x118 = 4 that
  plays FALL (motion 4). The dodge takes the same apex handover as a jump.
- Sora's 202 (slot 810, also in Master Form) has FrameEnd 12, FrameReturn 4 and no no-gravity range, so the
  no-gravity-end path (FUN_1403b4780 → mode vt+0x28 = FUN_1403cb8b0) does not apply to it.
- FUN_1403c6740 wraps a motion's time the tick it reaches FrameEnd (`end <= t`, then `t - end + FrameReturn`) and
  holds FrameEnd only when there is no loop span. So 202 plays 0..11, then repeats 4..11 until FALL.

## Cause

- `motion_frame` held the dodge on its last frame (12) instead of looping it, so it froze there for about 9 ticks
  before FALL.
- `Clip::looped_frame` showed FrameEnd once before wrapping and then repeated FrameReturn + 1..FrameEnd − 1 (one
  frame short) for every looping motion.

A first version of this change (e2a7304d) also removed the apex FALL from the dodge, reading FUN_1403cbb00's bit
clear without the re-entry after it; burba saw the dodge loop all the way down, which is wrong. The handover is
restored.

## Change

- `motion_frame` loops the Aerial Dodge (not the lion's ground dash, which shares the id).
- `looped_frame` wraps at FrameEnd to FrameReturn, as FUN_1403c6740 does.
- The apex FALL keeps covering Jump, High Jump and the Aerial Dodge.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p player --all-targets --locked -- -D warnings`, release build | PASS |
| Before: the dodge (tick 1170 of the moves) reaches frame 12 at 1181, holds 12 to 1190, then FALL from 1191 | FAIL (the report reproduced) |
| After: 202 plays 0..11 (1170-1180), repeats 4..11 from 1181, and FALL takes over at 1191 near the apex, as for a jump | PASS |
| Side-by-side with the installed game's own dodge | NOT RUN |
| Unit tests | NOT RUN: none of the remaining tests cover motions |

Verdict: PASS for the dodge's motion in Master Form's tour. Uncertainty: the FALL blend is the jump's (DAT_140623bac, taken as the same 8 the jump uses).
Next: none for the dodge.
