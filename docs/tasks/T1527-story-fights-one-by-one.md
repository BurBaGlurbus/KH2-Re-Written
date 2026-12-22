# T1527: The story's fights, one by one, won by playing (#221)

- ID: T1527
- Gate: P11 story progression (#221)
- Owner: Claude for burba (story thread)
- Prerequisites: T1522 (checkpoints), T1525 (the full run the list comes from), T1526
- Build/source identity: test exe `KH2RW-s223c`, built 2026-12-22 17:41 EST from local main at
  3943e5ab plus T1526, this aid and other threads' uncommitted work in the same checkout. It does
  not have T1528 (party levels).
- State: PAUSED 2026-12-22 by the owner. The test aid's code is NOT committed.

## Aim

In the full run (T1525) 198 of the 220 fights were ended by the test's stand-in. Here each fight
is played: started at its own step with a normal player's level, HP, gear, abilities and items,
nothing defeated for Sora, and he can die. For a fight not won: is it the game or the test?

## Results so far

"Time" is in game ticks, 60 to a second. HP is at the end, of the most he has.

| Step | World | Mission | Result | Time | HP | What blocked it |
| --- | --- | --- | --- | --- | --- | --- |
| 13 | Twilight Town | TT04_MS107 | won | 415 | 20/20 | |
| 14 | Twilight Town | TT04_MS108 | won | 1091 | 20/20 | |
| 18 | Twilight Town | TT14_MS109 | won | 7202 | 6/20 | |
| 19 | Twilight Town | TT14_MS110 | won | 1682 | 20/20 | |
| 58 | Twilight Town | TT04_MS301 | not finished | 9400 | 15/20 | the test's own time limit, twice; one enemy still stood |
| 61 | Twilight Town | TT32_MS302 | won | 2402 | 20/20 | |
| 64 | Twilight Town | TT34_MS304 | not finished | 9400 | not read | the test's own time limit; a second try was stopped by hand |
| 285 | Olympus Coliseum | HE08_MS106 | won | 3632 | lowest 6/35 | |
| 302 | Land of Dragons | MU02_MS103B | won | 3593 | lowest 31/40 | |
| 310 | Land of Dragons | MU03_MS104 | not finished | 9000 | lowest 29/40 | the goal is the exit; the test does not walk to it |
| 316 | Land of Dragons | MU07_MS106 | won | 3771 | 40/40 | |
| 414 | Port Royal | CA02_MS103 | won | 2212 | 50/50 | |
| 471 | Agrabah | AL00_MS101 | won | 1581 | 43/50 | |

13 tried: 10 won, 0 lost, 3 not finished. Of the 220, 207 are not played yet (9 of them are the
last fights again after the first ending). No fight is known to be unwinnable.

An unattended room ends by itself at tick 9400 (`AUTOPLAY_END`). With a limit of 12000 the runs of
steps 58 and 64 met that end first and left no result; the game did not crash.

## Paused here

- Next fight in the list: step 58, then 64, 77, 79. 152 of the 157 real fights are left in this
  list (`runs/real.txt`), then 54 whose goal is no defeat (`runs/goal.txt`). The list still
  includes 285, 302, 310, 316 and 414 and the like, tried before it was made.
- Step 58 was open when the owner closed the window. It is not counted as lost.
- Code: `test_room/story_fights.rs` and its hooks in `story_drive.rs`, `area_enemies.rs`,
  `story_events.rs`, `tour_input.rs`, `room_simulate.rs`, `reaction_command.rs` and a `mod` line in
  `test_room.rs`: uncommitted in the checkout, and saved as `paused-20261222/fight-aid.patch`.
- Private folder (outside the checkout, "the story folder"): results `runs/sw1/results.jsonl`, logs
  `runs/sw1-1` to `sw1-7`, `runs/fa2`, `runs/fa3`; the fights' saves `runs/sw1/img`; the full run's
  checkpoints `runs/ung20/ckpt`; exe `runs/binAA/KH2RW-s223c.exe`.
- Before the next run:
  1. Make the run script (`fightrun.sh` and `sweep.py`) end for good when its game window is closed
     by hand (the room's log then has `exit` with `window_closed: true`). Now it takes the close for
     a crash and opens the next game.
  2. Let a fight last longer than 9400 ticks (`AUTOPLAY_END`); until then keep `TICKS=9000`.
  3. The drive: walk to the exit when that is the goal (310), and leave the reaction commands alone
     when no enemy stands.
- To resume, on the owner's word only, with no KH2RW game open, in Git Bash in the story folder:

```sh
rm runs/sw1.halt
TICKS=9000 KH2RW_TEST_NO_HD=1 KH2RW_NO_TEST_SHADOW=1 SPEED=max BIN=binAA EXE=KH2RW-s223c.exe python -u sweep.py sw1 runs/real.txt
```

## Checks

| Check | Result |
| --- | --- |
| `cargo check --locked -p main --bin KH2RW` with T1528 | PASS |
| `rustfmt` on `story_fights.rs` and `story_drive.rs` | PASS; the other hooks NOT RUN |
| `cargo clippy` | NOT RUN |
| Every fight played | NOT RUN (13 of 220) |
| Test suite | NOT RUN (project rule) |

## Uncertainty

- Sora's level and gear per step are a judgement of what a normal player has, not measured.
- Donald and Goofy still fought at their level 1 numbers (T1528), so the fights with a party were
  harder than they should be.

## Verdict

BLOCKED: paused by the owner. Next: the three points above, then on from step 58.
