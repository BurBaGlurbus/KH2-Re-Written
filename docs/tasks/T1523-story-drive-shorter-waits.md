# T1523: Test aid: the story drive waits less where waiting never paid (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1523 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1497, T1515, T1521, T1522 |
| **Build/source identity** | KH2RW from local main at e6aec24e plus T1521, T1522 and this change; no exe reading in this task |

## What the kept logs show

The room logs of the runs `ung16` and `ung17` (1222 and 853 steps, both at real time with
other games open), each drive action followed to the step's change or the drive's next action:

| Wait after | Step went on | Drive had to act again | Time lost |
| --- | --- | --- | --- |
| a lock-on | 4 | 370 | 1849 s |
| a defeat (stand-in) | 197 | 273 | 1378 s |
| a warp | 135 | 88 | 570 s (the next room's own first wait) |
| an exit | 143 | 32 | 194 s |
| a talk, gate, zone, object, raised end | 517 | 15 | 88 s |

Every room also waits 5 s before the drive's first step. That one is kept: of 197 rooms that
went on by themselves about one in seven did so between 3 and 7 s, and a shorter wait would
have the drive stand in for them.

## Change

`story_drive.rs`, test aid only (`KH2RW_STORY_DRIVE=1`):

- After a lock-on the next step is due in half a second, unless the step waits for the lock-on
  itself (signal 0x9e).
- After a defeat the next step is due in 2 s if the stand-in has put no one down by then and
  no fighter stands. With anyone down it waits the 5 s as before, for the mission's next wave
  or end.

## Where the time of a fast run goes now

`fastH`, steps 200 to 716, 3534 s: rooms 2011 s of play and 710 s of loading, events 178 s and
358 s, the world map 97 s and 44 s, Gummi flights 122 s and 14 s. Of the loading the largest
part is Sora's kit (263 s over 273 rooms), then the room and map objects (108 s) and the battle
tables and abilities (75 s).

## Checks

| Check | Result |
| --- | --- |
| Steps 200 to 246 with it (`fastG`, `fastH`) against without it (`slowC`, `fastD`): named events | PASS, the same in the same order |
| Actions there | played 53 and 55 against 53 and 51; stood in 17 and 15 against 13 and 15 |
| Story flags of the saves at steps 216 and 242 | PASS, 0 bytes differ |
| Error lines, steps 200 to 716 | 0 |
| Time saved by this change alone | NOT RUN: measured only together with the rest of T1521 |
| `rustfmt --check`, `cargo clippy` on the touched crates | PASS for the touched code |
| Test suite | NOT RUN (project rule) |

## Uncertainty

A mission whose next wave comes between 2 and 5 s after an empty defeat would get a step more
of the drive than before. None showed in these runs.

## Verdict

PASS as a test aid. Next: the run from step 971 to 1239.
