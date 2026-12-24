# T428 — Mission gauges on the HUD, and the Scan gauge for every HP pool

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("yes do all of that": the remaining issues). Issue #53 (its popup-heights and secondary-HP-pool items). Gate: HUD and lock-on in the test room; no final gate is inferred.
Prerequisites: T170, T317-T322 (missions in the script VM), T427. Build identity: branch `issue-53-lock-scan` from local `main` at `e0658a3` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `research\issues-20261106\out\m53a` to `m53o` (decompiles of FUN_1403fc150, FUN_1403f9d00, FUN_1403a31a0's widget kinds, YS::MISSION_GAUGE's vtable, FUN_1403fc080, FUN_1403a35c0, the world-4 trap services, FUN_14018c8f0 / FUN_14018ce90); `research\issues-20261106\missions.txt` (every mission BAR's entries and widget records, from the new `mission_census` tool); runs under `%USERPROFILE%\kh2-issues-out\i53\`.

## What the executable does

- A mission record's sub-records of kinds 4, 5, 6, 7 and 9 each make a widget (FUN_1403fc150): vtable +8 starts it, +0x30 takes the record's three numbers, and the widget joins the mission's list (+0x3d0, count +0x418). When the record's +0x10 is not 0 and the mission has its BAR (+0x60), FUN_1403f9d00 takes the BAR entry pair at +0x10 - 1 (an IMGD, then its SEQD). FUN_1403fa400 then gives the widget the side at +0x12 and the HUD slot 3 plus its place in the list.
- Kind 6 is YS::MISSION_GAUGE. Its show (vtable +0x10, FUN_1403f9e40) sets its value to the first value and makes a dk::MISSION_GAUGE (FUN_14017b750 -> FUN_14018c990, the class T206's limit gauge already draws). FUN_1403a35c0's state 0 shows every widget of the list as the mission starts (FUN_1403fc080), unless the mission's +4 bit 1 is set.
- FUN_1403fa310 (a gauge's new value) ends with the warning. With a warning level, a gauge that starts above it warns at or below the level, and one that starts below it warns at or above it. Warning on (vtable +0x20, FUN_1403fa510) is FUN_14018c8f0: the frame plays group 0 and the cap group 6. Off (+0x28) is FUN_14018ce90: groups 4 and 10.
- 4:19 (FUN_1404337a0) calls the gauge's +0x30 (FUN_1403fa410): a first value, a maximum when not 0, and a warning level.
- The Scan gauge reads the pool the held shape's TARGET record names, from the target's sheet (`index * 12`: HP and maximum, FUN_1403dd440). Damage events reach it only for that pool (FUN_1403d2eb0 / FUN_1403d2c50).

## Changes

- `boss::Mission` keeps each kind-6 gauge that has a layout as a `GaugeWidget`: its number, side, slot and the sheet read from the mission's own BAR (`hud::load_nth`). Every kind 4, 5, 6, 7 and 9 record counts toward the slots. `mission_start` logs the widgets.
- The HUD makes the mission's gauges when the mission starts (`mission_gauges`, `MissionGaugeHud`). Each one follows its value and warning from the mission's shared store, stacks in the HUD slot table at its slot and side, draws from its own sheet, and goes with the mission. `LimitGauge::warn` switches the frame and cap groups.
- `enemy::world::Gauge` gains `first` and `warned`; `set_gauge` keeps the warning; `define_gauge` and the 4:19 service set the first value, maximum and level.
- The Scan gauge shows a shape's own pool: `hp_pool` reads pool `n` of a script object (`Brain::pool`, `ScriptBrain::pool`). Hits record `(pool, HP after)`, and the gauge takes only its pool's events. A secondary pool no longer hides the gauge. `scan_gauge` logs each new target with its pool.
- `data/examples/mission_census.rs`: the research tool that lists every mission BAR's entries and widget records.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` | PASS (32 test binaries, none failed) |
| New unit test: a draining gauge warns at its level, a filling one at or above it; 4:19 redefines them | PASS |
| hb08 program 91 (HB08_MS102), release (`g1`) | PASS for the gauge: `mission_start` lists widget `[0, 0, 3]` (gauge 0, left, slot 3), and the GATES gauge draws in the top left of every capture. The run's own `area_enemies_verdict` fails because program 91 spawns no enemies in 600 ticks, so the run ended with code 1 |
| Three-actor combat tour, tt05 (`s2`) | PASS: the Scan gauge shows the primary pools as before (`scan_gauge`: pool 0, 32/32 and 20/20) |
| A target with a secondary pool on the Scan gauge, in a run | NOT RUN: ENMP rows 25, 114, 138, 172, 200 and 244 have secondary pools, but no supported tour locks onto such a shape |
| A gauge's warning, in a run | NOT RUN (unit test only) |
| Against the installed game | NOT RUN |

## Uncertainty

- Kinds 4, 5, 7 and 9 (YS::MISSION_TIMER, YS::MISSION_COUNT, YS::MISSION_WATCH and the 2D widget) are not drawn and register no height, so a gauge or Scan stack above them is too low by their heights [U].
- The show waits for no event or player check (FUN_1403ac220, FUN_1403ba720 in state 0) and ignores the mission's +4 bit 1 (FUN_1403fb4d0) [I].
- A warning's sound (+0x34) and the sprite fields FUN_14018ce90 resets (+0x4d8, +0xcb8) are not carried over. Bit 30 of 4:19's maximum (+0x18 bit 1) is not traced.
- The gauges stay until the mission goes; whether the clear hides them earlier isn't traced.

## Verdict

PASS for mission gauges on the HUD and the Scan gauge's pool rule in the scenes run; the secondary-pool and warning paths are NOT RUN in play.

## Next

#53: the other mission widgets, camera modes 6 and 8 and the zoom gate, and the dynamic camera-collision objects.
