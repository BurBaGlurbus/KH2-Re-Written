# T701 — Missions: the widgets' natives (warnings and their sounds, widgets down and up, timer restart, combo counter, count digits, information, return)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, briefed by the coordinator (decomp-guided brief T701). Issues #61 (the mission HUD stub), #163, #175. Gate: development of missions and the mission HUD in the test room; no final gate is inferred. Prerequisites: T318 (mission scripts in the VM), T322 (mission complete/exit/failed), T428 (mission gauges), T550–T554 (counts, combo counter, timer, stopwatch), T615/T638 (readouts, the mission after the spawns).

Build identity: local `main` (written on `26d78e2b`, checked on `f0c8e6d0`); the shared folder also held other threads' uncommitted work (T700, T702–T704), so only this task's paths and hunks are committed. Source: the selected Steam KH2FM build (Steam build 15194255); the install was only read. Plain Ghidra 12.1.4 headless on a private read-only copy of the analysed project, no MCP.

The private PS2 decomp (zcroker/kh2) was used only to find the routines by their mangled `YS::MISSION` names; nothing from it is in the repository and none of its addresses or offsets were used.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\decomp-guided-20261114\t701\`
(runner `gh.cmd`, scripts `scripts\`, decompiles `d\d1`..`d\d5`, vtables `d\vt\index.txt`, references
`d\refs\refs.txt`, the information wrapper's bytes `d\info-bytes.txt`, logs `logs\`). The table-4 wrapper bodies
are the earlier dump in `research\sandbox-20261106\traps4\`. Check logs: `%USERPROFILE%\kh2-t701-out\`
(`fmt.txt`, `clippy.txt`, `cargo-test.txt`, `build.txt`, `frame-limit-rerun.txt`).

## What the executable does

Table 4 (0x140757250) has 21 mission natives that were stubs or recorded service requests. Their wrappers and
what they reach:

- **Guards.** Most natives act only with a mission loaded (FUN_1403a3b50: DAT_142a0ff68 set). Those that change
  a count, a gauge, the combo counter or the timer also want it not ended (FUN_1403a39f0: mission +4 bit 2
  clear). Each widget native also wants its widget made by a record (+0x18 bit 0, set by vtable +8:
  FUN_1403fa0b0 / FUN_1403fa0d0 / FUN_1403fa0f0 / FUN_1403fb170, which also zero the warning sound +0x34).
- **The end sequences** (FUN_1403a41e0 for complete and dead boss, FUN_1403a3800 for failed, FUN_1404334f0 for
  exit) all set mission +4 bits 2 and 4 and stop the clock (FUN_140157060). FUN_1403a3800 plays the record's
  +0x18 sound.
- **Widget vtables** (RTTI): `YS::MISSION_TIMER` 0x1405c4208, `YS::MISSION_COUNT` 0x1405c4248,
  `YS::MISSION_GAUGE` 0x1405c4288, `YS::MISSION_WATCH` 0x1405c42c8, `YS::COMBOCOUNTER` 0x1405c9df8. Slot +0x10
  shows, +0x18 hides, +0x20 puts the warning on, +0x28 off, +0x30 sets the levels.
  - Show: the timer (FUN_1403f9ec0) starts the clock; a count (FUN_1403f9da0) and the combo counter
    (FUN_1403fa730) make their readouts; a gauge (FUN_1403f9e40) puts its value back to its first value.
  - Hide: the timer's (FUN_1403f9fe0) also pauses the clock (FUN_140157130(2)).
  - Warning on (FUN_1403fa4c0 count and combo, FUN_1403fa510 gauge, FUN_1403fa560 timer): the readout's
    warning look, and FUN_1401de0c0 with +0x34 when the widget is shown, not warned yet and the sound is not 0;
    then bit 3. Off (FUN_1403fa1d0, FUN_1403fa200, FUN_1403a4620) clears bit 3; the combo counter's off slot is
    empty (FUN_1403fa880).
  - Only a count's sound (4:46) and the combo counter's (4:53) can be set; the gauge's and the timer's stay 0.
- **Widgets down and up.** FUN_1403fc080 shows every widget not disabled (bit 4) and sets mission +4 bit 0;
  FUN_1403fc0f0 hides every widget and clears it. 4:14 (FUN_1403fb1c0) hides first when up, then shows; 4:15
  (FUN_1403fb4d0) hides when up, else sets +4 bit 1, which keeps FUN_1403a35c0's state 0 from showing them;
  4:21 (FUN_1403fb840) answers bit 0.
- **Counts.** FUN_1403fa230 calls +0x20 only when the warning comes on and +0x28 only when it goes off. 4:50 and
  4:58 call them directly when the state differs; 4:46 sets +0x34; 4:48 (FUN_140433710) replaces decimal digit
  `args[0]` of count `args[2]` with `args[1]` through FUN_1403fa230.
- **Gauges.** 4:28 (FUN_1403fb6f0) is the warning level over the maximum, 4:34 (FUN_1403fb8c0) bit 3, 4:57
  (FUN_140433820) calls +0x20 or +0x28 by `args[0]`. FUN_1403fa310 raises 0x88 / 0x89 only for a shown gauge.
- **Timer.** 4:7 (FUN_1404335a0 → FUN_1403fa5d0) shows a timer not shown, then restarts the clock: down from
  `args[0]` seconds when above 0 (below 0 the maximum is used), else up to the maximum; the pause bit is
  cleared. 4:47 (FUN_140433630) calls +0x20.
- **Combo counter** (mission +0x370). Vtable +0x30 is the count's (FUN_1403fa440): first value, maximum,
  warning level, value = first; the kind-7 record and 4:51 (FUN_1404338b0) use it. A new best (FUN_1403fa790,
  FUN_1403fa8b0) runs the warning check (FUN_1403f9f20) and, when the level is not 0, raises the level to the
  best: the level is the record to beat. 4:25 (FUN_140433830) adds one with `args[0]` as the hold, 4:27
  (FUN_140433840 → FUN_1403fa860) drops it back (0, or the maximum when that is below 0) with its hold and
  warning off, 4:31 (FUN_1403fb600) answers the hits, 4:52 (FUN_1404338d0) the warning, 4:53 its sound.
- **Information.** 4:4 is `mov ecx,[rcx]; jmp FUN_1403a3f60`: below 0 nothing, 0 only when the mission's record
  has an objective (+6), then the message lookup (FUN_1403ad9a0) into the information bar (FUN_14017b710).
- **Return** (4:32, FUN_1403a3ec0): clears +4 bit 4 (not bit 2), the status bit 1 (DAT_142a11400), the mission
  lock (DAT_142a10500 bit 0) and redoes the battle state (FUN_1403ab4a0). **Reset pause mode** (4:23,
  FUN_1403a3e90) clears the pause menu entry of the mission's kind (DAT_142a114a0 + 0x40 n).

## Changes

- `enemy::world`: `MissionLife` (the mission exists, ended, ending, widgets up, widgets held) and
  `Teamwork::life` / `Teamwork::sounds`. `Count`, `Combo`, `Gauge` and `Timer` gain the defined, shown, warning
  sound and warning fields they lacked. The combo counter keeps its first value and warning level.
  `Teamwork::set_gauge` / `set_count` switch the warning only on a crossing and queue the warning sound;
  gauges signal only when shown. New: `gauge_warning_ratio`, `warn_gauge`, `defined_count`, `warn_count`,
  `set_count_warning_se`, `set_count_digit`, `set_max_combo`, `define_combo`, `reset_combo`, `warn_combo`,
  `warn_timer`, `show_widgets`, `hide_widgets`, `activate_widgets`, `deactivate_widgets`, `end_mission`,
  `Timer::restart`. `MissionCall` gains `Information`, `Return` and `ResetPauseMode`.
- `enemy::traps::mission`: the 21 natives above; the existing count, gauge, timer, watch and combo natives
  check the mission, its end and their widget as the wrappers do; the four ends run `end_mission`.
  `traps::service` no longer stubs 4:4, 4:14, 4:15, 4:21, 4:48, 4:50, 4:57 and 4:58.
- `test_room::boss`: the record's failed sound (+0x18) and the whole kind-7 record are read. At the mission's
  start the widgets are marked defined and shown through `show_widgets` (unless held). Each tick the mission's
  absence clears `life` and the warning sounds play. `Failed` plays its sound; `Information` shows the message
  (0 the objective) in the information bar; `Return` lifts `mission_failed`.
- `test_room::room_hud`: count, combo and gauge widgets are drawn only while the widgets are up and their own
  widget is shown (released while down, made again when up).

## Checks

| Check | Result |
| --- | --- |
| Where the checks ran | A scratch clone of local `main` `f0c8e6d0` with only this task's code applied (the shared folder held other threads' unfinished edits); deleted afterwards. T704's `c5814988` landed meanwhile and touches `sora_hp_change` in `boss.rs`, outside this task's hunks. |
| `cargo fmt --all --check` | PASS (`fmt.txt`) |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS (`clippy.txt`) |
| `cargo test --locked --no-fail-fast` | 2064 passed, 1 failed: `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time`, a wall-clock test outside this task, run while other builds loaded the machine; it passed twice on rerun (`frame-limit-rerun.txt`) (`cargo-test.txt`) |
| `cargo build --locked` | PASS (`build.txt`) |
| New unit tests (`traps::mission::count_tests`): widgets down and up (timer pause, gauge back to first, clock restarted); widgets held before they go up, nothing without a mission; a count's warning sound once per coming on, 4:50 / 4:58, silent when not shown; one digit of a count; the combo counter's hold, record-to-beat warning with its sound and stop; a combo counter no record made answers 0; gauge warning ratio and switch; timer restart down, from the maximum and up, timer warning silent; an ended mission ignores changes and Return lifts the lock; information and reset pause mode calls | PASS |
| Room run of a mission with these natives | NOT RUN |
| Comparison with the installed game | NOT RUN |

## Uncertainty

- [I] Which id FUN_1403a3f60 passes to the message lookup for 0 is not visible in the decompiler; the host shows
  the mission's objective.
- [I] FUN_1403fa790's warning check is taken to read the new best (FUN_1403fa8b0 passes it; here the decompiler
  shows no second argument).
- [I] The widgets go up as the mission loads, before its script's first step; the executable's state 0 also
  waits on FUN_1403ac220 and the player's object. A 4:15 in the first step therefore takes them down again
  rather than holding them.
- [U] 4:8 also wants mission +0x6a0 to be 0; what sets it is not traced.
- [U] The counts' and the combo counter's warning look on dk::COUNTER (FUN_14018bd60 / FUN_14018c4a0) and the
  timer's (FUN_14017aef0) are not drawn: the room's counter widget has no warning look yet. The gauges' look
  was already drawn (T428).
- [U] Return's battle state (FUN_1403ab4a0), the status bit 1 and the pause entry (FUN_1403ad5e0); reset pause
  mode's entry: the room keeps none of these. Failed's game-over overlays and jump (unchanged from T322).
- [U] Exit's signal 0xf (FUN_1404334f0 raises it after the mission is deleted) is not raised.

## Verdict

PASS for the trace and the change at unit-test level. The room run and the comparison with the installed game
are NOT RUN, so no gate passes.

## Next

- A census of which installed mission scripts call these natives, then a room run of those missions, and the
  counter's warning look.
- Exit's signal 0xf after the mission is gone; Return's battle state.
