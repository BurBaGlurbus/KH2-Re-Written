# T853 — The camera shake and range 0x33 struck as unread on PC; the services the room never acts on, listed (#61, #163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T853 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 26) |
| **Prerequisites** | T852, T841 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125v` |

Private evidence: T852's searches. The gap list with script counts is `%USERPROFILE%\kh2-issues-out\pass-20261125\service-gaps-r26.txt`. The survey it reads is `%LOCALAPPDATA%\KH2FinalRewrite\research\enemy-ai-20261016\survey-01.json`.

## What the original does

- **6:0 `camera_shake`** (FUN_1402c7b70 / FUN_1402c78b0) writes two sine offsets, DAT_140abc620 / 624, through FUN_14015efb0. In the PC build nothing reads them, by address or by reference (T852).
- **Motion range 0x33** (FUN_1403db080) writes `bank × 1000 + id` into the object's sound-slot table, obj+0xbe8 + 0xc × slot. Nothing in the PC build reads that table (T852).

Both are written but never read on PC, so neither changes anything a player can see or hear.

## Changes

- `enemy::motion`: range 0x33 does nothing, with the evidence. Before, it was handed on as an unported range.
- `enemy_script` (room): the `camera_shake` service is taken and dropped, with the evidence. Before, it was reported as unsupported.
- `tools/enemy_service_gaps.py`: lists the traps `traps/service.rs` forwards whose service name the room (`source/main/src`) never names. Given the private script survey, it also counts the scripts calling each one, and lists the ones named models call. It reads source files and the survey, no game data.

## Findings

- 91 traps are forwarded as named services. With the shake struck, the room never acts on 67 of them.
- The most called:
  - `message_open` / `message_close` (129 scripts): a YS::WINDOW_BALLOON, FUN_1403bb270, and its close;
  - `obj_motion_sync`, `party_get_weapon` and `camera_cancel` (18 each);
  - `obj_motion_unsync` (16);
  - `obj_star` and `obj_effect_unbind` (10 each);
  - `friend_set_target` (9).
- 593 of the 797 script listings call none of the 67.
- **The first encounters call none of them:** Shadow (M_EX010), Soldier (M_EX020), Dusk (M_EX990) and B_EX110. Twilight Thorn (B_EX100) calls six: `area_cost_rest`, `message_open`, `message_close`, `obj_motion_sync`, `obj_motion_unsync` and `party_get_weapon`.
- **Stealth (1:194 / 1:195, #163):** FUN_1401a8990 / FUN_1401a85e0 set or clear a mask on each part of the object's model (model +0x20, vtable +0x80 / +0x88, over the part flags at +0x340). The model's +0x14 bit 1 is then set while any part has flag 4. What the renderer does with part flag 4 was not traced, so stealth is not built.
- **Frame event 31** (FUN_1403eefc0): a search in the table at DAT_142ae59e0, then FUN_14019ae60 on the object found. Not traced further.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings` | PASS |
| `python tools/enemy_service_gaps.py <survey> M_EX010 M_EX020 M_EX990 B_EX100 B_EX110` | PASS (`service-gaps-r26.txt`) |
| A run | NOT RUN (both changes drop a request that had no effect) |

## Uncertainty

- [I] "Never read" rests on Ghidra's view of the code: a reader through a base the analysis did not resolve would not show up. A live watch on the cells was not run.
- The gap tool matches names as text. A service the room matches some other way would be missed, and one whose name appears in `main` for another reason is counted as handled.

## Verdict

PASS: two items struck with evidence. The rest of #61 and #163 is listed. Neither issue's end condition is met.

## Next

- #61:
  - the balloon window for `message_open` / `message_close` (the cutscene stage already draws WINDOW_BALLOON);
  - `obj_motion_sync` / `unsync`, `party_get_weapon` and `camera_cancel`;
  - the arena sweep.
- #163:
  - stealth's part flag 4 in the renderer;
  - range 0x17;
  - frame event 31.
