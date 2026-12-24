# T1276: Day 1's tutorials end through their mission exit on the walk (105_END_L)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1276 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1040, T1275 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 3f225c8f |

## Problem

tt07's three Day 1 tutorial missions (TT07_MS101/103/105, programs 95, 97
and 99) each have two entries with the same story flag:
- signal 0x26 jumps straight to the next tutorial's program;
- signal 0xf, the mission's exit, goes back to the tt07 map, where the
  next scene (event 105 for 104_END_L, event 107 for 106_END_L) plays
  before the next tutorial.

T1040 found that a finished tutorial exits its mission (its script's 4:22
raises 15 when the second window closes). Both entries have the same
flag, so the walk's rank tied them and the walk took 0x26. That skipped
tt07 program 3, so scene 105 and its flag 105_END_L (0x081c) were never
set on the walk.

## Change

- `story_chain::rank`: between entries with the same flag, the 0x26 entry
  ranks after the others, so the walk takes the mission's exit (0xf) as
  the game does. The 0x26 entry is now recorded as a branch (T1275).
- `story_census --program-writers <place> <slot> <program>`: lists the
  story flags whose flag script writes that program into a place's slot.
  It is a development aid for finding which flag opens an off-walk entry.

## Evidence

Private, in kh2-story-flags-out:
- `census42.txt` (compare it with `census41.txt`).

The walk is still 1239 hops. Hops 5–9 now read:
- TT07_MS101 0xf → tt07 [0,0,3] event 105 (105_END_L) → TT07_MS103 0xf;
- tt07 [0,0,4] event 107 → TT07_MS105 0xf.

Before this change, the walk reached event 107 later, at hop 14.

Results:
- story flags set at the walk's end: 1089 of 1453 (was 1088);
- no flag guessed.

## Checks

| Check | Result |
| --- | --- |
| rustfmt, `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| full test suite | NOT RUN (owner's rule) |
| in game: tt07 tutorials 95 and 99 exit through 15 to events 104/108 | PASS earlier (T1040); 97's exit to 105 NOT RUN here |

## Uncertainty

What raises 0x26 in the game is not traced. The walk only treats it as
the other way out of the tutorial.

## Verdict

PASS: 105_END_L is on the walk.

## Next

The remaining one-offs (T1277 onward).
