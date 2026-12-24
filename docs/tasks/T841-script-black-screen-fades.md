# T841 — Script calls 0:87 / 0:88: the black screen fades (#61); the shake and sound-slot traces (#61, #163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T841 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 19) |
| **Prerequisites** | T824 (the script service forwarding), the room's white fades (`boss::requests`) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125n` |

Private evidence (outside the checkout):
- the trap decompiles `research\enemy-ai-20261016\out\traps-all\traps\t0_087_14041de30.c`, `t0_088_14041de70.c`, `t0_031_*`, `t0_032_*`, `t6_000_14053db50.c`; the script survey `research\enemy-ai-20261016\survey-01.json`;
- in `research\issues-pass-20261125\t174\out\`: `r19a` to `r19h` (FUN_1402c7b70, FUN_1402c78b0, FUN_1402c7ab0, FUN_14015efb0, the shake constants, its output's references); `research\drive-magic-20261026\g\range\1403db080_FUN_1403db080.c` (range 0x33).

## What the original does

- **Black fades.** 0:87 (FUN_14041de30) and 0:88 (FUN_14041de70) call the global screen fade out / in (FUN_140156ce0 / FUN_140156c90) for `(int)(x / 2.0)` frames with white 0. These are the same routines as 0:31 / 0:32, which call them with white 1. In the installed scripts, B_AL020 calls 0:88 (`survey-01.json`).
- **6:0 `trap_camera_shake`** (#61's "camera shots"). FUN_1402c7b70 stores seven values: frames, two periods, two strengths and their rates. Each frame FUN_1402c78b0 counts the frames down, grows the strengths by their rates (0..16), and writes `sin(2π·phase − π) × strength` for the two axes as two shorts through FUN_14015efb0 (DAT_140abc620 / 624). Who reads those two shorts was not found (no direct reference in 0x140100000..0x140700000), so it is not built.
- **Range 0x33** (#163, FUN_1403db080). It writes `bank × 1000 + id` (the bank by default the object's own, +0xbb0's +2) into the object's sound slot table at obj+0xbe8 + 0xc × slot. The readers of that table were not found with a displacement search, so it is not built.

## Changes

- `enemy::traps::service`: 0:87 is forwarded as `screen_fadeout` (0:88 was forwarded and dropped).
- `enemy_script` hands both on as presentation calls. `boss::requests` carries them out on the room's screen fade (black), as it does the white ones, for every script actor.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings` | PASS |
| A run with B_AL020 reaching its 0:88 | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The shake's output (DAT_140abc620 / 624) and the sound slot table's readers are untraced.

## Verdict

PASS for the fades by reading; the run is NOT RUN.

## Next

#61: the shake's reader, then the shake on the field camera. #163: range 0x33's readers.
