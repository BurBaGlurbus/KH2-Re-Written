# T1274: the Struggle replays on the story walk (STRUGGLE_ON2/3)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1274 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1273 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 2e217501 |

## Problem

The walk played the first Struggle replay but not the other two, so
these flags were off it:
- PLAY_STRUGGLE_02 (0x8f0)
- PLAY_STRUGGLE_03 (0x8f1)

The census listed no setter at all for:
- STRUGGLE_ON2 (0x8e9)
- STRUGGLE_ON3 (0x8ea)

tt04's area script offers:
- the second replay (signal 0xa) in program 20, which needs STRUGGLE_ON2;
- the third (0xb) in program 22, which needs STRUGGLE_ON3.

## Findings (mission scripts, private disassembly)

- TT04_MS00 is the first replay, run by tt04 program 182. Its start
  trigger (type 3) calls its set-up routine with 0 and 0x8e9. That routine
  keeps them in the mission's work (words +8 and +12).
- When the replay ends, the end routine runs a trap 0:14 on work +12.
  - It does so only if the score that trap 4:42 reads from work +8 is 10
    or more.
  - The census missed this setter: it reads only flags pushed as
    literals.
- TT04_MS01 (the second replay, program 183) passes 0x8ea the same way.
- TT04_MS02 (the third, program 184) passes no flag.
- After a replay, programs 182 to 184 answer only the end menu: Retry
  (0x8b, the same program) and Quit (0x8d, back to tt04).

## Change

In `area::story_chain` (a development aid):
- `work_flags` follows each trigger of a mission script in a straight
  line:
  - it follows calls; branches fall through; traps leave the stack as it
    is;
  - it reads the literals kept in the mission's work words;
  - it returns those words that a trap 0:14 reads its flag from.
- `take_work_flags` sets those flags when the walk raises a played
  mission's MISSION_COMPLETE, Retry or Quit. [walk: the player wins the
  way that sets them; for a replay, a score of 10 or more.]
- `story_census` now lists these setters as `msn:<name> 0:14 work`.

## Evidence

Private, in kh2-story-flags-out:
- `census41.txt`: hops 1029–1037 play all three replays, each with Retry
  then Quit; then programs 20 and 22 offer the next.
- `flagtable20.tsv` and `.out`;
- `raw/` (the three replays' scripts, disassembled).

| | T1273 (flagtable18) | now (flagtable20) |
| --- | --- | --- |
| story flags ever set on the walk | 1095 | 1099 |
| setters off the walk | 52 | 50 |
| story flags with no setter found | 306 | 304 |
| story flags set at the walk's end | 1084 | 1088 of 1453 |

The four new flags and the steps that set them:
- STRUGGLE_ON2 (1030);
- PLAY_STRUGGLE_02 (1032);
- STRUGGLE_ON3 (1033);
- PLAY_STRUGGLE_03 (1035).

The walk still guesses no flag.

## Checks

| Check | Result |
| --- | --- |
| rustfmt on the changed files | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| full test suite | NOT RUN (owner's rule) |
| The replays played in the game room | NOT RUN |

## Uncertainty

- The straight-line follow suits a start trigger that only stores its
  arguments; a script that picks its flag on a branch would be read
  wrongly. In the census (flagtable19), only TT04_MS00, MS01 and MS02 set
  a story flag with a computed trap 0:14, so these are all the cases.
- The score of 10 was read from the script. What trap 4:42 counts (orbs
  taken) was not traced in the exe.

## Verdict

PASS for the replays on the walk. FAIL for "every flag 1:1": the lose and
fail branches and a few one-offs remain.

## Next

Report the Stage B group, then Stage C.
