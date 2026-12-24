# T1084 — The skateboard minigames keep their best score (#199)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T490 (the
board, the score signals 0x8c / 0x97), T317-T322 (missions and the score natives). Build identity: local `main`
at `3031c3be` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside
the checkout (another thread's uncommitted made-cutscene edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the five SKATE missions' BARs and their scripts disassembled
(`%USERPROFILE%\kh2-issues-out\pass-20261202\raw\`, `tt07skate.txt`); a plain-Ghidra headless pass on a read-only
project copy (`research\issues-pass-20261202\out\aabe0_ecx.txt`: every FUN_1403aabe0 caller's first argument,
and `out\d1\` FUN_1403fa230); the runs `runs\skate199*` (logs).

## What the game does

- The ARD programs name one mission per skateboard place:
  - TT07_SKATE_01 (tt07 btl 187);
  - HB09_SKATE_01;
  - AL00_SKATE_01;
  - NM09_SKATE_01;
  - CA02_SKATE_01.
- **The score is kept by the mission script.** TT07_SKATE_01's script was read in full; the other four were
  disassembled and not read through.
  - As it starts, it takes record 24 (`score_get`, 4:38) and marks it played (`score_update` 4:37, state 1).
  - Each 0x8c adds its points to count 0 (4:41).
  - Each 0x97, the end of a combo, takes one from count 2 (4:20), which starts at 5.
- **Signal 14 ends the run.** FUN_1403fa230 raises it with the count's number when a shown count falls to 0.
  For count 2, the script writes count 0 into the record with state 3 (`score_update`), lights the count's
  warning if the record improved, and completes the mission.
- Records 20-24 are these missions' bests. Each script takes its own as it starts: AL00 20, CA02 21, HB09 22,
  NM09 23, TT07 24. The exe's cleanup FUN_140540660 unlocks a PC achievement for any of
  them over 4999; that unlock is not built here.

## What was wrong

The room ran every link of that chain except the last. It handled the tick's signals with the records the
script had kept from the tick before. It then loaded the records again from the save, before the script's own
step, and wrote them back after that step. A record that `score_update` changed on a signal was therefore lost
in the same tick. The Struggle counts (`struggle_increment` on a signal) had the same order.

## Changes

- `boss::mission_tick`: the records and the Struggle counts are read from the save before the signals and hits
  run, so what a signal writes reaches the save.
- The run log gets a `minigame_records` event for each record a mission changes.
- `KH2RW_TOUR_SIGNAL` (a tour aid) takes several `tick:code:arg` entries separated by commas.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on `boss.rs` | PASS |
| `perf-diag` release build | PASS |
| tt07 with btl program 187 (`skate-tt07-187.json`), `KH2RW_BOARD_TOUR=1`: the mission starts and the board's points count | PASS: TT07_SKATE_01 starts; Heelflip, ollie, Method Grab and holds bring count 0 to 141; the two combo ends take count 2 from 5 to 3 |
| The same, with three more combo ends from `KH2RW_TOUR_SIGNAL=500:151:0,520:151:0,540:151:0` (`skate199d`) | PASS: count 2 reaches 0, signal 14 (arg 2) at tick 541, record 24 becomes (3, 141) in the save, and the mission completes. Before the change (`skate199c`) the same run ended with no record written |
| The other four SKATE missions in their areas | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The three later combo ends are stand-ins, injected as signals. The board's own 0x97 is the one that ran
  twice in the tour.
- HB09, AL00, NM09 and CA02 were checked only for the record they take as they start. They were not run, and
  their scripts were not read further. CA02's script takes its record with other arguments.
- The achievement call (FUN_140540660, FUN_1400fee50) is not built.

## Verdict

PASS at run level: a skateboard run's score is written to the save's minigame record as its mission ends.

## Next task

Run another world's SKATE mission and see which record it writes.
