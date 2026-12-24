# T1511: Test aid: the story drive walks out a door for an entry any door answers (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1511 |
| **Gate** | P11 story progression (#221, item 2: steps played instead of stood in) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1502 (the drive walks through a door that has its own signal), T1510 |
| **Build/source identity** | KH2RW from local main at cfbadf9d plus this change (test build `binA2`); no exe reading in this task |

## Fault

29 steps of the walk wait for signal 1 with no argument: 23 in rooms with no mission, 6 after a
mission. The drive raised the signal itself for all of them. Signal 1 is a door's own signal
(T1502), and an entry with no argument is answered by any door that has no entry of its own: the
step is "Sora leaves the room".

A table of the 70 missions whose end the stand-in raised in run `ung13` also showed that the
stand-in put the first wave down and raised the end before the next wave had come.

## Change

`story_drive.rs`, `area_enemies.rs`, test aid only:

- For signal 1 with no argument Sora walks into a door: the one to the walk's next room when
  there is one, else the first with no entry of its own; up to three doors a step. In a room
  with a mission, only after the mission has ended and no enemy went down in the last period.
- While the defeat stand-in still puts enemies down in a running mission, the end is not raised:
  up to 4 more periods (`fight`), and 2 for a mission that has ended and is closing.

## Steps and evidence

Logs are private, outside the checkout. Chain runs with the test room's Shadow kept out:

| Run | Build | From step | Result |
| --- | --- | --- | --- |
| `sp2` | `binZ` | 186 | 187 and 190: a door walked into, signal 1 answered by the step's flag |
| `sp3` | `binZ` | 889 | 890: the mission ended by its script after the stand-in's defeat, then a door |
| `sq1` | `binA2` | 113 | 114: the job's mission ended by itself in the extra period; 115: a door |
| `sq2` | `binA2` | 152 | 153 and 159: a door |
| `so1`, `so2` | `binY` | 163, 425 | 164 and 426: every enemy down, the mission did not end; raised as before |

## Checks

| Check | Verdict |
| --- | --- |
| Steps 115, 153, 159, 187, 190, 890 go by a door | PASS (the runs named) |
| Step 114's mission ends by its script | PASS (`sq1`) |
| Steps 164 and 426 end without the raise | FAIL (see Uncertainty) |
| The other 23 door steps | NOT RUN |
| The whole walk on this change | NOT RUN |
| `rustfmt --check` on the files | PASS |
| `cargo clippy -p main` | PASS for these files (9 older warnings elsewhere) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers this path) |

## Uncertainty

- Step 164's mission (script `ms_attackend`, listed privately) ends on a count's maximum, Sora's
  HP minimum or the time running out, not on the enemies' defeat: the stand-in's defeat keeps it
  from ending. Its count rose by the drive's own attack presses before the defeat. Missions of
  this kind need play, not defeat.
- A door of a room with no next-room exit is taken by list order; an entry that jumps nowhere
  then leaves by that door's own way.
- The extra periods cost run time: up to 1200 ticks a mission.

## Verdict

PASS at the level of the runs named; the missions that do not end by defeat are open.

## Next

The drive plays a mission (its own attack presses) for some periods before the defeat stand-in.
