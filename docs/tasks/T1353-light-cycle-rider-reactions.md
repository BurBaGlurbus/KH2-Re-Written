# T1353: Light Cycle riders react as cycles (#215)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #215; enemy hit reactions (T1060). |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | the rider's action (`Sysobj::cycle`, T540) and its crash on death (motion 16). |
| **Build/source identity** | local main after 86a9d18c; installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

- FUN_1403d2fe0, the engine's reaction to a hit, first checks the object's current action. When the action's index
  is 0x17 (`YS::ACTION_LIGHTCYCLE`), it calls FUN_1404036f0 and returns. The on-foot classes (knock, flinch, blow) are
  skipped.
- FUN_1404036f0:
  - It takes the side as the y of facing × hit direction (FUN_1403b56e0's (sin yaw, 0, cos yaw), FUN_140142120).
  - It reads the attack's ATKP row +0x2b (FUN_1404ad270 of the record's +0x20).
    - 0: motion 0x1e.
    - 1: motion 0x1f when the side is ≤ 0, else 0x20. Then a knock along the facing turned by −π/2 (DAT_1405b2e48)
      or +π/2 (DAT_140623ab0), with FUN_1403b7680. The strength is FUN_1403ceab0's, through FUN_1403d4960 (×0.1).
      With +0x6cc bit 2 it also plays motion 10 or 11 on the partner object at +0xe10 (1 or 2 for object 0xbd).
    - 2: motion 0x10, the crash.
    - 3: motion 0x22 when the side is ≤ 0, else 0x21.
    - Any other value: nothing.
  - Each motion starts with no blend (FUN_1403c86a0), with idle queued behind it (FUN_1403c8310(0)).

## What changed

- `data::battle_tables::Attack::tr_reaction` reads ATKP +0x2b.
- The hit carries it into `Sysobj::damage_tr_reaction`, from `damage::Hit::tr_reaction` and `HitRecordInfo`, from the
  script hits and the field hits.
- `enemy::damage::Object::react` sends a rider (`sys.cycle` set) to the new `cycle_react` (FUN_1404036f0) and skips
  the on-foot classes.

## Checks

- `cargo check --workspace --all-targets --locked`: PASS.
- `cargo clippy -p data -p enemy -p main --lib --no-deps --locked`: no findings in the changed code.
- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- Run lc1 (`minigame-tr02.json`, 2400 frames, `KH2RW_CYCLE_TURN=left`): the race ran with no faults. No rider was hit
  in the unattended run, so the new reactions were not seen.
- A rider hit in the Light Cycle game, compared with the installed game: NOT RUN.

## Uncertainty

- [U] The partner motion of kind 1 (+0xe10, +0x6cc bit 2) is not ported. The rewrite has no partner object for a
  rider.
- [I] The facing is the object's yaw. FUN_1403b56e0 takes it from +0x60/+0x68 instead when the object has a parent
  (+0x6a0). Riders have none.

## Verdict

PASS at build level; NOT RUN in game.

## Next

A rider hit side by side with the installed game.
