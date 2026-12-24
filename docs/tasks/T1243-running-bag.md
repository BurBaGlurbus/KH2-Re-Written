# T1243: Twilight Town Day 5's running bag (TT12_WORK_BOX) plays through

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1243 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1208, T1211 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 7571e0e7 |

## Problem

T1211 left two Day 5 steps unmoved:

- TT10_WORK_TIMBER (story step 100, census row 101).
- TT12_WORK_BOX (step 108, row 109): the job's gauge stayed at 100, and the run
  never touched F_TT110.

TT10_WORK_TIMBER needed no change. With Sora at F_TT170 and its command
(613) pressed, the mission ends at tick 511 and MISTERY_B_END (signal 7)
follows at 1511 (run t100e).

TT12_WORK_BOX is the moving bag. F_TT110 runs from Sora (act
`move_escape`). Within 300 its main thread offers command 507
("Jump", 1:165 on record 1). Sora's jump lands him on the bag: trigger
11, then the hook thread at word 295 on Sora.

- He rides it: capture 254 on Sora, and act `rc_walk` with motion 2 on
  the bag.
- While he rides and the bag runs, the main thread lowers gauge 0 by
  0.2 a frame. Otherwise it raises the gauge by 0.05 a frame.
- At 0 the bag plays `surrender`. The mission takes GAUGEMIN (136) as
  its clear.

The rewrite failed at three points of that path:

1. The hook thread steers the jump. Each frame it is in the air
   (1:57), it calls `obj_set_movement` (1:111) on Sora toward the bag,
   at the jump's speed. It lands him only when he is falling (1:62's y)
   and within 150 of the bag. On Sora's stand-in, 1:57 answered from the
   stand-in's own physics, which never jumps. 1:62 answered zero, and
   nothing applied the move request to Sora. He landed beside the
   running bag.
2. Capture 254 has its loop at frame 0 (length 32, loop 0). The script
   world ends a capture whose loop starts at 0 after its length. Bit 14
   (1:101) went off after 32 frames, though the host keeps Sora in the
   ride. The gauge fell 31 frames' worth and then rose.
3. FUN_140433750 (4:9) halves the gauge change of TT12_WORK_BOX (and
   five other missions) while the frame time DAT_140717480 is below 2
   (DAT_140623b18), that is at 60 fps (DAT_140623a4c = 0.5). The rewrite
   noted this but did not apply it.

## Change

- `source/game/enemy/src/traps/object.rs`: 1:57 on Sora answers whether
  he is off the ground, as 1:60 does.
- `source/game/enemy/src/world.rs`:
  - Sora's stand-in carries his last step (`moved`, +0xa38) from the
    host's player velocity.
  - Bit 14 stays on while he is held in a captured motion that ran its
    length (`capture_held`), and goes off when he starts his own.
  - `Teamwork::mission_name`.
- `source/main/src/test_room/enemy_script.rs`:
  - The brain works out Sora's velocity each tick (`facts.player_velocity`).
  - A move request on his stand-in goes to the host as `sora_steer`.
- `source/main/src/test_room/boss.rs`, `source/game/player/src/controller/reactions.rs`:
  `steer_script_jump` sets the jump's horizontal velocity while a
  script's jump carries him. The mission start sets the teamwork's
  mission name.
- `source/game/enemy/src/traps/mission.rs`: `gauge_pace`, FUN_140433750's
  rule:
  - PO01_MS501, TT12_WORK_BOX and HB32_FM_VEX are always halved.
  - TR04_MS104 is halved on a fall, TR07_MS203 on a rise.
  - EH15_MS104 is halved on a change of -5 (DAT_140623c80) or more.
  The rewrite's frame time is 1, so the halving applies.
- `source/main/src/test_room/area_enemies.rs` [tour aid]:
  `KH2RW_TOUR_CHASE=<model>:<distance>:<every>[:<until>]` keeps Sora
  `distance` from the first actor of that model.

## Steps

1. Disassembled F_TT110 and the mission script. Mapped the script's own
   debug strings (0:0/0:2: "RcJumpOn.capture_id", "A", "B", "C", "exit
   motion_capture_id") with a throw-away print build, to see how far
   the hook got.
2. Headless Ghidra DecompAt of FUN_140433750 and FUN_1403fbcb0
   (`gh/gauge`). Read DAT_140623a4c, DAT_140623b18 and DAT_140623c80
   from the exe.
3. Ran story steps 100 and 108 (`step.sh`).

## Evidence

Private, outside the checkout, in `kh2-story-flags-out/runs`:

- t100e: TT10_WORK_TIMBER, as described above.
- t108c to t108e: the jump lands short of the bag.
- t108f: the bag is caught, but the gauge does not move. It ends in
  GAMEOVER and MISTERY_A_LOSE.
- t108i: capture lengths and gauge adds. 252, 253 and 254 all have
  loop 0. The run shows 31 adds of -0.2, then +0.05s.
- t108j, t108k, t108l: the gauge falls from 100 to 0 while Sora rides,
  and `surrender` plays.
  - t108l: GAUGEMIN, then mission end code 7 at 1490, then story signal
    7 (MISTERY_A_END, event 531) at 2498.
  - The time to the end varies from run to run (1490, 2525, 3483). The
    tour aid stops at the first jump, and the bag runs off between
    rides.

## Checks

- `cargo clippy -p enemy -p player -p main --all-targets --locked -- -D
  warnings` on 7571e0e7 plus this change in a clean worktree: PASS.
- `rustfmt --check` on the changed files: PASS.
- `cargo test`: NOT RUN.
- Play by a person: NOT RUN.

## Uncertainty

- [I] Sora's 1:57 is taken as "off the ground". The exe reads his
  physics state bit 0.
- [I] Bit 14 lasting while the host keeps him in the captured clip:
  - The exe's rule for a captured motion that plays out was not traced.
  - This now holds for every script that reads 1:101 on Sora. Only
    TT12_WORK_BOX was run.
- The gauge halving now also applies to PO01_MS501, HB32_FM_VEX,
  TR04_MS104, TR07_MS203 and EH15_MS104. None of those were run here.
- The bag's speed by gauge (30/20/15) and its random run points are
  the script's own, as written.

## Verdict

PASS for the test runs of steps 100 and 108. P11 is not advanced.

## Next

The Hollow Bastion rock (hb21, FM_MAP1_ROCK_OFF), then the BB12 lamp-3
question.
