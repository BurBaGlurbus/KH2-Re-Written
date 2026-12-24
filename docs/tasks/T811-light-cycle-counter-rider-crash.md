# T811 — Light Cycle: who raises the riders' count signal, and the rider's crash motion (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T811 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 3) |
| **Prerequisites** | T540 (the Light Cycle race) |
| **Build/source identity** | Steam KH2FM, build 15194255; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\aabe0-ecx.txt` (every caller of FUN_1403aabe0 with its ECX), `out\lc\` (FUN_140419d10, FUN_140419e70), `out\lc2\` (FUN_1403b5bf0, FUN_1403f8c60), `out\sb.txt` (the vtable holding FUN_140419d10).

## Found

- T540 left open who raises signal 75, on which tr02's MS102A counts its 5 riders down. Only two places in the executable call FUN_1403aabe0 with 0x4b: FUN_140419d10, slot +0xb0 of `YS::BTLOBJ::VTABLE<YS::ZAKO>` (an ordinary enemy's death, which `obj_dead` and the damage path run), and FUN_140419e70, its twin called from FUN_14041aa70. Both raise 0x4b with the spawn record's serial (FUN_1403b5bf0: +0x9f0 -> +0x1e). So every ordinary enemy's death raises 75; the Light Cycle mission counts its riders' deaths.
- The rewrite already raises it (`enemy::damage::Object::die`, T262-era). What it left as [U] is the rest of FUN_140419d10: when the object's current action (handle +0xc, its +8 the action index) is 0x17, `YS::ACTION_LIGHTCYCLE`, it plays motion 16 at once (FUN_1403c86a0(obj+0x158, 0x10, 0, 0)) before FUN_1403dbaf0: the rider's crash.

## Changes

- `enemy::damage::Object::die`: a dying ordinary enemy in the light cycle action (`Sysobj::cycle`) starts motion 16 with no blend, its queue emptied.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p enemy -p main --locked` | PASS |
| A tr02 race in which riders are destroyed | NOT RUN (T540's route did not meet b_93's riders) |

## Uncertainty

- [U] FUN_140419e70's caller FUN_14041aa70 (another death path for the same class) was not read.
- [U] The mission's clear after its count reaches 0 was not run.

## Verdict

PASS for the trace; build level for the change.
