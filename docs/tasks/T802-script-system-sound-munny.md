# T802 — Scripts' system sounds and the sheet's munny (#61, #174)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T802 |
| **Gate** | G-SCRIPT (enemy and mission script natives), no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25) |
| **Prerequisites** | T133 (the script engine), T554 / T615 (the Twilight Town jobs' missions) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\d65` (FUN_14041e830, FUN_1401dd170, FUN_1401de0c0) and `out\d280`, `out\d281` (FUN_1404311e0, FUN_140302470); trap addresses from `research\enemy-ai-20261016\out\traps-all\trap-index.txt`; the job's script listing in `research\issues-pass-20261113\t615\msn\TT06_LETTER_02.dis.txt`. Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\`.

## Found

A letter-job run (T800) logged a mission fault every tick after the job's end signal: `trap 0:65 has no translation`, then, with that fixed, `trap 1:280 has no translation`. The script stopped there, so the job never paid.

- 0:65 `trap_sound_play_system` (FUN_14041e830): FUN_1401df790(2, id, 0, 0x3fff, 0x40), the call FUN_1401dd170 makes for se000 sounds. The job plays sound 10 with a new record.
- 1:280 `trap_sheet_add_munny` (FUN_1404311e0 -> FUN_140302470): adds the argument to the save's munny (+0x2440); when the unsigned sum is a million or more the munny is 999999; answers the new total.
- 1:261 `trap_sheet_munny` (FUN_1404311c0): the save's munny [I: from its name and the script's use; the body was not decompiled]. The job reads it after paying, to set progress flags at 1200 and 2000 munny.

## Changes

- `enemy::traps::service`: 0:65 queues the id with the widgets' sounds (`Teamwork::sounds`); 1:261 answers `Teamwork::munny`; 1:280 adds to it with the cap and records the new total in `Teamwork::munny_set`.
- `test_room::boss`: each mission tick the host keeps a script's new total in the room's munny (logged `script_munny`) and hands the room's munny to the scripts.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main -p visual -p enemy -p audio --locked` | PASS |
| TT06_LETTER_02 with `KH2RW_TOUR_SIGNAL=300:123` | PASS: no mission faults (32 to 104 before); sound 10 played at tick 302; `script_munny` 0 to 50 at tick 301 (the job's wage; the room's munny before was 0) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] 1:261's body (FUN_1404311c0) was not read.
- [U] The progress flags the job sets after paying (2271, 2274 and the others) go to the host's progress-flag request, which the room does not keep.

## Verdict

PASS for the trace and the change; installed-game comparison NOT RUN, so no gate passes.
