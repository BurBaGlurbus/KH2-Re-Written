# T1158 — A big chest's window stops the field under it (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the field's chests in the test room only; no gate moves. Prerequisites: T345 (the big chest's window), T1021
(the chest carries Sora). Build identity: local `main` at `a8376b9c` plus this change, Rust 1.99.0 Windows MSVC, a
`perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout):
- a plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\fz1` .. `fz7`):
  - the mode switch FUN_1402e4950 and its table at 0x1405ba170;
  - FUN_1401595b0 (the award), FUN_14031f5d0 (state 7's task);
  - FUN_140151770, FUN_140151480, FUN_1401515e0 (the process switch);
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\bc1` .. `bc3` (`t1020-tt27-chest.json`, tt area 27, the
  Tower's big chest, `--chest-tour`).

## What was left

T345: "the world is not frozen under the window. Whether state 7 freezes it was not read."

## What the game does

- A big chest's award (FUN_1401595b0) stores the item and calls FUN_1402e4950(7). The camp opens through the same
  call, with mode 0.
- FUN_1402e4950 finds the mode's row in the table at 0x1405ba170. Each row is 0x20 bytes: the mode, a process
  number, the start and end functions, and a value pointer. It then switches the game's process to that row's number
  (FUN_140151770, FUN_140151480).
- The rows read:

  | Mode | Process | What |
  |---|---|---|
  | 0 | 0 | the camp |
  | 1 | 3 | the save point's menu |
  | 6 | 1 | the camp from an event |
  | 7 | 7 | the big chest's window |

- So the window is a mode of its own, like the camp's. State 7's task (FUN_14031f5d0) opens the window
  (FUN_140158ee0) and runs until it closes.
- The small chest's window (`TREASURE_BOX_INFO`) takes no such mode and does not stop the field.

## Changes

- `treasure_info::event_up`: true while a big chest's window is queued or up.
- `camp_menu::field_running`: the field is not stepped while that window is up, as for the camp.
- `camp_tick`: the window now runs here, as the camp does, and not in `hud_tick`, which stops with the field:
  - Decide on the camp's pad (0x4), or the unattended confirm at a multiple of 300 ticks, closes it;
  - its sounds (se000 #10 and #24) play at once through the mixer;
  - the HUD is drawn again each step;
  - the frame counter goes on.
- `read_pad`: while the window is up, the pad is read in the menus' mode, so the press that closes it no longer
  reaches the field.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p visual --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| tt27 big chest, `--chest-tour` (`bc3`) | PASS. The window opens at 211 with #10, the confirm at 300 plays #24, and it closes at 321. Between 212 and 320 the log has only the capture, census and sound lines, and no field events. Capture 05 (260) shows "OBTAINED / Tower Map", the picture and "A map of the area." |
| `bc1` (sounds through the field's queue) | FAIL, fixed in `bc3`: both sounds waited for the field and played at 323 |
| `bc2` (the HUD not redrawn) | FAIL, fixed in `bc3`: the window was not drawn while the field stood still |
| A person's Decide press closing the window | NOT RUN (unattended runs confirm on the tick) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] What process 7 stops was not read process by process. It is taken to stop the field as the camp's process
  does: both are set through the same call and switch.
- [I] The field's sounds are not paused under the window. The camp pauses them (FUN_1402eb810); whether state 7 does
  was not read.
- In a two-player room the field keeps running under the window, as it does for the camp.

## Verdict

PASS for the change: the field stands still while a big chest's window is up, and the window's press no longer
reaches the field.

## Next task

#164: the next open item on its list.
