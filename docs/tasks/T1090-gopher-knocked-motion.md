# T1090 — Hunny Slider: the knocked gopher plays its motion (#198)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: presentation in the test room only; no final gameplay acceptance is inferred. Prerequisites: T490 (Hunny
Slider, the gopher's knock flight), T1089 (models' vertex colours). Build identity: local `main` at `44a308bd` plus
this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another
thread's uncommitted made-cutscene edits were in the working tree; this change touches none of their files).
Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g198a\` FUN_140561600 / FUN_140561490 / FUN_140560f90, `g198b\` the
MGHachimitsuGopher object table, `g198d\`, `g198_d80.txt`); the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\gop1`, `gop2` (logs, captures).

## What the game does

- The knock (FUN_140561600) starts the gopher's motion 0x97 (FUN_1403c6dc0) as its flight begins.
- If it carries an object (+0xd80), the knock destroys it through the object's vtable +0x38. The gopher's
  destructor does the same. The gopher's constructor clears +0xd80. Its writer was not found among the class's
  own functions, so the carried object is still not built.

## Changes

- `pooh_room`: the knocked gopher is drawn with the animated objects, playing 0x97 from the knock's tick. It was a
  still model. Until the knock it stays still, as before.
  - The log's `hunny_slider_gopher_lost` gains `motion_frames`, the length of the motion it plays.
- The animated objects' per-tick meshes keep their parts' vertex colours (alpha 1), as `spawn_model` now gives them
  (T1089).

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on `pooh_room.rs` | PASS |
| `perf-diag` release build | PASS |
| po07 with the slide tour (`minigame-po07.json`, `KH2RW_POOH_TOUR=1`), `gop2` | PASS in the log. The gopher is knocked out of the hold at 3483, and its motion 0x97 is found in its own motions (20 frames) |
| The knocked gopher seen on screen | NOT RUN. Captures at 3486, 3492, 3500, 3540 and 3600 do not have it in view. It starts at Sora's place across the course and flies off, out of the follow view |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The motion's frame is picked by the room's animated-object clock (`anim_frame`), as the other Pooh objects are.
  Whether 0x97 loops in the exe is not read.
- The gopher's motion before the knock (on the course, in the hold) is not traced; it stays the still model.

## Verdict

PASS at log level: the knocked gopher plays its motion 0x97. Not seen on screen.

## Next task

#198's rest: the gopher's carried object (its writer), Pooh's turn at the hand, the attack groups' states, and the
props' pushes.
