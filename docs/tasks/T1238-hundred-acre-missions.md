# T1238: 100 Acre Wood's three first-visit games play through; Balloon Bounce's win reaches the area's mission

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1238 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1237, T490 (the Pooh games) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 7cee6ff7 |

## Problem

T1211 skipped PO06_MS101 (A Blustery Rescue), PO07_MS201 (Hunny Slider)
and PO08_MS301 (Balloon Bounce). Each mission script's trigger 10 ends
the mission on one signal and fails it on another:

| Mission | Clear | Fail |
|---|---|---|
| PO06 | 21 (MINIGAME_END) | 74 (TIMEOVER) |
| PO07 | 21 (MINIGAME_END) | 74 (TIMEOVER) |
| PO08 | 123 (COUNTMAX, FUN_1403fa230 at the counter's maximum) | 74 (TIMEOVER) |

The room's Pooh games (T490) keep their own model of the mission. The
Rescue and the Slider pass their signals on to the area's mission
script. Balloon Bounce dropped them, so the game's own win at 10
balloons did not reach the area's mission. That mission's timer then
raised TIMEOVER and failed it.

The Pooh tour's stick also swayed blind in Balloon Bounce. It scored 9
before time ran out.

## Change

`source/main/src/test_room/pooh_room.rs`:

- Balloon Bounce passes its mission's signals (0x7b, 0x4a) on to the
  area's mission (`mission_signals`), as the slider does.
- [Tour setup] Under `KH2RW_POOH_TOUR`, Balloon Bounce's stick leans
  toward the balloon nearest Sora on the play plane.

## Steps

1. Disassembled the three mission scripts.
2. Ran each story step with `KH2RW_POOH_TOUR=1`:
   - step 385 (PO06), 6400 frames;
   - step 600 (PO07), 9500 frames;
   - step 731 (PO08), 7000, 6000 and 4000 frames.

## Evidence

Private, outside the checkout: `kh2-story-flags-out/runs/p385b`,
`p385c`, `p385d`, `p600a`, `p731a`, `p731b`, `p731c`.

- PO06 (p385d), no change needed:
  - MINIGAME_END at 4705, then mission end code 7.
  - The mission's boss overlay is 500 event frames long, so its end
    reaches the area 1000 ticks later.
  - MS101_END_L (9230) at 5706, then event 105.
- PO07 (p600a), no change needed: mission end at 7281, MS201_END_L
  (9238) at 8282, then event 205.
- PO08:
  - p731a (before): the tour scored 9, and TIMEOVER at 3706.
  - p731b (steering only): the game's own mission completed at 10
    balloons (2033), but the area's mission got TIMEOVER at 3707.
  - p731c (after): COUNTMAX at 2033, mission end code 7, MS301_END_L
    (9246) at 3034, then event 305.

## Checks

- `cargo clippy -p main --all-targets --locked -- -D warnings` in a clean worktree of
  7cee6ff7 plus this change: PASS.
- `rustfmt --check` on the changed file: PASS.
- `cargo test`: NOT RUN.

## Uncertainty

- The tour plays each game unattended, so a player's play is untested.
- The 500-frame overlay length was read from the mission's own overlay
  file. Whether the game cuts it short there was not traced.
- The area's mission and the room's mission model each keep a timer.
  Both raise 0x4a, and the script takes the first.

## Verdict

PASS for the test runs. P11 is not advanced.

## Next

Halloween Town: NM10_MS201, NM00_MS202, NM10_MS203.
