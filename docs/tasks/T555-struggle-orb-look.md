# T555 — The Struggle's orbs are drawn and heard

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project thread ("keep working through issues", #174). Gate: development of the field in the test room; no final gate is inferred.
Prerequisites: T552 (Struggle orbs). Build identity: branch `issues-timer` from local `main` at `4ba9dd65` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): the templates at 0x1405ce6e0 read from the installed executable (`%LOCALAPPDATA%\KH2FinalRewrite\research\synthesis165-20261107\py\pe.py`); objentry 0x5f4's model name `PRIZE_TT`. Run: `%USERPROFILE%\kh2-issues-out\struggle\h9.jsonl` (Hayner rematch, `--enemy-combat-tour`).

## What the executable does

- The Struggle orb templates (0x1405ce6e0, 16 bytes each) give the prize kind (the template's index), the pickup centre's height 27.9, the bounce sound 0x29 (+8) and the pickup sound 0x2a (+0xc), as the ordinary prizes' templates give theirs.
- `PRIZE_TT`'s model is `obj/PRIZE_TT.mdlx`; its effect draws a prize of kind k from group k, as `obj/PRIZE.mdlx` does for the ordinary prizes.

## Changes

- `test_room::drive_room` / `test_room`: `obj/PRIZE_TT.mdlx`'s effect is read beside `obj/PRIZE.mdlx`.
- `test_room::drive_fx`: the Struggle orbs are billboards from it, group = template, at their pickup centre; a `struggle_orbs_drawn` log event every 30 ticks while some are.
- `test_room::struggle_orbs`: bounce and pickup sounds at the orb.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS (the wall-clock `frame_limit` test failed once under load and passed alone) |
| `h9.jsonl`: `struggle_orbs_drawn` 20 times, 3 quads each time orbs were out | PASS |
| An orb seen in a capture | NOT RUN (the tour's fixed captures fell between drops and pickups) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] PRIZE_TT's draw (its vtable slots 1-17) is taken to be the ordinary prizes' program-203 billboards.

## Verdict

PARTIAL: the orbs are drawn and heard by the log; not yet looked at in a capture.

## Next

A capture timed to a drop; the Coliseum round banner.
