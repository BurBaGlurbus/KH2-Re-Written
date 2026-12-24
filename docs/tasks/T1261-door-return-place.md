# T1261: a door taken keeps its target for later "back to the door" jumps

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1261 |
| **Gate** | P11 story progression (#189), Light Cycle (#169) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1259, T1260 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after e63f2613 |

## Problem

T1259 left TR02_MS102_FREE's exit open. FREE, the Light Cycle replay,
ends with signal 7. Program 63's entry for that signal jumps by kind 3:
"to the stored place" (`DAT_140717028`, FUN_1403a46e0).

The rewrite filled that place in only two cases:
- `trap_area_set_next_entrance`, the Coliseum cups;
- the entry that answers a door's own signal 1 (`story_events::door`).

A kind-3 jump anywhere else had no place, so it did nothing. FREE ended
with Sora riding on until the track's end.

## Exe evidence (headless Ghidra, private notes)

- FUN_1403ffb40, a type-1 exit point, taking a door:
  - It builds the target from the point's +0x1c area and +0x1d entrance.
    Area 100 maps to world 0x12 area 1; area 101 to world 2 area 40;
    otherwise the current world.
  - It writes the target to `DAT_140717028` (8 bytes), with programs -1
    (bytes 4..7 = -1 and `DAT_140717030` = 0xffff).
  - Only then does it raise signal 1 (FUN_1403aabe0(1)). The door's own
    jump (FUN_140152990) follows when no entry answers.
  - So the target is kept whether or not an entry takes the jump over.
- Writers of `DAT_140717028`: FUN_1403ffb40, FUN_1403ff2a0 and
  FUN_14042e500 (`trap_area_set_next_entrance`). Readers: FUN_1403a46e0's
  kind 3 and FUN_1403a4a30.
- FUN_1403ff2a0 stores a 10-byte place it is given. No caller was found
  (RefsTo and FindPtr list only an unwind entry), so it is not ported.
- In the area scripts (census of the story walk), FREE starts in tr05, the
  I/O Tower's Communications Room. Its signal 0x3d entry jumps by kind 2
  to tr02 program 63. A player walks into tr05 through a door, so FREE's
  kind 3 takes him back to that door's target.

## Change

- `source/game/enemy/src/world.rs`: `set_next_place`.
- `source/main/src/test_room/room_simulate.rs`: every door taken
  (`Request::Jump`) stores its target, programs -1, before the door's
  signal 1 runs.
- `source/main/src/test_room/tour_input.rs` (test aid, T1260's
  `KH2RW_CYCLE_TURN`): nothing is pressed while an event is current.
  - A run that came in from tr05 had the cycle kit ready during the race's
    start event.
  - The aid's attack presses there ended the rider's start motion early.
  - He then rode with the prompts off, into the end wall.

## Evidence

Runs (private run folder), step.sh:

| Run | Build | What | Result |
| --- | --- | --- | --- |
| d508a | this change | step 508 (tr05), `KH2RW_TOUR_GOTO` through tr05's door 5 into tr04 and tr04's door 18 back | both doors taken (237, 665), tr04 then tr05 entered as before |
| d508d | this change + aid | as d508a, then signal 0x3d at 1100 and the Light Cycle aids | FREE starts in tr02; 0x5c at 5119; gate and end 7 at 6427; signal 7 jumps to tr05 entrance 0 (the door's target); tr05 entered, story arrives at 6501 |
| c509f (T1259) | before | FREE by a direct hop | end 7; signal 7's jump: none; Sora rode on to the track's end |
| e220o / e220n | before / this change | step 220: he10's door 21 (answered by signal 1, kind 2 to he06 program 65), then he06's arrival event 106, whose entry jumps by kind 3 | before: event 106 plays and the jump is none; now: the jump is he05 entrance 0 (the door's target), the census' next step |
| e753o / e753n | before / this change | step 753: nm00's door 9 (to nm03 program 57), then event 116, kind 3 | before: jump none; now: nm02 entrance 0 (the door's target) |
| c424m | this change + aid | TR02_MS102B (mission ending with a jump of kind 1) | unchanged from T1259's c424k: end 7 at 5436; signal 7 at 5466 sets `tr02_ms102b` and jumps to tr00; event 110 at 5526 |

## Checks

| Check | Result |
| --- | --- |
| rustfmt on the changed files | PASS |
| `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test` | NOT RUN (the owner keeps the suite small; no test covers doors) |
| FREE exits back to the door's target (d508d) | PASS |
| Doors and a room-jumping mission unchanged (d508a, c424m) | PASS |
| Comparison with the installed game | NOT RUN |

## Uncertainty

- Kind-3 entries also end Olympus events 106, 127 and 210, the Olympus
  door entry of step 253, and Halloween Town event 116. They now jump to
  the last door's target where they used to stay put.
  - That follows the exe's rule.
  - A run that reaches such an entry without a door (a story hop, a
    continue from a save) still has no place.
  - The exe keeps `DAT_140717028` across those cases; where it comes from
    there is not traced.
- The place is not saved; whether the exe saves it is not traced.
- FUN_1403ff2a0's callers are unknown.

## Verdict

PASS: FREE, started from tr05 after a door, ends and goes back to tr05.
The doors and missions rerun are unchanged.

## Next

The owner's choice.
