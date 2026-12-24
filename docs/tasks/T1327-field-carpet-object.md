# T1327: The Jafar fight's carpet is the placed carpet object, kept under Sora by its idle mode

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (Jafar, B_AL020). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | T1176 (Sora on the carpet in al05), the carpet ride (`carpet_room`). |
| **Build/source identity** | local main after b3eb4751; installed Steam KH2FM PC exe. |

## What the executable does

- `N_AL010_BTL` (objentry 0x168, part id 0x1390) is made by FUN_140406940 (called from the object factory
  FUN_1403df930), which keeps it as DAT_142ae9ac0. Its class methods FUN_140406630 and FUN_140406a40 put it in
  physics mode 0x13 (CARPETOBJ, flags 0x902, vtable 0x1405cd9e0) for part id 0x1390. `obj_carpet_obj_idle` (6:62,
  FUN_14053ee20) does the same through FUN_1403b4da0.
- Mode 0x13's enter (FUN_140423310) zeroes +0x108. Its update (FUN_140422fd0), while Sora exists (FUN_1403ba720):
  - Sora not airborne (FUN_1403ba9a0 false): FUN_1403b6760(carpet, Sora, 0) takes his place (+0x670) and turn
    (+0x680).
  - Sora airborne: the carpet takes his turn (FUN_1403b5b70, FUN_1403b6560) and his x and z, with his height only
    when he is lower than the carpet (engine y down: `if sora.y <= carpet.y then carpet.y`).
  - It copies Sora's +0x7b8 bit 6 onto its own.
- Jafar (B_AL020) finds it by entry 360 in his reaction captures, attaches it, plays its motions 151 and 152, and
  when the capture ends (hook L3360) detaches it, starts motion 0 and calls 6:62.

## Before

- The al05 set places `N_AL010_BTL` at (300, 25000, 1500). The room made it a gallery actor (its battle was refused:
  no combat collision entry) and left it standing there, in its bind pose, for the whole fight.
- `carpet_room` drew a second carpet model under Sora, on his place even while he jumped.

## Changes [Rewrite]

- `carpet_room::present`: the field carpet follows mode 0x13 (his place while riding; while he jumps or is blown,
  his x and z and never higher than it already is). When the set placed the carpet object, that actor is the one
  moved and turned, and it plays its first motion looping; the stand-in model is drawn only when no carpet object was
  placed.

## Runs

| Run | Result |
|---|---|
| `jf1` (al05 program 62, before, 1800 ticks) | Carpet actor 1 rejected for battle and left at its spawn; the stand-in drawn under Sora. |
| `jf2` | The placed carpet under Sora, but in its bind pose (narrow). |
| `jf3`, `jf4` | The placed carpet under Sora in its first motion, as wide as the stand-in was; Jafar's acts unchanged. |

## Checks

- cargo build --release -p main --locked: PASS. rustfmt --check on the changed file: PASS. cargo clippy -p main
  --locked -- -D warnings: BLOCKED (it stops in `data`, two findings in `worlds.rs` that this change does not touch).
- The carpet staying low during a carpet jump: NOT RUN (the tour's jump falls in the mission's opening shot).
- Jafar's capture moving the carpet (6:62 after hook L3360): NOT RUN.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The carpet's motion is its set's first slot; the exe's idle motion for the object outside Jafar's reset was
  not traced.
- FUN_140422fd0's landing call (class vtable +0x80 when Sora's floor height is below the carpet) and the +0x7b8 bit 6
  copy (hidden with Sora) are not modelled.
- The capture's `obj_search_by_entry` 360 does not find a gallery actor without a battle, so Jafar's carpet moves in
  his captures are still missing.

## Verdict

PASS at run level for the placed carpet under Sora; the airborne rule NOT RUN.

## Next

Make the carpet a script-visible object so Jafar's capture can attach it and play 151/152, then 6:62.
