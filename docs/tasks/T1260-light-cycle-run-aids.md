# T1260: test aids that ride the Light Cycle's story missions unattended

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1260 |
| **Gate** | P11 story progression (#189), Light Cycle (#169) |
| **Owner** | Claude for burba |
| **Prerequisites** | T540, T834, T1258 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after d36fcc22 |

## Problem

T1258's sweep could not end TR02_MS102B or TR02_MS102_FREE. The
unattended run's own input threw the rider into walls:

- The autoplay's test blows (AUTOPLAY_BLOWS at 1500 and 1700) knocked the
  rider's facing off the lane.
- The autoplay's camp-menu script opened the menu at 1810. Its pause held
  the race past the run's end.
- The autoplay's walk at ticks 60 to 270 moved Sora before the cycle kit
  had come. In FREE the kit took until about 367, because the test enters
  from hb05. He started off his lane.
- `KH2RW_CYCLE_TURN` could only name a side. A turn whose prompt offered
  the other side was not taken, and the rider crashed at the lane's end.
- The exit gate (point 613, signal 0x52) is narrower than the lane the
  route comes back on. Riding straight missed it by about 600 units.

None of these is a game rule.

## Change (test aids only; no game rule changed)

- `source/main/src/test_room/light_cycle_race.rs`: `KH2RW_CYCLE_TURN`
  takes `arrow`, the side the prompt offers (left when it offers both).
- `source/main/src/test_room/room_enemy.rs`: the unattended run's test
  blows skip Sora on the Light Cycle.
- `source/main/src/test_room/camp_menu.rs`: the unattended run's camp
  script skips a Light Cycle ride.
- `source/main/src/test_room/tour_input.rs`:
  - With `KH2RW_CYCLE_TURN` set, the stick stays centred and Sora does
    not jump. The autoplay's attack presses stay.
  - `KH2RW_CYCLE_GOAL=<x>:<z>`: on the Light Cycle, the stick leans toward
    that room point while it lies ahead within 8000 units and within 1500
    to a side.

## Evidence

Runs (private run folder), step.sh, 12000 to 18000 frames:

| Run | Aids | Result |
| --- | --- | --- |
| c424h | turns `arrow,arrow,arrow,arrow,right,arrow` | point 612 (0x5c) reached at 4129; the gate was missed and the rider crashed at the lane's end at 5442 |
| c424i, c424k | turns as above plus `KH2RW_CYCLE_GOAL=-64:-975` | 612 at 4128 and the gate 0x52 at 5436: MS102B ends with 7 (T1259 is needed for the jump that follows) |
| c509a, c509b | FREE with the autoplay's walk | crashes at 1226 and 2921 |
| c509d | FREE with the stick centred and the goal | the gate at 5464: FREE ends with 7 |

## Checks

| Check | Result |
| --- | --- |
| rustfmt on the changed files | PASS |
| clippy | with T1259 |
| `cargo test` | NOT RUN (aids only; the owner keeps the suite small) |

## Uncertainty

- The 6-entry turn list fits this route only. The fifth turn is the
  junction that offers both sides (mask 3), taken to the right.
- Timing changes with load speed. FREE's enemy riders can still push the
  rider off a lane (T1259's c509e).

## Verdict

PASS for the aids' purpose: unattended MS102B and FREE runs reach the
mission's real exit gate.

## Next

T1259.
