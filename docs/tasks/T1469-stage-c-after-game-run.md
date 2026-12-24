# T1469: Stage C run record: the after-game, to the walk's last step (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1469 |
| **Gate** | P11 story progression (#189), Stage C (continuous story runs) |
| **Owner** | Claude for burba (story thread, worktree story-189g) |
| **Prerequisites** | T1465 (Stage C part 4, Hollow Bastion 2 to the ending, steps 546-979) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 50f1b332 plus T1466-T1468 (test builds `binT` to `binW`), worktree `story-189g` |

## Question

T1465 stopped on the screen after the staff roll. Go on into the Final Mix after-game in story
order to the walk's last step. Where does it stop, why, and what was played versus stood in for?

## How it ran

As T1465 (`KH2RW_CHAIN=1`, `KH2RW_STORY_DRIVE=1`, `KH2RW_EVENT_SKIP_AT=30`,
`KH2RW_WM_AUTOPLAY_LAND=1`, a private `KH2RW_SAVE_DIR`, the executable under another name).
Runs `pg2` (from step 972), `pg3` (from 1031) and `pg4` (from 1118), each started from the
story-step aid at the step before a stop. Logs and run scripts are private, outside the checkout.

The walk has 1239 steps: after the ending (974-979) the clear is loaded again at "before the last
battle" (eh18, entrance 99), and the after-game runs to the final fight again (1237) and its staff
roll (1239). Its listing goes on with a census of the signals, not more steps.

## Steps: what did what

From the drive's log, each step counted from the run that passed it. T1465's "by itself" column
mixed two things; here they are apart. "By itself" is a step with a flag the game set with no
stand-in. "Passed (no flag)" is a step with no flag (0xffff) that no drive entry names. The drive
only aims for flagged steps, so these were neither played nor stood in for: optional replays,
minigames and Atlantica's free songs. 45 of the 131 are arrivals, whose events play on entry;
28 are mission starts or ends.

| | Steps | By itself | Exit | Passed (no flag) | Defeat | Raise | Warp | Object | Flag | Total |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Mushroom XIII, Data and rematch fights (HB, The World That Never Was, BC) | 980-1025 | 12 | 0 | 10 | 8 | 14 | 0 | 2 | 0 | 46 |
| Twilight Town: Struggle rematches | 1026-1038 | 0 | 0 | 4 | 1 | 6 | 0 | 1 | 1 | 13 |
| Port Royal, HB, Data fights | 1039-1076 | 2 | 0 | 23 | 4 | 8 | 1 | 0 | 0 | 38 |
| Twilight Town, HB, Olympus | 1077-1104 | 0 | 0 | 24 | 0 | 2 | 0 | 2 | 0 | 28 |
| Agrabah | 1105-1114 | 0 | 0 | 10 | 0 | 0 | 0 | 0 | 0 | 10 |
| Atlantica | 1115-1154 | 17 | 0 | 14 | 0 | 9 | 0 | 0 | 0 | 40 |
| Halloween Town, Port Royal, HB | 1155-1170 | 0 | 0 | 16 | 0 | 0 | 0 | 0 | 0 | 16 |
| Olympus cups, Timeless River | 1171-1191 | 0 | 0 | 12 | 0 | 8 | 0 | 1 | 0 | 21 |
| HB, Space Paranoids, Port Royal, Timeless River | 1192-1218 | 5 | 1 | 9 | 0 | 11 | 1 | 0 | 0 | 27 |
| The World That Never Was, the last fight again, staff roll | 1219-1239 | 2 | 0 | 9 | 4 | 5 | 1 | 0 | 0 | 21 |
| **Total** | 980-1239 | 38 | 1 | 131 | 17 | 63 | 3 | 6 | 1 | 260 |

So 39 steps by play or by themselves, 90 stood in, 131 passed over. One Gummi route was flown and
cleared on the way to Atlantica (pg4), with no stand-in.

T1465's count, read the same way: 64 of its 200 "by itself" steps have no flag (34 of them
arrivals).

## Stops, causes, fixes

Numbered on from T1465.

| # | Where | Cause | Fix |
| --- | --- | --- | --- |
| 35 | after the staff roll | the ending screen waits for Save / End Game; the after-game starts from the clear loaded at the title | T1466 (aid) |
| 36 | Twilight Town tt04, step 1035 | the drive's flag stand-in (T1463) was spent once per room load; the Struggle rematches need it at steps 1032 and 1035 in one load | T1467 (aid) |
| 37 | world map after Atlantica's first song, step 1121 | the landing aid aimed at the first unflagged step of the whole walk (a Hollow Bastion step a part-way start left behind), not the drive's | T1468 (aid) |

## Fixes in this record

- **T1466** [test aid] In a story chain test, the ending screen keeps the clear (the save handed
  over, as Save writes it) after 300 ticks and starts the field on it at eh18 entrance 99, as
  the title's Continue would. The room's sources come from the last room config of the chain.
  Its first build left the ending screen running over the new room; the second closes it.
- **T1467** [test aid] The drive's flag stand-in is spent per step, as its other stand-ins are.
- **T1468** [test aid] The world map's landing aid starts from the drive's floor (T1454/T1460).

## Checks

| Check | Result |
| --- | --- |
| After-game steps 980-1239 reached in chained runs, to the second staff roll | PASS (scripted, stand-ins and passed steps counted above) |
| Clear loaded again after the ending in a chain run, field at eh18 | PASS |
| One unbroken process from New Game | NOT RUN to the end: `ung7` (build `binS`) was past step 376 (Pride Lands) when this record was written |
| `cargo fmt` / `rustfmt --check` on the touched files | PASS |
| `cargo clippy` | not rerun for these edits; T1444's FAIL on lints already on main stands |
| Full test suite | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

The runs log a render error ("Use-after-free: attempted to copy element data") from Bevy's slab
allocator about a hundred times per run. Part 4's runs logged it as well. Not looked into here.

## Uncertainty

- The 131 unflagged steps were not played: the drive has no flag to tell when they are done.
- The Data and rematch fights and the Struggle matches were all stood in for (defeats and
  mission-end signals).
- T1466 stands in for the person's Save and Continue. The save menu and the title were not
  driven.

## Verdict

PASS for reaching the walk's last step in chained runs with the stand-ins above. FAIL for play
without stand-ins. NOT RUN for an unbroken run to the end.

## Next

- `ung7` to its end, with T1466-T1468 in a later build.
- Steps without flags: tell from the room's state when each is done (mission results, event
  ends), so they count as played or stood in for.
- Fights and minigames by play rather than stand-ins.

## Stopped here (2026-12-20)

The owner asked to stop. Where things stand:

- The chained runs reached the walk's last step (1239). Nothing is running.
- The unbroken run `ung8` (build with T1466-T1468) started from New Game at 06:03 local. It
  stopped by itself at 08:52 in one process, at step 688: Timeless River tr09, event 210. The
  cause was my private run script: it makes 10,000 numbered log folders ahead, and the room count
  passed them ("Test room rejected: The system cannot find the file specified"). This is not a
  game stop.
- To resume: give the run script more log folders (or make them as rooms start), then run the
  unbroken New Game run again. After that, the open items under Next and T1465's Uncertainty.
