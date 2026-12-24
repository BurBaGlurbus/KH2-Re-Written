# T709 — Prize orbs fly into whoever collects them

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, briefed by the coordinator from burba's report: orbs and HP orbs do not float toward Sora
as in the original; they vanish when he walks up to them. Gate: P19 playable room (enemy prizes); no gate moves.
Prerequisites: T150/T161 (prize sprites, heal effect, sounds), T552 (Struggle orbs), T574 (party pickup). Build
identity: local `main` after `e2f7c127`, package 0.1.2. Source: the selected Steam KH2FM build, validated by the
run; the install was only read.

Evidence (outside the checkout): the existing private decompile range `research\drive-magic-20261026\g\range`
(FUN_1403dbea0, FUN_140413540, FUN_1403dc500, FUN_140413650, FUN_1404130a0, FUN_140412f10, FUN_1404132d0,
FUN_1403b55a0, FUN_1403dca50) plus FUN_140141270, FUN_14013f900, FUN_140142080 and FUN_14013fcc0 from earlier
ranges; constants read from the installed exe's data section. Room run `%USERPROFILE%\kh2-issues-out\orb-fly-01`
(`--prize-tour`, arena config) with its `.jsonl` log.

## Cause

The rewrite removed a prize the tick Sora came in range. In the exe the pickup scan (FUN_1403dbea0 →
FUN_140413540/FUN_1403dc500) calls FUN_140413650 mode 0, which keeps the prize and switches it to a 40-tick flight
(FUN_1404130a0) into the collector's target point (FUN_1403b55a0); the prize acts at once (FUN_1403dca50) and the
descriptor's pickup sound plays at the collector's point. Two smaller differences in the range test: the exe tests
from the prize's ground contact (FUN_140413540 adds the descriptor height back to the drawn centre), and a prize
becomes collectable once it starts to fall (+0x28 bit 0 from FUN_1404132d0), not only when it has landed. The
rewrite tested from the drawn centre, which put big munny (38.4 up) out of the 30 vertical window on flat ground.

## Change

- `player::enemy_prizes::Orb`: `alpha` (+0x16) and `flight` (`OrbFlight`: unit direction +0x2c, first distance
  +0x38, ticks left +0x3c from 40, the collector's slot). `take_off` / `take_off_raised` normalise the offset from
  the collector's point to the prize's centre; `fly` runs FUN_1404130a0: distance = first distance × left / 40, the
  direction turns about the vertical by min(30 / distance, 0.5934 rad) (row-vector y rotation), alpha = 255 × left
  / 40, the prize goes when the time is up. `collected_by` tests from the resting point and allows a falling prize.
- `test_room::prize_room`: a collected prize takes off toward Sora's middle (the item boxes' `body_lift`) or the
  member's, flies on later ticks, and goes when done or when its member is gone; effects, the heal effect and the
  munny window stay at take-off; the pickup sound plays at the collector's middle.
- `test_room::struggle_orbs`: a taken orb flies into its taker (FUN_14040ff50 also calls FUN_140413650 mode 0) and
  the sound plays at the taker's middle; its own landed-only reach rule is unchanged.
- `drive_fx`: prizes and Struggle orbs draw at their centre with the alpha byte scaled to 0x80.
- One unit test, `enemy_prizes::tests::a_collected_prize_spirals_into_the_collector_and_fades`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked -p player -p main --all-targets -- -D warnings` | PASS |
| `cargo test --locked -p player a_collected_prize` (the new test only) | PASS |
| Release `--prize-tour` room run: pickups at ticks 77-141 and 200 log the effect at take-off and the sound at the collector's middle; captures at 150 and 160 show the big HP orb beside Sora and then at his body | PASS |
| Party members' flights, Struggle orbs in a match, Grim Reaper medals | NOT RUN |
| Side-by-side with the installed game | NOT RUN |
| Full unit suite | NOT RUN (by burba's standing order) |

## Uncertainty

[I] A party member's or Struggle opponent's target point is taken as Sora's `body_lift` above where it stands; the
exe reads each object's own first target entry. The prize's fall and bounce stay the earlier inferred ones; the
traced FUN_1404132d0 (gravity 1.5 capped at 50, drag 0.95, bounce × -0.8, rest under 5) was not ported because the
spawn velocity scale it would need is not traced. The ground timer and fade of an uncollected prize (FUN_140413a80,
fading over its last 12 ticks) is not built. Medals keep their own homing; their pickup by Sora goes through an
untraced vt+0x160.

Verdict: PASS for the prize flight in a room run. Next: port FUN_1404132d0's fall with the spawn scale traced, and
FUN_140413a80's ground timer.
