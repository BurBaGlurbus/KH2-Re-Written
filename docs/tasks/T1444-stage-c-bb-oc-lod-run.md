# T1444: Stage C run record: Gummi routes, Beast's Castle, Olympus Coliseum, Land of Dragons (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1444 |
| **Gate** | P11 story progression (#189), Stage C (continuous story runs) |
| **Owner** | Claude for burba (story thread, worktree story-189e) |
| **Prerequisites** | T1433 (Stage C part 1, stopped at the Gummi route after Hollow Bastion 1), T1431, T1434 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at d759de6d plus T1435-T1443 (test build `binG`), worktree `story-189e` |

## Question

Go on from T1433's stop: can the chained run clear the Gummi route the game requires, then play
Beast's Castle, Olympus Coliseum, the Land of Dragons and onward in story order? Where does it
stop, why, and what was played versus stood in for?

## How it ran

As T1433: `KH2RW_CHAIN=1`, `KH2RW_STORY_DRIVE=1`, `KH2RW_EVENT_SKIP_AT=30`,
`KH2RW_WM_AUTOPLAY_LAND=1`, a private `KH2RW_SAVE_DIR`. The Gummi part is handed
`--autoplay <dir>` like the other parts. Each world was run from the story-step aid
(`KH2RW_STORY_STEP`) at the step before its stop, then on in one chain; the last run went from
step 291 through Olympus's end, the Land of Dragons, Disney Castle's opening and 100 Acre Wood 1
to Disney Castle. Logs and the run script are private, outside the checkout.

## The Gummi route

The map's chained aid (T1435) places the cursor (logged as scripted, the flight over the map
stood in for) at the next story world's symbol, or, when that world offers no landing yet, at the
drawn route whose clear opens it. From there it is the game's own way: Triangle on the route
opens its menu, Cross the Gummi menu, ship select, the flight on the Gummi part's own autoplay,
the result, its notices and the after-clear list (World Map).

- Route 2 was flown to its goal (score 14,803 and 16,644 in two runs). On the map's return the
  route's world event marked by the goal (T1437) played: scene 504, Beast's Castle open (state
  2, flag 2 cleared), slot 2 open. The run landed there.
- After Beast's Castle, route 5 was flown the same way; scene 510 opened Olympus Coliseum.
- The flights are played by the Gummi part's autoplay (it reaches the goal; it does not aim).
  No route clear was stood in for.

Per route the goal marks one world event (`DAT_1405c83f0`, route − 1, the held one while flag
0x102b is set). The world each opens, from the event's script (op 4, read by
`story_census --world-events`; corrected in T1452, this list first named several wrongly): route
1 the Land of Dragons (0x14), route 2 Beast's Castle (0x15), route 3 Halloween Town (0x17), route
4 Agrabah (0x1a), route 5 Olympus Coliseum (0x1b), route 6 Pride Lands (0x1c), route 7 Atlantica
(0x1d), route 8 Port Royal (0x1f), route 9 none (0x36 when held, which opens Twilight Town). The rewrite never marked them, so no world opened after a clear (stop 16).

## Steps: what did what

From the drive's log, per world; columns as T1433 ("by itself": no action of the drive).

| | BB 216-242 | OC 243-292 | LoD 293-328 | DC 329-331 | HB/100AW 332-349 | Total |
| --- | --- | --- | --- | --- | --- | --- |
| By itself | 7 | 17 | 11 | 3 | 7 | 45 |
| Played: walked into the exit | 2 | 3 | 2 | 0 | 2 | 9 |
| Played: stood in the zone | 0 | 2 | 3 | 0 | 0 | 5 |
| Stood in: enemies defeated | 5 | 3 | 4 | 0 | 2 | 14 |
| Stood in: signal raised | 9 | 19 | 11 | 0 | 7 | 46 |
| Stood in: warp | 4 | 5 | 5 | 0 | 0 | 14 |
| Stood in: object's flag | 0 | 1 | 0 | 0 | 0 | 1 |
| **Played or by itself** | 9 of 27 | 22 of 50 | 16 of 36 | 3 of 3 | 9 of 18 | 59 of 134 |

Plus two Gummi routes flown and cleared by play.

- The Land of Dragons' landing (step 293) was a warp: after Olympus the map's own scene jumped to
  Hollow Bastion (901, 902), the drive warped to Olympus's mushroom step and then to mu00.
- Most raised signals are talks, lock-ons and fights whose end the drive cannot reach by play.

## Stops, causes, fixes

Numbered on from T1433.

| # | Where | Cause | Fix |
| --- | --- | --- | --- |
| 15 | Gummi menu, a never-flown route | its first row (Ship Select while level 1 was never cleared) closed the menu | T1436 |
| 16 | world map after a route clear | the goal's world event was never marked: no world opened | T1437 |
| — | world map, chained | no flight started or handed back under an unattended run | T1435 (aid) |
| 17 | Beast's Castle bb11, step 229 | the explore walk took Sora out of the step's room each time | T1438 (aid) |
| 18 | Olympus event 106, step 249 | music 163 is not in the install; the event was refused | T1439 |
| 19 | Olympus HE05_MS102, step 254 | Sora fell; the game over list waited for a press | T1442 (aid): Continue, fight stood in on the retry |
| 20 | Olympus he17, step 292 | the walk's Final Mix mushroom: an object the drive cannot use | T1443 (aid): its flag, logged |

## Fixes in this record

- **T1435** [test aid] Chained story runs fly the route the next world needs: map aid
  (`world_map/story_aid.rs`), flights start and hand back under `KH2RW_CHAIN`.
- **T1436** The Gummi menu's top row 0 while level 1 was never cleared (`TopChoice::ShipSelect`)
  opens ship select for level 1. [I] The layout's scenes used are mission select's ("body"); the
  exe's own were not traced.
- **T1437** FUN_1401e1ba0 state 0x10 → FUN_1403dead0: a goal reached marks the route's world event
  (`Progress::mark_route_clear`, `world_state::route_event`); the map does it for a returned
  result with end 0, before the queued events play. `story_census --world-events` lists the event
  and link tables.
- **T1438** [test aid] In a raised step's room the unattended stick is centred and the explore walk
  does not head for an exit.
- **T1439** An event music track the install lacks is left out, as the field's music change does.
  [U] What the exe plays instead is not traced.
- **T1442** [test aid] The game over list is answered with Continue under the drive; the step
  is retried with its fight stood in for.
- **T1443** [test aid] A walk step reached by an object (the Final Mix mushrooms) is stood in for by
  its flag; the chained map aims at the next step's world whatever its kind.

## Checks

| Check | Result |
| --- | --- |
| Gummi route flown to its goal by the chain, the next world opened from the goal's event | PASS (routes 2 and 5) |
| Beast's Castle 1, Olympus Coliseum 1, Land of Dragons 1 reached their ends in chained runs | PASS (scripted, stand-ins counted above) |
| Disney Castle's opening and 100 Acre Wood 1 (to step 349) | PASS (scripted) |
| The fall retry (T1442) | NOT RUN: no fall happened in the rerun |
| One unbroken process from New Game with T1434 | NOT RUN in this record |
| `cargo fmt` on the touched files | PASS |
| `cargo clippy -p main -p visual -p area --all-targets` | no lint in the touched files; FAIL on lints already on main (`data/src/worlds.rs` 308 and 342, `boss.rs` 59, `reaction_command.rs` 570, `world_map/made.rs` 222, `creator`) |
| Full test suite | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- Each world ran from the story-step aid at the step before its stop, not in one process from New
  Game. The carried save between the worlds is the chain's own after BB.
- The Gummi part's autoplay reaches the goal; its score and rank are not a player's.
- The exe's own scenes for T1436's ship-select open and the music for a missing track are not
  traced.

## Verdict

PASS for clearing the Gummi routes and reaching the ends of Beast's Castle, Olympus Coliseum and
the Land of Dragons in chained runs, with the stand-ins above. FAIL for play without stand-ins
(75 of 134 steps stood in for). NOT RUN for one unbroken run from New Game.

## Next

- One unbroken New Game run with T1434 and these fixes.
- Disney Castle (from step 350) and onward in story order.
- Reduce stand-ins: talks and lock-ons (most raised signals), and fights the drive can finish by
  play.
