# T554 — The mission timer runs, runs out and shows

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project thread ("keep working through issues", #174, #175). Gate: development of the field HUD in the test room; no final gate is inferred.
Prerequisites: T550, T553; `visual::mission_timer` (dk::TIMER, T281). Build identity: branch `issues-timer` from local `main` at `8dbc45e7` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\coliseum-rounds-20261110\d\r30` (natives 4:13, 4:17, 4:26, 4:40, 4:49; FUN_1403f9ec0, FUN_1403fa410), `d\r31`, `d\r32` (the game clock FUN_140157110..FUN_1401571b0, FUN_1403fa0a0). Runs: `%USERPROFILE%\kh2-issues-out\struggle\h6\` (captures), `h7.jsonl` (time-up); crops in `%USERPROFILE%\kh2-issues-out\hud\`.

## What the executable does

- A kind-4 record makes the mission's `YS::MISSION_TIMER` (mission +0x128): first value, maximum and warning level, in seconds, and its layout.
- Its show (FUN_1403f9ec0) hands dk::TIMER its sheet (FUN_14017b8a0) and starts the game clock. With a first value of 1 or more the clock counts that down (FUN_140157140); otherwise it counts up to the maximum (FUN_140157170, no limit when 0, capped at 0x34bbf frames). The show also clears the clock's pause bit 2 (FUN_140157110).
- FUN_1401571b0 runs the clock each frame unless a pause bit is set: the readout (DAT_140abb860) is the frames left or elapsed. When it runs out it stops and raises 0x4a (74).
- Natives: 4:13 / 4:24 set and clear pause bit 2; 4:17 sets the first value, maximum and warning (vtable +0x30, FUN_1403fa410); 4:26 reads the readout's frames; 4:40 reads them as whole seconds, rounded up; 4:49 takes the timer down.

## Changes

- `enemy::world::Timer` in `Teamwork`, with its start and tick; `TIME_UP`.
- `enemy::traps::mission`: 4:13, 4:17, 4:24, 4:26, 4:40, 4:49 (the stubs in `service` and the world's old pause flag removed).
- `test_room::boss`: the kind-4 record and its widget; the clock started with the mission and stepped with the field, 0x4a raised at its end.
- `test_room`: `Hud::mission_timer` draws `visual::mission_timer::quads` from the record's sheet.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (2 new tests) | PASS |
| Hayner rematch (`h6`): TIME 00'56"66 at tick 200, 00'50"00 at 600, 00'30"00 at 1800 (a 60-second match) | PASS |
| Left to run out (`h7.jsonl`): 74 at tick 3599; behind 87 to 113, the script lost (160) | PASS |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] FUN_140157140's argument is taken as the first value (the decompiler shows none).
- [I] The clock steps with the field's steps; the other pause bits (menus, events) are not modelled, and it keeps running after a failed mission.
- [Not built] The warning (vtable +0x20, its sound and the readout's last-seconds numerals beyond what `mission_timer` draws).

## Verdict

PARTIAL: the timer counts, ends the match and shows; its warning and the other pauses are open.

## Next

The Coliseum round banner (event op 0x50) and the Struggle orbs' look.
