# T1501: Where Sora stands at hb05's arrival and in al14's carpet ride, against the exe (#221's open questions)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1501 |
| **Gate** | P11 story progression (#221, item 5: open questions against the exe) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1457 (a room with no player at its entrance), T1464 (the carpet body as the player spawn), the area and exit specs of the playable-room research (the spawn routines, traced with plain Ghidra in October 2026; private) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); no rewrite build is involved |

## Question

T1457 and T1464 followed the data. What does the exe do in the two places?

## Finding

Both follow from the exe's spawn routines as they were traced before; nothing new had to be traced,
and one table row was read.

1. **hb05, entrance 50 of programs [5, 0, 8].** The player is not placed by a routine of its own.
   He is an entity of the room's spawn sets like any other, and the exe's spawn step makes an
   entity whose spawn type is "by entrance" only when its entrance number equals the current one.
   [O, the earlier trace] No set of those programs has a player entity for entrance 50, so the exe
   makes no player object in that room: the arrival event plays in a room without Sora and its
   jump moves on. The earlier trace shows no fallback (no first entrance, no origin). [I] T1457
   opens such a room when its programs start with an arrival event that jumps on, which gives the
   same result here.
2. **al14, the carpet ride.** The exe's actor factory hands every object whose table type is 0 to
   the player factory. [O, the earlier trace] The carpet body's row in the object table has type 0,
   as the player's own row and the Light Cycle rider's have (read from the install with the
   `objentry_row` example). [O] So in the ride's programs the carpet body is the player object,
   made where its entity stands in the spawn set. T1464's "the carpet body counts as the player
   spawn" is the exe's rule for this object.

## Differences left

- The rewrite names three objects as player spawns (the player entity, the Light Cycle rider, the
  carpet body). The exe's rule is the table type, so any other type-0 object placed directly by a
  set would be a player there too. None is known in the walk.
- The rewrite refuses a room with no player at its entrance unless an arrival event moves on. The
  exe would load it with no player. No such room is known in the walk.

## Checks

| Check | Verdict |
| --- | --- |
| The carpet body's, the rider's and the player's rows have type 0 | PASS (read from the install) |
| The spawn step's entrance rule and the factory's type rule | PASS at the level of the earlier trace; not traced again here |
| Either place watched in the installed game | NOT RUN |

## Uncertainty

- "No fallback" is the absence of one in the routines traced, not a proof over the whole exe.
- Which player class the factory gives the carpet body (it is not in the factory's list of special
  ids) was not followed.

## Verdict

PASS: both questions answered from the earlier trace and the object table. No code change.

## Next

Left of #221's exe questions: six story flags with no setter found, and what the exe does for an
asset an event names that the install does not have.
