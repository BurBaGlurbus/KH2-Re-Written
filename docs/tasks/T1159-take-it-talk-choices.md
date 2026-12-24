# T1159 — Day 3's "Take It" talks and the talk window's choices (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the story chain's field talks only; no gate moves. Prerequisites: T1040/T1041 (the story chain), T1150 (a taken
command raises signal 0x1f). Build identity: local `main` at `c0440e50` plus this change, Rust 1.99.0 Windows MSVC, a
`perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout):
- earlier plain-Ghidra decompiles of the talk and window code, reread for this task: FUN_1403a8b10 (the command
  dispatcher's talk cases), FUN_140401410, FUN_140400f90, FUN_1403ec260 (the talk script's ops),
  FUN_1403bb2d0, FUN_1403bb700, FUN_1403bce30, FUN_1403bbeb0, FUN_1403bcd40 (the window's choice), FUN_1403b0280
  case 0x15 (the text's choice row);
- the installed tt32 area, the three NPC models, `libretto-tt.bar` and `msg/us/tt.bar`, copied with `file_dump` and
  read with `ard_sets` and private scripts (`%USERPROFILE%\kh2-issues-out\pass-20261202\objdump`, `tt32_sets.txt`);
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\jb30` .. `jb37` (`chain.sh`, story mode in tt area 32,
  entrance 50, from the hand-over image `jb29.sav`).

## What was left

T1040 ended Day 2's chain further on. Running on into Day 3 (events 206 .. 310 play), the chain stopped in tt32
(entrance 50, programs [1, 0, 1]). The area waits for signals 9, 10 and 11 (events 311a, 311b and 311c), then 76
(event 311). Nothing raised them.

## What the game does

- The three NPCs of set `m_50` (F_TT140, F_TT150, F_TT160) have the spawn command 558, "Take It", and the talks
  1083, 1085 and 1084.
- Command 558's dispatcher case is 0x1f, the same as "Talk" (command 31). FUN_1403a8b10 starts a talk for case 0x1f,
  whatever the command's id is.
- Each talk has two messages:
  - the first describes the item (the blade, the staff, the shield);
  - the second is a question, "Is strength important?", with two rows. Each row is code `0x15 s`, where `s` is the
    signal the row raises: 0x33 for "Not really.", and 9, 11 or 10 for "You bet it is!".
- The talk window's choice (FUN_1403bce30, mode 2):
  - It starts when a page's text is complete and the page has rows.
  - The cursor (window +0x420, the box's sequence) plays group 1. Decide plays group 0 with se000 #2; Up and Down
    move between rows with se000 #1.
  - Once the decided cursor has played out, the row's signal goes to FUN_1403aabe0(s, 0). The window then goes to
    its next page or ends.
- Text drawing (FUN_1403b0280 case 0x15) moves the pen 32 right and gives the window the row's cursor place
  (FUN_1403bcd40): 32 right of the pen and half a line up, in the window's layout space.
- The area's own script (ARD entry 11, `tt_leveluptype`, started by the evt program's op 0x0a) takes signals 9, 10
  and 11. Day 3's events 311a/b/c follow on the same signals.
- Talk script op 3 calls FUN_1403aabe0(n, 0) (FUN_1403ec260), so its signal reaches the mission and the area's
  entries.

## Changes

- `field_npcs`: a townsperson talks when its spawn command's dispatcher case is 0x1f, not only for command 31.
- `field_npcs::talk_tick`:
  - while a page's rows show, the pad's Up, Down and Decide go to the window;
  - the decided row's signal is raised (`talk_choice` in the log);
  - talk script op 3 also raises its signal, except a world screen's, which still opens the screen.
- `dialogue::Text`:
  - `page_choices` lists the page's row signals;
  - drawing a row moves the pen 32 right and keeps the cursor's place.
- `dialogue::TalkWindow`: mode 2 (`Choice`):
  - the cursor's groups 1 and 0;
  - the moves and the decide, with their sounds;
  - after the decide, the next page or state 3;
  - the cursor drawn at the selected row.
- Test hooks:
  - `KH2RW_TALK_PRESS=<tick>,...`: the ticks an unattended run takes Talk on;
  - `KH2RW_TALK_CHOICE=<row>`: the row it decides.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p visual --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| `jb30`, before the change | FAIL, as expected: no NPC offers a talk and no signal is raised |
| `jb33`: "Take It" taken at 141 | PASS. `talk_start` at 141, then messages 17344 and 17345 |
| `jb34`: choice row 1 | PASS. `talk_choice` signal 9 at 231, then `story_signal` 9 → `311a` at 232. The event is not started, as in every unattended story run |
| `jb37` captures 185, 215, 229 | PASS. The question with its two rows indented 32; the hand points at "You bet it is!" |
| Talks 1084 and 1085 (signals 11 and 10), and signal 76 → event 311 | NOT RUN (events 311a/b/c are not played in unattended runs) |
| A person's Up, Down and Decide | NOT RUN (unattended runs pick the row through the hook) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The cursor's x: the exe subtracts 0x6e00/16 from the pen. The layout origin is taken as (0x700, 0x730), the
  same as y's, which puts the hand 32 right of the pen. The capture agrees: the hand points at the row's text.
- [I] The first row is selected when the rows open. The window's +0x40c is not reset in mode 2's start; it is
  taken as zero from the window's construction.
- The talk camera in tt32 frames Roxas's back at close range. These NPCs stand 100 units above the floor. This
  change does not touch the camera.
- `tt_leveluptype` itself (ARD world scripts, op 0x0a) is not run by the rewrite. Its level-up type is not stored.

## Verdict

PASS for the change: the "Take It" NPCs talk, their questions offer their rows, and "You bet it is!" raises the
row's signal into the area's event entry. Day 3's chain past events 311a/b/c is open.

## Next task

#189: play events 311a/b/c in place and raise 76 for event 311; run the area's world scripts (op 0x0a).
