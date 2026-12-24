# T813 — Scripts read and set the game's progress flags (#61, #163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T813 |
| **Gate** | G-SCRIPT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 4) |
| **Prerequisites** | T364-T368 (the area's progress in the room), T802 |
| **Build/source identity** | Steam KH2FM, build 15194255; rewrite at branch `issues-pass-20261125` |

## Found

- 0:15 `trap_progress_check_flag` (FUN_14041db60 -> FUN_14039a980) asked the host's `Env::progress_flag`, which no host in the room implements: every script saw every progress flag clear. The Twilight Town jobs, for example, read flags 2256 and 2101 to choose their pay and what follows.
- 0:14 `trap_progress_set_flag` (FUN_14041db40 -> FUN_14039afc0) was forwarded as a named request that nothing in the room took, so a script's flag was never set. The letter job sets 2271 or 2274 once its pay reaches 2000 or 1200 munny.

## Changes

- `enemy::world`: a mirror of the progress words the host hands over (`set_progress_words`), read with FUN_14039a980's word and bit (8 words a world, `flag >> 10`; 0xffff never set) by `progress_test`; 0:14 sets the bit in the mirror at once and queues the flag (`progress_request`, `take_progress_requests`).
- 0:15 answers from the host's `Env` or the mirror; 0:14 is no longer a forwarded request.
- `test_room::boss::mission_tick`: each tick, before the mission script runs, the queued flags are set on the area's progress through `Progress::set` (FUN_14039afc0 with its script and checks; logged `script_progress_flag`), then the area's words are handed to the scripts. Battle actors' scripts see them from the next tick.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main --locked` | PASS |
| A script that sets a flag in a run | NOT RUN (the letter job's thresholds need 1200 munny) |

## Uncertainty

- [U] 0:70 `progress_is_second` (DAT_1409ab5c4 bit 11) still answers 0: the base of the flag block it reads beside was not tied to this mirror's words.

## Verdict

PASS at build level.
