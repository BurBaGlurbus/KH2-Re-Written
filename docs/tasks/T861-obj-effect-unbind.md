# T861 — `obj_effect_unbind`: the effect stays where it is; `friend_set_target` traced (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T861 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 29) |
| **Prerequisites** | T859 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125y` |

Private evidence (outside the checkout):
- `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r29m` (FUN_1402c7340, FUN_1401b8070);
- `research\enemy-ai-20261016\out\traps-all\traps\` t1_169, t10_014.

## What the original does

**1:169 `obj_effect_unbind`** (FUN_14042d650 → FUN_1402c7340) walks the object's effect list (obj+0x80 +0x18, linked by +0x74) to the effect `args[1]`. It clears that binding's +0x70 bit 0 and its +0x50, then calls FUN_1402be1c0(effect, 0). The effect stops following its object and keeps playing where it is.

**10:14 `friend_set_target`** (FUN_140536750 → FUN_1401b8070(member, mode, vector)) sets the party member's target override at +0xbf8:
- mode 1: a place and a value (+0xbf8 … +0xc08);
- mode 3: cleared (FUN_1403bda50) and the member's list walked;
- mode 2: another form.
The room's party brains have no such override yet, so it is not built.

## Changes

- `player::magic::Fx::Unbind(key)`.
- `spell_fx` carries it out by letting the element go, as a bound element whose object let it go already does. Its world place stays as it was.
- `enemy_script` turns `obj_effect_unbind` into `Fx::Unbind` for the effect's handle.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p player -p main --all-targets --locked -- -D warnings` | PASS |
| An unbind in a run | NOT RUN (no run reached one of the 10 scripts' calls) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] FUN_1402be1c0(e, 0) is read as "keep the last world place". Its body was not read.
- An element with no binding is left as it is.

## Verdict

PASS by reading for the unbind. `friend_set_target` is traced only.

## Next

#61:
- `friend_set_target`: a target override in the party brains;
- `camera_warp` (7 scripts), `friend_invalidate_warp_point` (7) and `friend_get` (7);
- `obj_set_bg_collision_type` (7).
