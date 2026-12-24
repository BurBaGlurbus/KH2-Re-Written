# T942 — `obj_effect_kill_all` empties the object's effect list (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T942 |
| **Gate** | G-ENEMY / G-EFFECT, no gate advanced |
| **Owner** | Claude (enemy scripts thread, 2026-11-26) |
| **Prerequisites** | T885 (script effects keep their object), T861 (`obj_effect_unbind`) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/enemy-scripts-940` off local main 919db751 |

Private evidence:
- the trap decompiles `t1_349_14042d690.c`, `t1_169_14042d650.c`, `t0_051_14041e250.c` in `%LOCALAPPDATA%\KH2FinalRewrite\research\enemy-ai-20261016\out\traps-all\traps\`;
- plain headless Ghidra output `k` (FUN_1402c6490, FUN_1402c7340) in `%LOCALAPPDATA%\KH2FinalRewrite\research\enemy-scripts-t940\`.

## What the original does

- 1:349 `obj_effect_kill_all` (FUN_14042d690) calls FUN_1402c6490 on the object's effect list (obj+0x80, the container FUN_1402c6b30 starts effects in). For every node it:
  - unlinks the node;
  - kills its element with FUN_1402be8a0 (the call 0:51 `effect_kill` makes for one handle);
  - fades the node's sound (+0x60, when not negative) with FUN_1401de500(sound, 0x78);
  - frees the node.
- 1:169 `obj_effect_unbind` (FUN_1402c7340) only clears the node's bit 0 and +0x50. The node stays in the list, so kill-all still kills an unbound element.
- The callers are F_HB020 and F_NM020 (script survey).

## Before

The engine forwarded the call as a service, and the room never acted on it.

## Changes

- `enemy_script::BrainFx::lists`: for each effect handle, the object whose list holds it. That is the starting object for script starts (`EffectStart`) and the object whose motion reached frame trigger 1 (`MotionEffect`).
- The `obj_effect_kill_all` service sends `Fx::Kill` for each handle in that object's list (lowest handle first) and empties the list.
- `gallery_sora_hit` log lines also carry the hit's combo group and whether a script attack made it (for checking T940).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| A run of F_HB020 / F_NM020 reaching the call | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The sound fade of a node (+0x60 over 0x78 frames) is not carried out: the room's script effects carry no sound handle.
- [I] The list owner for a script start is the AI object the call names (`EffectStart.object`), not the object it is placed at.

## Verdict

PASS at build level. The run is NOT RUN.

## Next

- #61: the rest of the gap list (`tools/enemy_service_gaps.py`).
