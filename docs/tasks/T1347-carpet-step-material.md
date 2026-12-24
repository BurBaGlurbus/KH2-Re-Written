# T1347: Magic carpet steps and dust take material 0x12 (#218)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #218; Agrabah's carpet (#170). |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | footstep-01 research (private), T490 carpet room. |
| **Build/source identity** | local main after 3be5ac0d; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

- FUN_1403b84e0 gives the material that a step (frame trigger 2, FUN_1403b4fc0) uses. It also gives the material that
  foot dust (trigger 19, FUN_140424c60) and FUN_140394900/FUN_140395330/FUN_140395710 use. When the current physics
  mode's flag word (`PTR_PTR_140750d30[i]` +0xc) has bit 5 set, the material is 0x12. Otherwise it is the actor's floor
  material (+0x780).
- Bit 5 is set in three modes only: 10 (0x4012a), 20 (0x40123) and 21 (0x16b). These are the carpet's ride, jump and
  blow. The rewrite's carpet room already uses bit 5 to send a blow to mode 21.
- Material 0x12 has step sounds only in bank 694. The dust table `DAT_1405d4ff0[0x12]` is 0, so there is no dust.

## What changed

- `visual::footsteps::forced_material`: material 0x12 in modes 0xa, 0x14 and 0x15.
- `test_room::room_sound::sora_sounds` and `room_effects::sora_dust` take the forced material from
  `carpet_room::action()` before the floor's.

## Runs

- cp1: `KH2RW_CARPET_TOUR=1`, `carpet-al05-go.json`, 900 frames. The ride, jump and blow ran (`carpet_motion` states
  Ride/Jump). No footstep request was logged in the run. The carpet's ride motions played there carry no frame
  trigger 2, so this run cannot show the step sound itself.

## Checks

- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- rustfmt on the changed files: PASS.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] Which carpet motions, if any, carry step triggers. The rule now matches FUN_1403b84e0 whichever motion plays.
- [Not built] The step sound's place while riding (actor +0x70 instead of +0x670).

## Verdict

PASS at build level; the run shows no regression of the ride. The audible step is NOT RUN.

## Next

A listen on the carpet in the installed game.
