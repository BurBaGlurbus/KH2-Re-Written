# T1255: No reaction command until the area's captures are in Sora's kit (#208)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1255
- Gate: the reaction command slot's behaviour; no gate moves
- Owner: Claude for burba, 2026-12-10. The coordinator's brief: trace the BB08 Push stall that T1254 noted.
- Prerequisites: T1214, T1254
- Build/source identity: local `main` at `7aa2bb5d` plus this change. The release `KH2RW.exe` was built from it on
  2026-12-10. The selected Steam KH2FM build was validated at each run. The install was only read.
- Private evidence (outside the checkout):
  - runs: `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\tri-push0` (before T1253), `tri-push1` (7aa2bb5d) and
    `tri-push2` (this change);
  - T1214's run: `kh2-story-flags-out\runs\g196r`.

## Cause

`area_captures` registers the captures of an area's objects (BB08: the servant, object 34). It then rebuilds base
Sora's kit in the background, and `rebuild_weapons` swaps the new kit in once it has loaded. Until the swap, the kit
lacks those clips. A command taken before then sends the mission its signal, but `play_on_sora` cannot start the
capture. Sora stays standing, the servant's script runs on without him, and her Push is not offered again.

The install plays the captor's own slot at once (FUN_1403c65e0), so the game never waits like this.

The swap's timing depends on load time:

| Run | Kit swapped | First press | Result |
|---|---|---|---|
| g196r (T1214) | 332 | 400 | Won the race |
| tri-push0 (before T1253) | 493 | 400 | Lost: `in_kit: false` at 401 |
| tri-push1 (7aa2bb5d) | 407 | 400 | Lost: `in_kit: false` at 401 |

No commit caused it. The race was there in T1214's code.

## Built

[Rewrite] `boss::captures_loading` is true while a rebuilt kit waits to be swapped in
(`DriveRoom::kit_rebuilding`) and a registered capture clip is not in the current kit. While it holds,
`reaction_command` turns the search off (`Sora::disabled`), so no prompt shows. Once the swap lands, the prompt
returns.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` (touched files); `cargo clippy -p main --all-targets --no-deps -D warnings` | PASS |
| `tri-push2`: story step 196, `KH2RW_TOUR_RC_SHAPE=53`, presses every 10 ticks from 400 | PASS. The kit swaps at 394, Push is first offered at 686, and 11 pushes are taken (690 to 2090), each capture `in_kit: true`, played. CLEAR_GIMMICK (130, 128) at 2154, then mission_end and the story step. The run exits 1, as both earlier builds' runs do (not traced) |
| Hand play | NOT RUN |

## Uncertainty

- The prompt can now show a few seconds later than in the game on entering an area with new captors. That is the
  kit's load time.
- A registered slot whose clip never builds keeps the search off only until the swap lands, not after it.

## Verdict

PASS at run level for BB08's servant. #208 stays open for the owner's hand check.

## Next

Load the captures with the room, ahead of play, so that the wait goes away.
