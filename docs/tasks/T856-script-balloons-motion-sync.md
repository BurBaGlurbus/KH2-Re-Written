# T856 — Script message balloons in the room; `message_is_end`; `obj_motion_sync` / `unsync` (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T856 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 27) |
| **Prerequisites** | T853 (the service gap list), the field tutorial window (T520) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125w` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r27a` (FUN_1403bb2d0), `r27b` (FUN_140393760, FUN_1403bb0e0);
- `r27c` (FUN_1403a1f50, FUN_1403c8e90, FUN_1403c8f20);
- `r27h.txt`, `r27i`, `r27j` (the motion player's follower list);
- `r27k.txt`, `r27l` (the area cost cells).

The trap decompiles are in `research\enemy-ai-20261016\out\traps-all\traps\` (t1_032, t1_033, t1_048, t1_126, t1_236, t1_197, t1_223, t1_234). The script listings are in `research\enemy-1to1-20261027\runs-20261030\lst\`.

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\balloon-a\` (two captures) and `.jsonl`, `thorn-a.*`, `service-gaps-r27.txt`.

## What the original does

- **1:32 `message_open`** (FUN_14042e5c0) makes a YS::WINDOW_BALLOON (FUN_1403bb270 → FUN_1403bb2d0: window type 3, colour 5) with message `args[0]`. The world map passes its message the same way (FUN_140393760: `FUN_1403bb270(w, message, 0)`). It sits inside a YS::WINDOW_OBJ2D at sprite priority 25000 (FUN_1403bb5c0), and the window's handle comes back.
- **1:48 `method_message_is_end`** (FUN_14042e640) answers the window's +0xa0 == 3: its last page has been read.
- **1:33 `message_close`** (FUN_14042e670) calls the window's vt+0x38: it closes.
- **The scripts' common `talk` routine** (in F_TT010, M_EX590, B_EX100 and others) waits for its motion, opens the balloon, polls 1:48 each frame, then closes it.
- **1:126 `obj_motion_sync`** (FUN_14042d2c0 → FUN_1403c8e90) puts the second object's motion player (+0x158) on the first's follower list (+0xd8 / +0xe0, linked by +0xe8).
  - When the first starts a motion (FUN_1403c8cd0), each follower starts the same motion id in its own set, and so on down the list.
  - FUN_1403c86a0 / FUN_1403c8730 clear the followers' queues (FUN_1403c70d0).
  - **1:236 `obj_motion_unsync`** (FUN_1403c8f20) takes it off the list.

## Changes

- `enemy`:
  - `message_open` gives a handle (`MESSAGE_HANDLES`, one per window) and hands the message, its second word and the handle on;
  - `message_is_end` asks the host for the window's state (`Env::message_state`); a window the host does not keep answers 1, as before;
  - `obj_motion_sync` / `unsync` keep `World::motion_syncs`, and are still handed on;
  - motion start (1:11) and change (1:12) start the same motion on each follower;
  - the now unused `constant_int_traps` macro is removed.
- Room:
  - `boss::requests` passes `message_open` / `message_close` to `WorldSignals::balloons`;
  - `field_tutorial` makes the balloon (`TalkWindow::balloon`, the world's message table then sys.bar, `ftst` colour 5), pages it on decide (autoplay every 120 ticks), dismisses it on close, and keeps each balloon's state in `WorldSignals::balloon_states`;
  - the battle actors' `HostFacts::balloons` answer `message_is_end`;
  - the HUD draws the balloons as it does the tutorial window;
  - [Tour aid] `KH2RW_TOUR_BALLOON=<tick>,<message>[,<close tick>]` opens a balloon, so a run shows the window without a script that reaches its call.

## Findings

- **What the gap list shows now** (`service-gaps-r27.txt`):
  - 702 of the 797 script listings call none of the services the room ignores (593 before);
  - Twilight Thorn's list is `area_cost_rest`, `obj_motion_unsync` and `party_get_weapon`.
  - The tool counts names the room never matches, so `obj_motion_unsync` still shows. The enemy engine now keeps it.
- **`area_cost_rest`** (1:197, FUN_1403a1f50) answers DAT_142a0f7dc − DAT_142a0f830.
  - DAT_142a0f7dc is the area's cost budget, set by the ARD command interpreter FUN_1403a24c0 and by FUN_1403a2170.
  - DAT_142a0f830 is what the area's objects have used: FUN_1403a1ee0 adds to it, and nine object routines call it.
  - FUN_1403a1f00 tests whether a cost fits.
  - The room keeps no area cost, so it still answers 0.
- **`party_get_weapon`** (1:234, FUN_140431310) answers the object's weapon `args[1]` (obj+0xd60 + 8 × i). The room's script world has no weapon objects, so it still answers 0.
- **`camera_cancel`** (1:223, FUN_140430be0) ends the current event's camera, except during `nm_event_112`. The room starts no enemy object cameras (only summons consume `cameras`), so there is nothing for it to end yet.
- **Twilight Thorn** (tt34, programs 0 / 157, `--boss-fight`, 3600 frames, `thorn-a`) did not reach its balloon in that run (it is behind L7226 of its script).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main -p gummi -p data --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| hb08, `KH2RW_TOUR_BALLOON=120,1,560`, 700 frames (`balloon-a`) | PASS: `balloon_open` at 120 (58 × 24); the autoplay read at 240 plays se 24; `balloon_close` at 560. The capture at 300 shows the balloon at the top, message 1's text ("FAKE") |
| A script's own balloon in a run | NOT RUN: Twilight Thorn's run did not reach it |
| `obj_motion_sync` in a run | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] Balloons page on decide like the tutorial window. A read balloon waits for its script's close.
- [I] Followers also follow 1:12 (`motion_change`). Only FUN_1403c8cd0's loop was read; FUN_1403c88c0 / FUN_1403c8a40 were not.
- [U] Sora as a follower is handed on, not played.
- [U] The balloon's second word (`args[1]`, 0 on the world map) is not used.

## Verdict

PASS for the balloon window and `message_is_end`; motion sync is built and checked by reading.

## Next

#61:
- the area cost (`area_cost_rest`);
- `party_get_weapon` (weapon objects in the script world);
- enemy object cameras, then `camera_cancel`;
- a run where a script opens its own balloon.
