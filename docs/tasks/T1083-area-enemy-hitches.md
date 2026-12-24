# T1083 — Hitches with area enemies on: traced; the mission read moved off the frame (#203)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("Yes, trace the stutters").
Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T962 (the
49-against-8 count), T432 (the enemies' read-ahead), T638 (the mission waits for the spawns). Build identity:
local `main` at `eae08ebc` plus this change, Rust 1.99.0 Windows MSVC, release builds with `perf-diag` and with
`perf-diag,perf-trace` in target folders outside the checkout (another thread's uncommitted made-cutscene edits
were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build,
validated at each run; the install was only read.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-issues-out\pass-20261202\` — `hb17.sh` (the runs),
`slow_frames.py` (a trace's frames over a threshold and the spans inside each), `slowcsv.py` (the same from a
`--perf` record), and `runs\t203-*`, `runs\rel-*`, `runs\diag-*` (logs, `frames.csv`, Chrome traces).

## Runs

hb17's crowd fight (`crowd-hb17.json`, `--crowd-tour`, `KH2RW_TOUR_CROWD_SWEEP=1 KH2RW_TOUR_CROWD_END=900`,
`--frames 900`), each about 20 s, with `KH2RW_AREA_ENEMIES=1` and without it. 71 enemies were made in each run
with enemies, as in T962.

| Build | Hitch records over 50 ms (room log), with enemies | without |
|---|---|---|
| Plain release (`rel-*`), three with and one without | 5, 7, 4 (GPU pass timers and captures on, as T962) | 4 |
| `perf-diag` before the change (`diag-base-*`) | 4 | 5 |
| `perf-diag` after the change (`diag-new-*`) | 7 | 2 |

Each count includes the two at tick 0 and 8-11 (the window and the room's start). The runs vary by a few either
way between runs of the same build. With or without enemies, the rest are the same frames:
- the room's start;
- the area's first tick, about 85 ms;
- one or two frames later in the fight, with nothing in the trace that only the enemies' runs have.

T962's 49 against 8 does not come back on this build. That run was made while other threads were building on
the PC; T962 named that as possible.

The traced runs (`t203-with`, `t203-with2`, `t203-none`, frames over 35 ms after the room's start) name what
the slow frames spend:

- **The area's first tick, in both runs.** It reads and builds four things the area needs at once:
  - the command layout (`command_layout::follow`, 10 ms);
  - the ambient bed's first decode (`play_sounds`, 23 ms);
  - two 512×512 effect pages decoded on their first draw (`drive_fx::present`, 13 ms each);
  - without enemies, the mission too.
- **The mission's start (`boss::mission_tick`), with enemies only.** It is 44-49 ms in a traced run and 20-26 ms
  without the trace: opening the indexes (7.5 ms), reading `msn/us/HB17_MS405.bar` (6 ms), and building its
  script. With enemies the mission waits for the spawns (T638), so this cost lands on a frame of its own, which
  goes over 50 ms.
- **The enemies' update (`enemy_battle::tick`), 26-34 ms on a few frames.** One script actor's first step took
  26.5 ms. The other per-actor costs of 8-14 ms were outside the script's step and outside its pose, motion
  effects and colliders, each timed. Each body push writes an unbuffered line to the run's log (12,000-13,000 a
  run with enemies, 600 without), and a run without `--log` had no fewer slow frames.

## Changes

- `boss::mission_tick`: the area's mission file is read and built on a worker (`mission_read`) from the first
  tick its area is current. The mission starts on the first tick that the read is done and the spawns are made,
  and takes the worker's result (`mission_take`). A mission whose worker could not start is read on the spot,
  as before. [Host] Without area enemies, the start now waits a tick or two for the read.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on `boss.rs` | PASS |
| `perf-diag` and `perf-diag,perf-trace` release builds | PASS |
| Traced run with enemies after the change (`t203-new-with`): `mission_tick`'s longest frame | PASS: 20.8 ms, against 48.6 and 44.4 ms in the two traced runs before |
| The mission still starts (`mission_start` HB17_MS405, the same fields) in the runs with and without enemies | PASS |
| Hitch counts before/after | Within the runs' noise (table above); no frame over 50 ms is left that only the enemies' runs have |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- One to three runs of each kind on a desktop that other work shares.
- What is left of the mission's start, about 20 ms, was not split up. It is likely the script's first step and
  the HUD records.
- The 8-14 ms per-actor frames were not traced further than the parts named above.

## Verdict

PASS at run level: with area enemies on, the mission's start no longer takes a frame over 50 ms, and the
remaining hitches are the same ones the run without enemies has.

## Next task

The area's first tick (about 85 ms in both runs): read the command layout and decode the ambient bed and the
area's effect pages during the area's load, instead of on their first use.
