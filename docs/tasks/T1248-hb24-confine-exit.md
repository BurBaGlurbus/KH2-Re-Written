# T1248: Hollow Bastion's HB24_CONFINE_3 ends at a door: a tour aid walks Sora into an exit

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1248 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1235 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 3137de00 |

## Problem

Story step 498 (census row 498, step.sh 497) is in hb24, with programs
[1, 3, 3] and the mission HB24_CONFINE_3. T1235 noted that this step never
finished in test runs, and nobody had looked into why.

The mission script does four things in order:
1. Shows background groups 61 and 63 (`bg_show`, 1:37).
2. Waits 80 ticks.
3. Hides group 61 again (`bg_hide`, 1:36).
4. Waits on its work word 0, which nothing writes.

So the mission never ends by itself. The story moves on through the
area's waiting entry instead: signal 1 with any argument sets flag 0x10c1,
FM_TSUURO2_CLEAR_EXIT, in place. A door raises signal 1 when Sora takes it
(FUN_1403ffb40, `story_events::door`). The step ends when the player walks
out of hb24.

A test run never walked out:
- The combat tour keeps Sora by the enemies.
- The story config stays in the room, so the exploring autoplay that heads
  for exits is off.
- `KH2RW_TOUR_GOTO` put him at an exit zone's centre. hb24's exits are
  mode 2 (`exit_zone_arg`). Such a zone takes only a player who faces and
  moves within about 45° of its way in (`direction_ok`), and a placed Sora
  stands still.

No game code was wrong here.

## Change

`source/main/src/test_room/area_enemies.rs` and
`source/main/src/test_room/room_simulate.rs` [Tour aid]:
`KH2RW_TOUR_GOTO=<tick>:<point>:<back>` takes a third number.
- Sora stands that far before the point's first zone, on the side its way
  in comes from, and turned to go in.
- For the next 90 ticks the field stick walks him that way
  (`area_enemies::tour_walk`).

The two-number form works as before.

## Evidence

Exits in hb24 (map sets m_10 to m_16, points 302 to 308) all have
mode 2. Their zone headings come from the zones' rot_y.

| Run | Settings | Result |
|---|---|---|
| h497a | combat tour | No door, no flag. |
| h497c | `GOTO=400:303` | Sora at the zone centre and still; no exit. |
| h497f | `step.sh 497 1500`, `KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_GOTO=300:306:250` | Sora walks into point 306's zone (to hb23). |

In h497f:
- Tick 316: `exit` from point 306.
- `story_signal` 1 sets flag 4289, FM_TSUURO2_CLEAR_EXIT, with jump None.

The runs and logs are kept in private storage.

## Checks

- `cargo clippy -p main --all-targets --locked -- -D warnings` on
  281dc84a with T1246, T1247 and this change, in a clean worktree: PASS.
- `rustfmt --check` on the two changed files: PASS.
- `cargo test`: NOT RUN (no test covers the tour aids).
- Play by a person: NOT RUN.

## Uncertainty

- [U] Which door background groups 61 and 63 block was not mapped. The
  aid places Sora by point 306 whatever stands in the way. A player may
  have only the door that hiding group 61 opens.
- [I] The mission script keeps running until the area changes. Whether
  the rewrite ends it when Sora leaves, as the game's area change would,
  was not checked.

## Verdict

PASS for the test run of step 497. No game rule changed. P11 is not
advanced.

## Next

The three missions from the brief are done. Next is whatever the owner
picks.
