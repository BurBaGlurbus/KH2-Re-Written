# T601 — Event layouts (the day cards and recap pages), the townspeople's look after a talk, the event opcodes left

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #177. Gate: development of the
event player and field NPCs; no final gate is inferred. Prerequisites: T500 (event opcodes), T580 and T590 (look-at),
T326 (townspeople's motions and talk). Build identity: a detached worktree of local `main` at `b812c275`, package
0.1.2, with only this change on top. Source: the selected Steam KH2FM build (Steam build 15194255), validated each run;
the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t601\`
(`t601-notes.md`, decompiles `out\d1`..`out\d9`, disassembly `out\a1`, `out\a2`, operand scans `out\find-*.txt`, plain
Ghidra 12.1.4 headless on the read-only project copy `ghidra-kh2-t590`, no MCP). Census, runs and captures:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t601\`.

## Findings

- **0x3D SeqLayout plays a 2D layout scene.** FUN_1402daf40 builds `event/layout/<lang>/<name>.2ld` from the record's
  name (else `event/layout/<name>.2ld`, format strings at 0x1405b90b0 / 0x1405b90c8), FUN_140167720 makes a
  Tz::Layout on it and FUN_1402ec3b0 starts scene `sequence` with no next scene, so it deletes itself at the scene's end
  (FUN_1402ec5a0). The 8-byte form (FUN_1402daf90) uses the name of the last 0x3E preload (FUN_1402dae90 keeps it at
  DAT_140b65f60), not the last 0x3D's. Twilight Town's six day cards are `tt_telop` scenes 0–5, played by tt02 102 and
  tt01 201, 303, 401, 501, 601 (and tt08 707); the story recaps (`…s` events) show their pages this way.
- **0x3F only frees memory.** FUN_1402d9730 starts task FUN_1402d9030, which waits until the event's effects have ended,
  then frees the ReadAssets entries in state 2 (sound data and files, FUN_1402cee10). Nothing on screen: no port.
- **The townspeople's talk look (mode 1) is never armed.** FUN_140416270, FUN_140416a10 and FUN_140417f30 run a yaw ramp
  at +0xc14 and, at its end, a point look (FUN_1403e55f0) when byte +0xbf8 is set. A scan of every instruction for
  those offsets (+0xbf8, +0xbfc, +0xc00, +0xc04, +0xc14, +0xc18) finds in that class only the clears, the reads and the
  constructor's zeroes (FUN_1404165e0): nothing sets the flag, the point or starts the ramp. The talk's start
  (FUN_140400f90) faces the NPC to Sora at once (FUN_140416eb0), as the rewrite already does. [O, with the limit that a
  write through a computed address would not show in the scan.]
- **The talk's end lets go of the look in one tick.** FUN_140416ba0 / FUN_140416d00 call FUN_1403e4f70 with 0 ticks for
  a townsperson that is not fixed (+0xccc bit 0); FUN_1403b7810 makes that a one-tick ramp to 0. The rewrite let the
  head come back over 20 ticks.

## Changes

- `event::layouts`: the 0x3D records resolved to their files (the short form takes the last preload counted from its
  ReadAssets page's start), the file list, the paths.
- `main::cutscene::load`: loads each layout with `menu_screen::load_with_originals` (HD pages where the install has
  them); the load summary lists them.
- `main::cutscene::layout` (new): starts a cue's scene at its frame as a `LayoutTask`, steps it each 60 Hz tick (also
  while a balloon holds the clock; not while the pause list is open), drops it at its end, and draws it over the scene
  and under the fade layers; an `event_layout` log line per record.
- `npcs::FieldNpc::after_talk`: a townsperson that is not fixed drops its look weight at once; `look_weight()` for logs;
  the `--npc-tour`'s `npc_motion` line carries `look`.
- `data` example `event_census --list <hex>[,<hex>]`: prints every decoded record of those opcodes with its event.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` | PASS, 1674 passed, 0 failed (`test-full.txt`); the known `frame_limit` wall-clock test passed this time |
| New unit tests: the short form takes the last preload; a later page's preload counts from its start; a short form with no preload is left out; the paths; the talk's end drops the look unless fixed | PASS |
| Census (`census.txt`, `census-list.txt`): 951 events, 0 undecodable, 0 raw | PASS |
| tt01 event 201, frames 300–440 (`tel201`, `sheet-tel201.png`) | PASS: `tt_telop` loads with 8 scenes; "THE 2nd DAY" fades in from frame 330, holds, is gone by 420, before the event's own fade at 423 |
| tt01 event 100s (`rec100s`, `sheet-rec100s.png`) | PASS: page 1 (`tt_100s_1`) from frame 0, page 2 (`tt_100s_2`) at 920, with the recap text over them |
| `--npc-tour` with `test-room-tt.json` (`npc1`) | FAIL for the purpose: no talk; Sora arrives running and the offer goes at tick 71 (the T575 runs of 2026-11-11 had no talk either) |
| `--npc-tour` with `test-room-tt-03.json`, tt08 entrance 1 (`npc2`) | PASS for the wiring: talk 61–181, after-talk 60 ticks; the look stays 0, because this townsperson (N_EX600_RTN) shows no head look in the run, so the release is not seen there |
| The cards and pages side by side with the game | NOT RUN |

## Uncertainty

- The layout's draw order against the fade layers, subtitles and balloons is not traced (priority 0x12c0 only) [I]. Here
  it is drawn under the fades.
- Whether a ReadAssets page's preloads count from the page's start or earlier (read ahead) [I]; every installed event
  with a short-form record preloads one layout only, so it does not change what plays.
- Whether the layout task stands while the pause list is open [I].
- The townspeople's look gate keeps a finished weight in the exe while the motion turns the look off (FUN_1403e4d80
  zeroes it only during a ramp); the rewrite zeroes it. Not changed here.

## Verdict

PASS for the change: the day cards and recap pages play from the event records, and the talk's end lets go of the
look as the exe does. The mode-1 talk look has nothing to port. No side-by-side with the game.

## What #177 still has

Decoded, not acted on, with records / events in the installed game (Twilight Town records in brackets):

| Op | Records / events | Why not |
| --- | --- | --- |
| 0x0B shadow on/off | 1307 / 108 (569) | The rewrite draws no character shadows |
| 0x37 shadow alpha | 21 / 10 | Same |
| 0x0C map collision on/off | 1174 / 143 (27) | Event actors are not run through the map solve |
| 0x1C IK on/off | 158 / 39 | No foot IK in the event player |
| 0x42 map ambient sound pause | 106 / 97 (30) | The event player plays no map ambient sounds |
| 0x4E light rigs | 36 / 36 | Event actors are drawn unlit; the consumer is not traced |
| 0x4D hide map objects | 32 / 30 (6) | The event player spawns no field objects |
| 0x21 texture fade | 21 / 10 | The consumer of +0xaa4 is not traced |
| 0x4A camera follows the player | 12 / 4 | Ship scenes (ca08, hb08, lm04); the event player has no player object |
| 0x51 tags 100 / 101 | 11 / 6 | Atlantica's musical result (lm, #166) |
| 0x46 camera collision | 1 / 1 | po05 event 305 only |
| 0x00 project name | 951 / 951 | The name picks the subtitle window style and the recap music fade (FUN_1402cffa0) |

Nothing to do for 0x03 (always the event's own area), 0x0F (loader barrier), 0x14 (no handler), 0x3F (asset release)
and 0x52 (both records switch it off).

## Next

Character shadows (0x0B, 0x37), then the light rigs (0x4E); the subtitle window styles from the project name; a
side-by-side of a day card with the game.
