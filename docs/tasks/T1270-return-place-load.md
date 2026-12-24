# T1270: the "go back" place after a load or a direct jump (research)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1270 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1261 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after c80daca8 |

## Question

T1261 kept a door's target for later jumps of kind 3 ("back to the
stored place", `DAT_140717028`). It left two questions open:
- what that place holds after a load or a jump that is not a door;
- whether the exe saves it.

## Exe evidence (headless Ghidra, private notes)

1. **References.** Every reference to `DAT_140717028..0x140717032` was
   listed (RefsTo, and RangeWrites over 0x140716f00..0x140717100).
   - Writers: FUN_1403ffb40 (a door), FUN_1403ff2a0 (no caller found)
     and FUN_14042e500 (`trap_area_set_next_entrance`).
   - Readers: FUN_1403a46e0 (the signal jump) and FUN_1403a4a30 (the same
     place lookup, which returns it without jumping).
   - Nothing else reads or writes it. No block copy covers it either:
     - The only LEAs near it take `DAT_140717018`, the jump target
       FUN_140152990 writes. FUN_1401524e0 and FUN_140152a90 pass that to
       FUN_1401579d0, FUN_140157650 and FUN_140152be0.
     - FUN_140152be0 copies it into the current place, `DAT_140717008`.
     - The save code is not among the references.
2. **Its value at start.** The image's initial bytes at 0x140717028 are
   world 0xff, area 0xff, entrance 0xff, programs -1, 0xffff (DumpData).
   The other place slots around it start the same way. So "no place" is
   the value the process starts with.
3. **Kind 3 does not check it.** FUN_1403a46e0's kind 3 takes the stored
   place as it is and jumps there (FUN_140152990). The four-wonders
   override of 0x86e..0x871 is applied on the way (already in
   `area::progress`).
   - A kind-3 jump with nothing stored would load world 0xff. In the
     story's own order a door always comes first; no run reached that
     case.

So:
- The place is **not saved**, and a load does not clear it. After a load
  it still holds the last door taken in this run of the game, even a door
  from another save loaded earlier.
- A world-map landing, an event jump or a story hop do not change it.
  Only doors and the cup screens' next entrance do.
- After the game starts, nothing is stored until the first door.

## The rewrite

- `enemy::world`'s `NEXT_PLACE` is a process static. It starts as `None`
  and is written only by:
  - `set_next_place` (every door taken, `room_simulate.rs`);
  - `set_next_entrance`.
- Saves and loads (`game_save`, the room's load paths) do not touch it.
  It now lives in the one process as the exe's does (T433).
- A kind-3 jump with `None` does nothing. The exe would jump to world 0xff
  there; the rewrite keeps the safe "no jump".

No code change: the rewrite already behaves as the exe does in every case
a story run reaches.

## Evidence

Private, in kh2-story-flags-out/gh:
- `rf7170.txt`, `rw7170.txt` (references);
- `dd7170.txt` (initial bytes);
- `place3` and `place4` (decompiled FUN_1403a46e0, FUN_1403a4a30,
  FUN_1403ffb40, FUN_1403ff2a0, FUN_14042e500, FUN_140152990);
- `place5` (FUN_1401524e0, FUN_140152a90, FUN_140152be0).

## Checks

| Check | Result |
| --- | --- |
| References and initial bytes read from the exe | PASS |
| Code change | none |
| A run with a load between a door and a kind-3 jump | NOT RUN |
| Comparison with the installed game | NOT RUN |

## Uncertainty

- FUN_1403ff2a0 has no known caller. If some path stores a place through
  it, a later kind 3 could differ from the last door.
- Only the static references were read. A copy through a pointer computed
  at run time would not show up. None of the functions around the place
  slots builds such a pointer.

## Verdict

PASS for the question: the exe does not save the place, and a load or a
non-door jump keeps it. The rewrite matches. P11 is not advanced.

## Next

TT12_WORK_BOX's aid, then BB12's servants (lamp 3).
