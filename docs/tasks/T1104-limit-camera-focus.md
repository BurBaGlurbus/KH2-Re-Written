# T1104 — Limit camera events: SeqFocus, and op 0x3C (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: party limits (P15 work) in the test room only; no gameplay gate moves. Prerequisites: T721 (limit cameras),
T1085 (Tron's limit props), the cutscene depth-of-field pass (`visual::focus`). Build identity: local `main` at
`c47c7483` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted made-cutscene and player edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g191e\` .. `g191j\` and `g191f.txt`: FUN_1402dac90, the writers of
DAT_140b653f8 (FUN_1402cc4b0, FUN_1402c86c0), FUN_1403ad2d0, FUN_1403d8cf0, FUN_1403abdc0, FUN_1403ad270); the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\tron6` (before) and `tron7` (after) with their captures, and the
crop `runs\tron_focus_cmp.png`.

## What T721 left

Tron's limit camera event holds a `SeqFocus` (0x18) and an effect sequence (0x3C), and neither was drawn.

## What the game does

- **SeqFocus** works in a camera event as in a cutscene: FUN_1402da870 turns the depth-of-field pass on at the
  record's GS depth, or off. The cutscene player already ports it (`cutscene::focus_switch`, `visual::focus`).
- **Op 0x3C** (FUN_1402dac90) starts or stops entry N of the event's effect container, DAT_140b653f8. The event
  start FUN_1402cc4b0 sets that container from the camera request's +0x10 (FUN_1403ad2d0). The limit's request
  (FUN_1403d8cf0) is built by FUN_1403abdc0, which writes 0 there. FUN_1403ad270 only sets the camera base. So for a
  limit's camera the op finds no container and does nothing, and there was nothing missing to draw.

## Changes

- `boss::Overlay::focus_depth`: the depth of the last SeqFocus record the overlay's frame has passed, worked out as the
  cutscene player does.
- The room's scene camera carries `visual::focus::Focus`, and `room_camera::camera_control` sets its depth from the
  running limit camera event (none otherwise).
- `current_event`: the `limit_camera` log adds `focus`, and the doc notes why op 0x3C does nothing for a limit.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Tron's limit in tr00 (`limits-area-tr.json`, `KH2RW_GUEST_LIMIT_TOUR=1`, `--sandbox`), `tron7` | PASS. The limit camera event logs focus depth 20000 from 1020 through 1140, the length of its view. At 1150 the corridor and the units behind Tron are blurred, and Tron in front is sharp. In `tron6`, the same tick before the change, everything is sharp (`tron_focus_cmp.png`; the background's mean horizontal gradient drops from 6.1 to 4.4) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Only the limit camera event takes the focus here. A mission's or Mickey's overlay with a SeqFocus record is not
  wired, and none was looked for.
- The pass is the cutscene's port. Its look was not compared with the game's for this event.

## Verdict

PASS for the change: Tron's limit camera shows its depth of field, and op 0x3C is confirmed as doing nothing there.

## Next task

#191's last items: FUN_1403b9ac0 (Sora moved off the walls for the limit camera) and pushing enemies out of the
camera's radius; op 0x31's end and op 0x46's mode byte; Mulan's second-slot object.
