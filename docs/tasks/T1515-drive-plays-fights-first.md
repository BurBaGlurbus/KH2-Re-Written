# T1515: Test aid: the story drive plays a room's fight before it stands in for it (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1515 |
| **Gate** | P11 story progression (#221, item 3: steps played instead of stood in) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1497 (played talks, gates, lock-on), T1511, T1514 |
| **Build/source identity** | KH2RW from local main at 03f1f8cf plus this change (test build `binG2`); no exe reading in this task |

## What it is

Until now a fight on the story walk was ended by the defeat stand-in: every fighter in the room
was put down by the debug menu's defeat, with Sora made invincible. This task has the drive
try the fight first.

## Change

Test aid only (`KH2RW_STORY_DRIVE=1`); nothing here runs in a normal game.

- `area_enemies.rs`: every 5 ticks the drive is told which fighters stand (the object types the
  stand-in would put down) and how the nearest lies from Sora.
- `story_drive.rs`:
  - Before the defeat stand-in the drive plays the fight for up to 12 periods (5 s each): Sora
    is not invincible, locks on, runs at the nearest fighter (`chase`) and strikes once it is
    near (`attack`). It gives the fight up after 2 periods in a row with no fighter down (a
    boss's health is beyond this), and the stand-in follows as before. A fight won this way
    ends as a player's does: the unit's count or the mission's own script. The log line is
    `play`, with the fighters standing, those down since the last period and the distance.
  - An exit is aimed at by its jump zone (option 0, the one FUN_1403ffb40 jumps from), not the
    point's first zone, and an exit to a room the story has shut is not taken as open, in the
    room and in T1512's route.
  - The drive's walk into an exit is one helper (`walk_into`), and the log of a walk between
    rooms carries the exit's zones and direction argument.
- `room_simulate.rs`: the stick follows `chase` while a fight is played.

## Steps and evidence

Logs are private, outside the checkout. Chain runs with the test room's Shadow kept out, one
start step each; `played.py` in the private run folder counts the fights.

| Run | From step | Result |
| --- | --- | --- |
| `tb1` | 188 | step 189 (waves of four): 7 fighters down over 12 periods, the fight ended by itself |
| `tb3` | 59 | step 61 (3 fighters) won by play; step 64 (a boss) and 77 given up after 3 periods |
| `tc3` | 78 | steps 79 (1 fighter) and 80 (3 fighters) won by play; step 81 given up |
| `tb2`, `tc2` | 231, 233 | steps 235 and 240 given up; Sora fell at step 241 after 240's fight (health is carried), and the retry after the fall passed |
| `td3` | 16 | step 18 given up (last build) |

Fights won by play: 4 of 11 tried (steps 61, 79, 80, 189). The others went to the stand-in as
before.

## Checks

| Check | Verdict |
| --- | --- |
| A fight with a few common enemies is won with no stand-in | PASS (steps 61, 79, 80, 189) |
| A fight the drive cannot win goes to the stand-in and the step passes | PASS (steps 64, 77, 81, 235, 240) |
| A fall during or after a played fight is retried and passes | PASS (step 241, twice) |
| The jump zone and shut-room changes change a step's result | NOT RUN (no step seen where the first zone is not the jump zone) |
| Steps 191 and 234, whose exit did not take Sora out | FAIL (still warped; the zone log added here was not read: the run was stopped) |
| A whole unbroken run with played fights | NOT RUN |
| Installed game compared | NOT RUN |
| `rustfmt --check` on the files | PASS |
| `cargo clippy -p main` | PASS for these files (9 older warnings elsewhere) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers this path) |

## Uncertainty

- Sora's health is carried from a played fight into the next rooms and the drive does not heal,
  so a long run will have more falls than before. Each costs a retry; whether that adds up to
  trouble over 1239 steps is not known.
- An unwinnable fight costs about 15 s more than before, a won one up to 60 s. With about 150
  fight steps a whole run may take half an hour to an hour longer.
- The fighters counted are the types the stand-in puts down; a fight that ends on something
  else (a timer, a count, a gauge) is not helped by this.

## Verdict

PASS at the level of the short runs; a whole run on it is NOT RUN.

## Stopped here (2026-12-21, 15:45 local)

The owner asked to stop and closed the game windows. Nothing of this thread's is running: no
game, no run script, no build.

**Rule from the owner from now on: never more than ONE KH2RW game open at a time, short tests
included.** No second run beside an unbroken run, no two short tests side by side.

Where each run stood when its window was closed (all from New Game in one process, 0 error
lines and 0 "Use-after-free" lines in each; none was a crash):

| Run | Build | Last step | Played | Stood in |
| --- | --- | --- | --- | --- |
| `ung16` | T1508 to T1510 | 1222 of 1239 (through the ending, the Ending save and the title's load; stood at 1222 by the fault T1513 fixes) | 445: exits 84, gates 88, lock-ons 212, talks 38, zones 23 | 593: defeats 283, raised ends 169, warps 124, objects 13, flags 4 |
| `ung17` | adds T1511 | 853 | 366 | 395 (and 53 fights left to end by themselves) |
| `ung19` | adds T1512, T1513 | 404 | 234 | 139 |
| `ung20` | adds T1514 (local main 03f1f8cf) | 282 | 145 | 85 |

No run has reached step 1239 in one process on a build with T1513. That is the open item.

Kept, in the private run folder outside the checkout: each run's room logs and its last
hand-over save under `runs/<run>/` (`ung16` also has its clear save), the builds under
`runs/bin*` (`binF2` is local main 03f1f8cf; `binG2` is this task's commit), and the tally
scripts. The world map landing files are in the checkout's ignored `.local/test-room/`.

Can a run pick up where it stopped? Not as an unbroken run: the chain has no start from a
run's hand-over save, so the unbroken run has to start from New Game again (about 5 to 6 hours
alone on the PC). A piece run can start at any walk step with the story-step aid (the run
script's second argument, `KH2RW_STORY_STEP`), from the walk's own state, as the earlier
stretch runs did; that tests the steps after it but is not the #221 run.

To resume, one game at a time:

1. The unbroken run, alone: in the private run folder,
   `KH2RW_CHAIN_TITLE=<checkout>/.local/test-room/title-01.json KH2RW_STORY_DRIVE=1
   KH2RW_WM_AUTOPLAY_LAND=1 KH2RW_EVENT_SKIP_AT=30 BIN=binG2 EXE=KH2RW-s192e.exe TO=86400
   bash chain3.sh <new tag> 0 3000 40000` (the last two numbers are the log folders made
   ahead and the room limit). `BIN=binF2 EXE=KH2RW-s192a.exe` is the same without the played
   fights, if their falls get in the way.
2. Watch it with `where2.py <tag>` and `played.py <tag>`; it is done at step 1239 with the
   Ending save, the title's load and exit 0, and then gets its own record.
3. Only when no run is going: a short piece run for steps 191 and 234 (start at 190 and 233)
   to read the `zones` of their exit in the `exit` log line.

Unfinished: the unbroken run to 1239; steps 191 and 234; fights the drive cannot win (bosses,
flyers, single strong enemies); the warps between worlds (84 to 124 a run), which need the
world map played; step 573's high gate; the subtitle placeholder, left as it is until the
owner answers.

## Next

The unbroken run on this build, alone on the PC.
