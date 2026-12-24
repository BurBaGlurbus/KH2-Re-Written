# T1433: Stage C run record: New Game through Twilight Town and Hollow Bastion 1 (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1433 |
| **Gate** | P11 story progression (#189), Stage C (continuous story runs) |
| **Owner** | Claude for burba (story thread, worktree story-189d) |
| **Prerequisites** | T1263 and later census records, T1430, T1431, T1432, T1434 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at d289f824 plus T1430-T1432 (test builds `binC`/`binE`), worktree `story-189d` |

## Question

Stage C: one chained run from New Game, carrying the save from room to event to room and over the
world map, world by world. Where does it stop, why, and what was played versus stood in for? Do
the world map's unlocks come from the story flags?

## How it ran

- `KH2RW_CHAIN=1` with `KH2RW_STORY_DRIVE=1` (T1431), `KH2RW_EVENT_SKIP_AT=30` (each event skipped
  at frame 30, its END flags set as Skip Scene does), `KH2RW_WM_AUTOPLAY_LAND=1`, and
  `KH2RW_SAVE_DIR` private to the run.
- The run starts at story step 1 on New Game (`KH2RW_STORY_STEP=0`). The rest is one process
  handing over as play does.
- The run script and logs are private, outside the checkout.

**Record run, part 1 (New Game → step 136).** It went on its own through Day 1 to Day 6 in tt03.
It then quit: the GPU was out of memory (T1434).

**Part 2 (resumed at step 136, same build).** It went through Day 6 and the end of Twilight Town.
Event 810 handed over to the world map, which landed in Hollow Bastion. Hollow Bastion 1 played
through (steps 205-215) and returned to the world map. The run stopped at the stop below.

## Steps 1-215: what did what

From the drive's log. "By itself" means the step fired with no action of the drive (arrivals,
walks the story does, mission ends, events). The other rows name the drive's last action before
the step fired.

| | Steps 1-136 | Steps 137-215 | Total |
| --- | --- | --- | --- |
| By itself | 89 | 43 | 132 |
| Played: walked into the exit | 6 | 9 | 15 |
| Played: stood in the zone | 1 | 1 | 2 |
| Stood in: enemies defeated (`defeat`) | 5 | 9 | 14 |
| Stood in: signal raised (`raise`) | 32 | 11 | 43 |
| Stood in: warp | 3 | 6 | 9 |

Twilight Town's jobs (Day 2):
- **Played and paid** by their own scripts (`script_munny`): Mail Delivery, Cargo Climb,
  Grandstander, Bee Bother, Junk Sweep.
- **Not finished:** Poster Duty, within the drive's 7000 ticks.

Most raised signals are talks or lock-ons, which the drive cannot play yet: Hayner's, Seifer's,
the Day 1 chase, the Twilight Thorn. `defeat` steps include missions that then ended by their own
code (Hollow Bastion's HB09_MS101 and HB08_MS102 ended with code 7).

## Stops, causes, fixes

| # | Where | Cause | Fix |
| --- | --- | --- | --- |
| 1 | any skipped event | it waited for capture frames that never come | T1430 |
| 2 | every room part | the story-step aid jumped again in each part | T1430 |
| 3 | tt07 job board | the drive skipped flagless board steps | T1431 (aid) |
| 4 | Day 2 jobs | raising a job's signal skips its pay | T1431: per-job aids |
| 5 | tt08 event 297 | subtitle 0x47d3 is in no English archive; the event was refused | T1432 |
| 6 | exit walks | the autoplay's camp menu froze Sora mid-walk | T1431: quiet under the drive |
| 7 | Day 1 again | the shared hand-over save of another run | private save dir (run setup) |
| 8 | after tt23 event 410 | a capture after the hand-over crashed its observer | T1430 |
| 9 | tt14, Day 6 | the party notice's camp waited for a press | T1431: the drive closes it |
| 10 | tt27 recaps | the drive re-took the first recap door | T1431: flagless steps once |
| 11 | world map | the map run got no autoplay (aid named `MAP`, the program is `wm`) | run setup |
| 12 | world map | the map tour ended at tick 1060, before its arrival scenes were done | T1431: end at the jump |
| 13 | tt03, Day 6 | GPU out of memory: every part's 2D sheets were kept | T1434 |
| 14 | world map after HB1 | landing on Beast's Castle: "You can't land on worlds not connected by Gummi Routes" | none: the game's own rule (below) |

## Where it stops

Stop 14. After Hollow Bastion 1, every next world needs a Gummi route cleared first. The map
refuses the landing with the game's own message, which is right. The story walk models that
flight as given. The landing aid does not fly a route, so the chained run cannot go on to
Beast's Castle until the drive flies the Gummi route (the Gummi part exists: T438, T900).

## World map unlocks come from the story flags

No `--all-worlds` was passed (the map's log shows an empty story range). The world records
(state, landing set, flags) and symbol slots came from the carried save:

- **First visit, from TT:**
  - Twilight Town and Hollow Bastion have state 2 (landable).
  - Beast's Castle (5) and the Land of Dragons (8) have state 1.
  - The rest are 0.
  - Queued scene 502 (Chip and Dale) played.
- **Second visit, after HB1:**
  - Beast's Castle, Hollow Bastion and the Land of Dragons have state 2, with their landing sets.
  - Olympus Coliseum (6) has state 1.
  - Scenes 503 and 1880 played.
  - Symbol slots 0, 1 and 12 opened.

Each change matched a story step the run had reached.

## Checks

| Check | Result |
| --- | --- |
| Chained run New Game → HB1 end → world map, in two parts | PASS (scripted run, stand-ins counted above) |
| World map state from story flags, not all-worlds | PASS (two visits) |
| One unbroken process from New Game | FAIL before T1434 (out of memory at step 136); after T1434 NOT RUN as a whole |
| Played without stand-ins | FAIL: 66 of 215 steps stood in for |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- A skipped event sets what Skip Scene sets. Events played to the end were not part of this run.
- "By itself" can hide a step that fired because of the drive's previous action.
- The record is in two parts. After T1434 the part-1 failure is gone over a 7-minute chain, but not
  over the whole run.

## Verdict

PASS for reaching Twilight Town's end, Hollow Bastion 1 and the world map in a chained run.
NOT RUN for the next world (it needs a Gummi route), and NOT RUN for a play-only run with no
stand-ins.

## Next

- The drive flies the Gummi route from the map (Asteroid Sweep), then Beast's Castle onward.
- Talk and lock-on steps in the drive, to cut the raised signals.
- Repeat jobs until Day 2's 2000 munny.
- One unbroken run from New Game after T1434.
