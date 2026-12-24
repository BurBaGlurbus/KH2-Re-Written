# T1259: Space Paranoids' light walls leave when Sora is out of their group's zones

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1259 |
| **Gate** | P11 story progression (#189), Light Cycle (#169) |
| **Owner** | Claude for burba |
| **Prerequisites** | T540, T834, T1258 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after d36fcc22 |

## Problem

T1258 left TR02_MS102B (the Light Cycle escape, sweep step 424) with no
end.

- Its "clock stop" at tick 667 was the test run itself. The run took no
  turn, so the rider crashed into a wall, the game over played and the
  Continue screen waited. T834 already showed that a crash ends in a game
  over.
- With the turns taken (T1260's aids), the rider reached point 612
  (signal 0x5c). The aids then rode him back into the exit gate, point 613
  (signal 0x52). The mission ended with 7 and `tr02_ms102b` was set.
- Four ticks after the gate, the rider hit a wall straight ahead and the
  game over started. It took the screen before the area's signal-7 entry
  could jump to tr00, so the story stopped there. TR02_MS102_FREE did the
  same.

The wall was a light wall (objentry 1018, script `tr_wall`) made by group
point 453. Signal 0x53 turns that point off at tick 1753. In the
executable a light wall then leaves; here it stayed.

## Exe evidence (headless Ghidra, private notes)

- `tr_wall` (F_TR080/090/100) and `tr_block` (F_TR110/120/130) loop on
  trap 1:239 and leave (1:28) when it answers 0. F_CA060 also asks it,
  and only acts while the trap answers 1.
- 1:239 is FUN_14042dbb0. From the AI it takes the object, then the
  object's +0x9e8. It answers 0 when that pointer is set and bit 3 of the
  pointed record's word +4 is clear.
- +0x9e8 is set by FUN_1403b3080 / FUN_1403b4bd0 when a spawn point makes
  the object. It holds the point's unit, the 0x58-byte runtime record,
  next to the spawn entry at +0x9f0.
- Bit 3 of the unit's word is the "zone hit this frame" bit that the area
  tick (FUN_1403ff000, ported in `area::Area::tick`) sets.
  - Each frame the tick clears it.
  - It sets it again while Sora stands in one of the point's zones.
  - It stays clear while the point is off or an event is current.
- The rewrite had 1:239 always answer 1 (`[I]`, "the room keeps no unit
  records").
- FUN_1404216e0 (the ride's crash test) and FUN_140404d60 (Sora's death)
  have no mission-cleared exception: a wall hit after the gate is a game
  over in the original too. So the wall must be gone.

## Change

- `source/game/enemy/src/traps/gimmick.rs`: 1:239 answers 0 for an object
  whose unit has its zone-hit bit clear.
- `source/game/enemy/src/env.rs`: `Env::unit_zone_hit(unit)`. The default
  is `None`, which answers 1 as before.
- `source/main/src/test_room/area_units.rs`: keeps each unit's zone-hit
  bit as the area's last tick left it, and clears the bits when the room's
  units change.
- `source/main/src/test_room/room_simulate.rs`: stores the bits right
  after the area tick.
- `source/main/src/test_room/enemy_script.rs`: the room's env answers from
  them.

## Evidence

Runs (private run folder), step.sh with T1260's aids
`KH2RW_CYCLE_TURN=arrow,arrow,arrow,arrow,right,arrow
KH2RW_CYCLE_GOAL=-64:-975 KH2RW_TOUR_DEFEAT=200:30`, 12000 frames:

| Run | Build | Result |
| --- | --- | --- |
| c424i | before | 0x5c at 4128; gate 0x52 at 5436, mission end 7; crash (motion 0x1e) at 5439, game over 5440; signal 7 at 5442 but no jump |
| c424j | before | captures 5380 to 5445: a wall fills the view ahead of the gate |
| c424k | this change | same route; gate at 5436, end 7, no crash; signal 7 at 5466 sets `tr02_ms102b` and jumps to tr00; the story arrives and event 110 (`110_END`) plays at 5538 |
| c509d | before | TR02_MS102_FREE: gate 0x52 at 5464, end 7; GAMEOVER signal at 5468 |
| c509e | this change | FREE: crashed at 2730. Enemy riders had spawned beside him (group 814 at 2677), and he had drifted 570 units off his lane, probably pushed by them. The gate was not reached |
| c509f | this change | FREE rerun: 0x5c at 4172, gate 0x52 at 5480, end 7, no crash; signal 7 at 5510. Its entry jumps by kind 3 (see Uncertainty), so the rider rode on and fell at the lane's end at 5562 (signal 0x5a, no game over in FREE) |

## Checks

| Check | Result |
| --- | --- |
| rustfmt on the changed files | PASS |
| `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test` | NOT RUN (the owner keeps the suite to the one or two tests a change touches; no test covers this path) |
| TR02_MS102B ends and hands the story on (c424k) | PASS |
| Comparison with the installed game | NOT RUN |

## Uncertainty

- Bit 3 comes from the area tick's port. If that port misses a zone the
  exe tests, walls now leave where the original keeps them.
- Our area tick does not run while a room change or transition is
  pending. The bits then keep their last values.
- Enemy riders pushing Sora off his lane (c509e) were not traced against
  the exe.
- FREE's signal-7 entry (program 63) jumps by kind 3, to the stored
  place `DAT_140717028`. FUN_1403ffb40 and FUN_1403ff2a0 (a door taken)
  write that place.
  - The rewrite uses a door's target only inside that door's own entry
    (`story_events::door`).
  - The test enters tr02 by a direct hop, so no door was taken and the
    jump had nowhere to go.
  - Keeping the door's target for later kind-3 jumps, and finding the door
    that starts FREE in play, are left open.

## Verdict

PASS for TR02_MS102B: it ends and the story goes on to tr00 and event
110. FREE ends at its gate (PASS), but its return jump is open (BLOCKED:
no door in the test, and the stored place is not kept).

## Next

T1260 (the Light Cycle aids used here). Then the Light Cycle's MS102A
clear by real rider kills (#169).
