# T1232: the Pit Cell (TR00 Freeze) frees Sora after its clear, and Hollow Bastion's edge missions (HB16_MS404B/C) hold the command cage

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1232 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1213, T1217, T1218, T1230 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after e792da94 |

## Problem

T1211's sweep listed these as skipped.

- The Pit Cell (step 411, F_TR030):
  - Prizes fill gauge 0. The Freeze reaction (command 516) then captures
    Sora with F_TR030's motion slot 252 ("0010").
  - That capture's frame trigger 10 (pulse 2) starts the object's act
    "unlock", which raises 130 (CLEAR_GIMMICK).
  - Gaps:
    - The capture was missing from Space Paranoids' Sora kit (P_EX100_TR is
      class 1, the same rig as base Sora, so it got no chest captures).
    - Only frame trigger 9 was read as a pulse.
    - After the clear, Sora stayed in the capture's loop and slot 253 (the
      let-go) never came.
- HB16_MS404B/C (steps 467/468):
  - The edge zone (kind-3 point, header signal 0x52) raised MISSION_1.
  - The script then called trap 1:117 `command_cage_on`, which had no
    translation, so the mission faulted.

## Change

- Capture rig, `drive_room.rs`:
  - A worn body takes the captures made for its rig.
  - A world's Sora of rig 1 takes base Sora's captures, the chests' among
    them.
- Pulses, `player::Clip::marks`, `clip_poses.rs` and `enemy_battle.rs`:
  - Frame triggers 9..=0xc are now kept as (frame, bit), ctl+0x155 bits 0..3.
  - The enemy side sees every pulse his motion passed this tick.
- Hook wait, range 0x15:
  - `Player::script_ranges` bit 4 is ANB range 21 (+0x18c bit 18).
  - The player stand-in in `enemy::world` sets +0x18c bit 18 from it.
  - `Object::tick_threads` keeps a hooked thread waiting while its holder's
    +0x18c bit 18 is set (FUN_1403d7280 runs obj+0xd48 only while that bit
    is clear).
  - For Sora the bit is read from his own clip this tick
    (`env.player_motion_ranges`), not from the stand-in. A waiting hook does
    not refresh the stand-in, so the bit read from it stayed set for good.
    That is what held Sora after the clear.
- Command cage, `traps/service.rs`, `enemy::world::World::command_cage`,
  `MissionState::command_cage`:
  - 1:117 (FUN_1403ab690) sets the cage and 1:118 (FUN_1403ab4a0 after
    FUN_1403ad5e0(6)) clears it.
  - While it holds, Sora's battle state and the party's stay on
    (DAT_142a11404 = 2, which FUN_1403ab4a0 leaves alone).
  - [U] FUN_1403ad610's request 6 is not traced.
- Tour aid `KH2RW_TOUR_GOTO=<tick>:<point>[,..]` (`area_enemies.rs`): at
  each tick Sora is put at the centre of that area point's first zone, for
  zone-raised signals an unattended run never walks into.

## Steps

1. Read F_TR030's capture BAR: type 17 entries, inner type 9 motion and
   type 16 triggers. Slot 252 "0010" has range 0..0x7f trigger 0x15 and
   frame triggers 9 at 106 and 10 at 118. Slot 253 has none.
2. Headless Ghidra: FUN_1403d7280 (hook gate), table-1 traps 112, 117 and
   118, FUN_1403ab4a0's early return.
3. Ran the steps unattended (0-based) with private builds:

       KH2RW_TOUR_PRIZES=1 KH2RW_TOUR_TAP_ATTACK=12 KH2RW_TOUR_RC_SHAPE=516 KH2RW_RC_PRESS=600..4000/10 ... --enemy-combat-tour, step 411
       KH2RW_TOUR_DEFEAT=1500:30 KH2RW_TOUR_GOTO=700:55, step 467
       KH2RW_TOUR_DEFEAT=1100:30 KH2RW_TOUR_GOTO=600:69, step 468

## Evidence

Private run logs, outside the checkout: `kh2-story-flags-out/runs/r411f`..`r411i`,
`s467b`, `s468b`.

- r411f (before the hook change):
  - Freeze at 741, pulse 2, 130 at 938, mission end code 7.
  - Sora loops frames about 122..138 of capture 252 to the end, with no
    story signal.
- r411g/r411h (traced): the hook gated every tick after the clear. The
  stand-in's bit was stale while Sora's own ranges said clear.
- r411i:
  - Capture 252 at 481, then 253 at 665 and the fall.
  - 130 at 678 and mission end code 7.
  - Story signal 7 (`103_END`) moves the story on, and Sora is back in
    play.
- s467b:
  - GOTO point 55 at 700, and 82 (MISSION_1) at 701.
  - No fault on 1:117.
  - DEAD_ALL at 1500 and mission end code 7.
  - Story flag `hb16_ms404b`, then the jump to programs 64.
- s468b:
  - GOTO point 69 at 600, and 82 at 601.
  - DEAD_ALL at 1100 and mission end code 7.
  - Story flag `hb16_ms404c`, then the jump to programs 65.

## Checks

- `cargo clippy -p enemy -p player -p main --all-targets --locked -- -D warnings`
  in a clean worktree of HEAD plus this change: PASS.
- `cargo fmt --all --check`: FAIL, but only in three places that already
  fail at HEAD (`raw_record_check.rs`, `area_script_write.rs`,
  `room_launch.rs` near line 1946). This change adds none.
- `cargo test`: NOT RUN (the trimmed suite has no test for these paths;
  the run logs are the evidence).

## Uncertainty

- The runs use tour aids: prize pickup, timed presses, zone teleports and
  defeats. A player's own play is untested.
- What FUN_1403ad610(6) does under the cage is unknown.

## Verdict

PASS for the test runs with aids. P11 is not advanced.

## Next

The Space Paranoids TR01_MS101 and TR03_MS103 Freezes (the same pattern,
gauge from `PRIZE_TR`). TR03 fills its gauge (137 at 510) but the Freeze on
F_TR160 is not taken yet.
