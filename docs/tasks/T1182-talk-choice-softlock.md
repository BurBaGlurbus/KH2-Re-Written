# T1182 — A field talk's choice takes the player's Up, Down and Decide

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("the game gets softlocked when talking
to an NPC that gives dialogue options"). Gate: development of the test room's field talk only; no gate moves.
Prerequisites: T1159 (the talk window's choice rows), T1180 (the window codes). Build identity: local `main` at
`a5a1108a` plus this change, Rust 1.99.0 Windows MSVC (other threads' uncommitted edits were in the working tree; this
change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was
only read.

Private evidence (outside the checkout):
- T1159's decompiles of FUN_1403bce30 (the window's mode 2) and its runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\jb34`
  (story mode, tt area 32, entrance 50, from the hand-over image `jb29.sav`; Talk at 141, row 1);
- this task's run under the same folder, `runs\t1182a` (`t1182a.jsonl`): a scratch copy of `story_step.sh` pointed at
  `target/release/KH2RW Launcher.exe`, `KH2RW_STORY_EVENTS=1 KH2RW_TALK_PRESS=141 KH2RW_TALK_CHOICE=1`,
  `--frames 400 --autoplay`, `--load-image runs\jb29.sav`, config `.local/test-room/story-tt32-img.json`.

## What was wrong

A page with choice rows (code 0x15, FUN_1403bce30 mode 2) waits for Up, Down and Decide. `talk_tick` read them from the
field's input queues, but it runs after `simulate` in the field's chain, and `simulate` empties the menu Up/Down and the
decide queues every tick (and drops them while Sora is held by the talk). The window never saw a press, so the cursor
neither moved nor decided and the talk never ended. T1159's unattended runs set the presses inside `talk_tick` itself,
so they passed; its "A person's Up, Down and Decide" row was NOT RUN. T1180 (the window codes) did not cause it.

## Change

- `InputQueues` (room_state.rs): `take_menu_up_down` and `take_jump_decide` are `simulate`'s takes; while
  `game.talking` the menu Up/Down and the decide stay queued. `take_choice_presses` is `talk_tick`'s, taken every tick
  of a talk (so a press made while a page reads, or the press closing the talk, goes nowhere else).
- `simulate`: while a talk holds Sora the queues are read even in a tour (`field_presses` still keeps every press from
  Sora).
- `talk_tick`: the choice gets the presses taken at the top of the tick. `KH2RW_TALK_CHOICE` now presses into the
  queues for the next tick, as `room_input` does, so an unattended run's choice takes a person's way through
  `simulate`.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` on the changed files | PASS |
| `cargo test -p main --lib --locked talk_choice_keeps_presses_from_simulate` (new; the presses `simulate` sees during a talk reach `take_choice_presses` once; outside a talk `simulate` takes them) | PASS (1 passed) |
| `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| Release build (`tools/Build-Launcher.ps1`, what `build.bat` runs) | PASS, `target/release/KH2RW Launcher.exe` |
| `t1182a`: jb34's setup, the choice presses now through the queues and `simulate` | PASS. `talk_start` 142, messages 17344 and 17345, `talk_choice` signal 9 at 232 (row 1, "You bet it is!"), `story_signal` 9 → `311a` at 233, `talk_end` 233; as jb34, one tick later. No attack after the talk (Sora's actions after it match jb34's: Walk, Run, Idle, Jump) |
| A person's Up, Down and Decide at the keyboard or pad | NOT RUN |

## Uncertain

- No run before the change through the same path: the old hook bypassed the queues. The cause is read from the
  schedule (`simulate` before `talk_tick` in the field's chain) and the unit test's outside-a-talk case.
- The full suite was not run (standing rule).

## Verdict

PASS at unit, build and unattended-run level; a person at the pad NOT RUN. Next: burba tries the Day 3 "Take It" talk in tt32 (or any NPC with choices) at the pad.
