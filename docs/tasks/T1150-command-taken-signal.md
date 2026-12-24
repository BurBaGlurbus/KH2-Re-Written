# T1150 — Taking a reaction command raises mission signal 0x1f; Day 2's TT02_MS201 runs (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the test room's story mode only; no gameplay gate moves. Prerequisites: T1146 (TT14_MS110), T1147,
the reaction commands (T211) and the save point (`reaction_command`). Build identity: local `main` at `0e0dac7f` plus
this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another
thread's uncommitted edits were in the working tree; this change touches none of their files). Source: the selected
Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- a plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\sv1.txt` .. `sv3.txt`,
  `sv2\`): the 57 callers of FUN_1403aabe0, FUN_1403a89a0 and its callers;
- the mission script listing `research\twilight174-20261107\w\msn\TT02_MS201-1.txt`, with `tt_msg.txt` and `ards.txt`
  there;
- the runs under `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\`:
  - `s64a`, `s74a`, `s138a`, `s53a`, `s57a`, `s75a`, `ctt02-65` and `ch203-room` follow the chain;
  - `s201a` and `s201b` are the mission;
  - the `story-tt<area>-<program>.json` configs are made from `story-tt14-128.json` with the flags the chain set.

## The chain after TT14_MS110

Story mode was followed one area at a time from event 116, which ends Day 1:

| Area | Event |
|---|---|
| tt02 program 64 | 117 |
| tt03 program 74 | 118 |
| tt21 program 138 | 119 |
| tt01 program 53 | 200 |
| tt01 program 57 | 201 |
| tt03 program 75 | 202 |
| tt02 program 65 | 203 |

- Each area's arrival plays its event and jumps to the next area, setting flags 2087..2097.
- Event 203 leads into tt02, where the area's program goes to 2. Program 2 runs Day 2's first mission, TT02_MS201
  (the save tutorial).

## What the mission needs

- `UNIT_MAIN` opens tutorial 16125: "Approach the light for the Save reaction command …".
- Trigger 10 waits for signal 31 with argument 55. It then:
  1. sets story flag 32;
  2. turns events' control off;
  3. waits 30 ticks;
  4. opens tutorial 16126.
- When that tutorial closes (signal 34 with 16126), it sets flag 41 and locks the mission with −1.
- The exit's signal 15 plays the area's event 204, which jumps to tt03.

## What the game does

- Of FUN_1403aabe0's 57 callers, only FUN_1403a89a0 raises signal 0x1f.
- FUN_1403a89a0 runs when an object's reaction command is taken:
  - it calls the object's command handler;
  - if the command's id (the record's +8) isn't 0, it raises 0x1f with that id.
- Save (0x37 = 55) is the save point's command.

## What was missing

- The rewrite never raised signal 0x1f.
- A mission waiting for a command to be taken, as TT02_MS201 waits for Save, stopped there.

## Changes

`reaction_command`: a command taken by a press raises mission signal 0x1f, with the command's id as the argument.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched file | PASS |
| `perf-diag` release build | PASS |
| The chain from tt02 program 64 to tt02 program 2 (story mode, one run per area; `ch203-room` chained from tt02 program 65) | PASS. Each area plays its event and jumps on. TT02_MS201 starts in tt02 program 2 with tutorial 16125 |
| tt02 program 2, `--save-point-tour` (`s201a`) | PASS. The order of events: <br>• Save is taken at tick 240, and signal 31 with 55 is raised at 242; <br>• the file menu saves to a slot and closes at 607; <br>• tutorial 16126 opens at 609. <br>The tour ends at 640, with the tutorial still open |
| tt02 program 2 on autoplay, the signal given at 260 by `KH2RW_TOUR_SIGNAL` (`s201b`) | PASS for the rest of the chain. The order of events: <br>• tutorial 16126 opens at 291 and closes at 360; <br>• the mission exits with −1; <br>• signal 15 plays event 204, setting flag 2098, with the jump to tt03 |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The signal is raised as the press is taken. In the game it comes from the object's command step.
- FUN_1403a89a0's other paths aren't followed here:
  - a command taken by a script;
  - a held command's id (+0x374's +8 flag bit 4 with flag bit 9);
  - the area-link part.
- The mission's "event control off" (1:293) and the 30-tick wait weren't looked at on screen.

## Verdict

PASS for the change: a taken reaction command raises signal 0x1f with its id, and Day 2's save tutorial runs to event 204.

## Next task

#189: Day 2 from tt03 (after event 204).
