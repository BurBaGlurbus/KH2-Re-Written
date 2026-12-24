# T1452: Stage C run record: Disney Castle, Timeless River, Atlantica, Port Royal, Agrabah, Pride Lands, Halloween Town (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1452 |
| **Gate** | P11 story progression (#189), Stage C (continuous story runs) |
| **Owner** | Claude for burba (story thread, worktree story-189f) |
| **Prerequisites** | T1444 (Stage C part 2, ended in Disney Castle at step 354) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 951f0875 plus T1445-T1449 and T1451 (test builds `binH`, `binI`, `binJ`), worktree `story-189f` |

## Question

Go on from T1444: play Disney Castle and the worlds after it in story order in chained runs, and
run one unbroken process from New Game. Where does it stop, why, and what was played versus
stood in for?

## How it ran

As T1444 (`KH2RW_CHAIN=1`, `KH2RW_STORY_DRIVE=1`, `KH2RW_EVENT_SKIP_AT=30`,
`KH2RW_WM_AUTOPLAY_LAND=1`, a private `KH2RW_SAVE_DIR`). After each stop the chain was started
again from the story-step aid at the step before it, then went on in one process; logs and the
run script are private, outside the checkout. From 2026-12-19 23:12 the runs used a copy of the
executable under another file name: both of my windows had closed at once twice with no error
logged, the first time when the displays went off ("Monitor removed"), the second with nothing
in the logs.

## Gummi routes

Five routes were flown to their goals by the Gummi part's autoplay, each opening the next
world through the goal's world event (T1437), with no stand-in: route 7 (score 44,970, Atlantica),
route 8 (23,980, Port Royal), route 4 (17,990, Agrabah), route 6 (35,920, Pride Lands), route 3
(21,753, Halloween Town). T1444's list of which world each route opens was wrong for routes 3, 4,
6, 7 and 8; it is corrected there from the events' scripts.

## Steps: what did what

From the drive's log; columns as T1444. "HB, PR 2" is steps 440-469: Hollow Bastion 2 and the
short trips it sends Sora on (Port Royal, Timeless River, Olympus) before Port Royal's end.
Steps 498-501 (End of the World, Destiny Islands, Twilight Town scenes) all ran by themselves and
are counted in the total only.

| | DC+TR 351-395 | Atlantica 396-407 | Port Royal 408-439 | HB, PR 2 440-469 | Agrabah 470-497 | Pride Lands 502-526 | Halloween 527-545 | Total 351-545 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| By itself | 19 | 8 | 14 | 21 | 11 | 13 | 12 | 102 |
| Played: walked into the exit | 2 | 0 | 1 | 0 | 2 | 1 | 0 | 6 |
| Played: stood in the zone | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 2 |
| Stood in: enemies defeated | 7 | 0 | 5 | 3 | 1 | 3 | 1 | 20 |
| Stood in: signal raised | 12 | 4 | 12 | 3 | 11 | 3 | 4 | 49 |
| Stood in: warp | 4 | 0 | 0 | 3 | 3 | 4 | 2 | 16 |
| **Played or by itself** | 22 of 45 | 8 of 12 | 15 of 32 | 21 of 30 | 13 of 28 | 15 of 25 | 12 of 19 | 110 of 195 |

Plus five Gummi routes flown and cleared by play. Atlantica's songs were not played: their
mission ends are among the raised signals.

## The unbroken run

- `ung1` (from New Game, one process, T1430-T1444): Twilight Town, Hollow Bastion 1, Gummi route
  2, Beast's Castle and into Olympus, steps 1-247, then stopped at he10: "no player spawn for
  entrance 50". Cause: my two chain runs side by side wrote the same landing config file; the
  hand-over read the other run's programs (reproduced in a minute from its save). Fixed for test
  runs by T1449.
- `ung2` and `ung3` were closed from outside (the displays going off, then the closing above).
- `ung4` (all fixes here) was past step 224 in Beast's Castle in one process when this record
  was written; it is still running.

## Stops, causes, fixes

Numbered on from T1444.

| # | Where | Cause | Fix |
| --- | --- | --- | --- |
| 21 | Timeless River event, step 379 | `F_WI000` holds no texture entry; the model reader refused it and the event | T1445 |
| 22 | Timeless River wi07, step 384 | a walk-in from the last part went on into the next one (the host's ticks start again) and left the mission room | T1446 (aid) |
| 23 | Timeless River event 119, step 391 | voice `wi11901Ape` is not in the install; the event was refused | T1447 |
| 24 | Atlantica lm02, step 399 | the drive waited on an unflagged arrival that had already played | T1448 (aid) |
| — | unbroken run, he10 | two chain runs shared one landing config | T1449 (test) |
| 25 | world map after route 8 | windows closed from outside (displays off) | none (run again; it landed in Port Royal) |
| 26 | Halloween Town event 103, step 529 | `W_NM000` holds no model; the whole event was refused | T1451 |

## Fixes in this record

- **T1445** An object archive with no texture entry loads untextured instead of refusing its
  event. [U] What the exe draws it with is not traced.
- **T1446** [test aid] A walk-in and the drive's room clock end with their area and part.
- **T1447** A voice clip the install lacks is left out of the event, as a missing music track is.
  [U] What the exe does instead is not traced.
- **T1448** [test aid] The drive passes over an unflagged arrival in the room and programs Sora
  stands in: it has played.
- **T1449** [test] Under `KH2RW_CHAIN` each process writes its own landing config file.
- **T1451** An event actor whose archive holds no model is kept with an empty model, as an event
  crowd is. [U] Whether the exe draws anything for it is not traced.

## Checks

| Check | Result |
| --- | --- |
| Disney Castle, Timeless River, Atlantica, Port Royal, Agrabah, Pride Lands, Halloween Town reached their ends in chained runs | PASS (scripted, stand-ins counted above) |
| Gummi routes 7, 8, 4, 6, 3 flown to their goals, the next world opened | PASS |
| One unbroken process from New Game | NOT RUN to the end: `ung4` is still running; `ung1` reached step 247 |
| The fall retry (T1442) | NOT RUN: no fall happened |
| `cargo fmt` on the touched files | PASS |
| `cargo clippy` | not rerun for these edits; T1444's FAIL on lints already on main stands |
| Full test suite | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- Each world started from the story-step aid at the step before its stop; the carried save is the
  chain's own from there.
- A game window closing when the displays go off ends the run. Whether a player loses the game
  the same way was not checked.

## Verdict

PASS for reaching the ends of Disney Castle through Halloween Town in chained runs, with five
Gummi routes flown, and the stand-ins above. FAIL for play without stand-ins (85 of 195 steps
stood in for). NOT RUN for an unbroken run to the end.

## Next

- `ung4` to its end, and its own count.
- The worlds after Halloween Town in story order (the chain is past step 568).
- Reduce stand-ins: talks, lock-ons and mission ends (most raised signals), fights the drive can
  finish by play, Atlantica's songs.
