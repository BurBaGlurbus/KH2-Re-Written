# T801 — The mission counts' warning look (#174, #175)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T801 |
| **Gate** | G-HUD (mission widgets), no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25) |
| **Prerequisites** | T701 (the counts' and combo counter's warning bits and sounds), T800 (the timer's look) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): the decompiles of FUN_14018bd60, FUN_14018bd90 and FUN_14018c4a0 in `%LOCALAPPDATA%\KH2FinalRewrite\research\playable-room-20261008\tt-world-01\draw-03\g\rngmgr\`, FUN_1403fa4c0 in `research\coliseum-rounds-20261110\d\r7\`, FUN_1403f9da0 in `research\issues-pass-20261125\t174\out\vt\`.

## What the original does

dk::COUNTER (a mission count's or the combo counter's readout) has three warning looks on its frame sprite (+0x300) and its label sprite (+0x4f8), each set with FUN_14016b270:

- FUN_14018bd60, groups 0 and 6: the warning coming on, from the warning slot FUN_1403fa4c0 (counts and the combo counter), called whenever the widget has its readout.
- FUN_14018bd90, groups 1 and 7: a count shown while its warning bit (+0x18 bit 3) is already set (FUN_1403f9da0).
- FUN_14018c4a0, groups 4 and 10: the count's warning going off (FUN_1403fa1d0). The combo counter's off slot (FUN_1403fa880) is empty, so its look stays.

These are the same groups the mission gauge's warning uses (T428: 0/6 on, 4/10 off).

## Changes

- `visual::limit_hud::ComboCounter::warn_look` with `CounterLook::{On, Held, Off}`; a sheet without group 10 is left as it is.
- `test_room::room_hud::mission_counts`: each counter follows its widget's warning bit: made while warned takes Held, the bit coming on takes On, going off takes Off (counts only).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main -p visual --locked` | PASS |
| A room run with a count crossing its warning level | NOT RUN (no unattended mission found that crosses one) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The rewrite follows the warning bit's changes, not each call of the warning slot: a second 4:50 / 4:58 while the bit is already set does not restart the look (FUN_1403fa4c0 calls FUN_14018bd60 every time).
- [I] FUN_1403fa730, the combo counter's show, was not read for a held look; it takes the counts' rule.

## Verdict

PASS for the trace and the change at build level; no run, so no gate passes.

## Next

A census of the missions whose counts have a warning level, and one room run of such a mission.
