# T1249: the fight-skip aid waits for the room to settle and for events to end

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1249 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1213 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 7fc1e3eb |

## Problem

The T1258 re-check reran T1211's sweep of the story's mission steps on
the current build. Two steps that ended by themselves in T1211 no longer
did. Both failures came from the test aid `KH2RW_TOUR_DEFEAT`, not from a
game rule.

- **MU09_MS108** (Shan-Yu, step 298). Since T1213 the aid kills a boss
  outright instead of leaving him at 1 HP. It struck at tick 200, while
  the mission's start event was still playing (ticks 109 to 728).
  - The mission script's main thread waits on `event_is_exec` (1:34)
    until the event ends.
  - It then clears its result word (work 0).
  - The DEAD_BOSS signal 4 had already set that word at 201, so the
    death was lost and the mission never ended.
  - T1213's own build (run x298o) fails the same way. In T1211 the
    boss fell to Sora's blow at 923, after the event.
- **HB08_MS102** (step 186). The aid struck at tick 200. The story
  arrived in the room at 202, and signals raised before the arrival are
  dropped (`story_events::tick` clears them).
  - Point 56's DEAD_GROUP (signal 3, argument 56) is what opens points
    57 and 58, the mission's next waves.
  - With it lost, they never came and DEAD_ALL never followed.
  - The room's load took about 27 ticks longer than in T1211 (enemies
    placed at 132, not 105). Three runs and a build were sharing the
    machine.

A player can't strike during the start event or before the room is up.
Only the aid could.

## Change (tour aid only; no game rule changed)

- `source/main/src/test_room/area_enemies.rs`: `KH2RW_TOUR_DEFEAT` does
  not strike in these cases:
  - while an event is current (`current_event::is_current`);
  - in story mode, before the story has arrived at the room's current
    load;
  - in the 30 ticks after either.
- `source/main/src/test_room/story_events.rs`: `arrived(loads)` tells
  the aid which area load the story last arrived at.

## Evidence

Runs, step.sh, `KH2RW_TOUR_DEFEAT=200:30`, 1500 frames:

| Step | Before (current build) | With this change |
| --- | --- | --- |
| 298 MU09_MS108 | r298: boss down at 200, no mission end | y298: struck at 770; end 0x10 at 771; `118_END_L` follows |
| 186 HB08_MS102 | r186: group 56 down at 200, no story signal 3, no more waves | y186: struck at 410; signal 3 runs, waves 57 and 58 come and fall; "Defend the gate" ends with 7; `hb08_ms102` follows |

The aid now strikes later. T1258 reran, with this change, the 94 sweep
steps where the aid had struck during an event, within 30 ticks after
one, or before the arrival:

- None of them got worse.
- TT10_WORK_MIRROR's story signal falls after 1500 frames. In a
  3000-frame run (z106b) the job ends at 1160 and `MISTERY_D_END`
  follows at 2498.
- One run (s359) died when the GPU device was lost. Its rerun, y359,
  clears Larxene's Absent Silhouette.

The runs and logs are kept in private storage
(`%USERPROFILE%\kh2-story-flags-out\runs\`).

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings` (281dc84a with T1246 to T1248 and this change, clean worktree) | PASS |
| `rustfmt --check` on both files | PASS |
| `cargo test` | NOT RUN: no test covers the tour aids |
| Play by a person | NOT RUN |

## Uncertainty

- The 30-tick margin is a choice, not from the exe. It only has to let a
  mission script's thread pass its wait.

## Verdict

PASS for the two steps' test runs. No game rule changed.

## Next

T1258's table.
