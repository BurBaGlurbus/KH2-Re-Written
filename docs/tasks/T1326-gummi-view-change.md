# T1326: Gummi flight view change (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T438 (the rail camera), T541 (the ship's movement), T1315 (gun parts). |
| **Build/source identity** | local main after 41c13159; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

The field is DAT_140aea1a0 (FUN_1401e8ed0): the plane the ship moves in, turned about the rail's Y axis.
- Its fields:
  - +0x80: the ship's field offset;
  - +0x90: the turn;
  - +0x94: the mode, 0..3;
  - +0x98: the requested mode, or -1;
  - +0x9c: flags. Bit 0 means turning, bit 1 a change this frame, bit 2 the last change went backwards. Bit 3 marks a
    scripted turn, which is slower and locks out the pad. Bit 4 locks out changes.
- Reset: FUN_1401e8e50 and FUN_1401e9a40.

**The buttons.** The ship's playing step (FUN_1401fe860; FUN_1401fefc0 does the same) reads them unless a scripted turn
runs or the ship has the goal's flag 0x200000. The flight pad's logical buttons work as follows:
- 0x8000 asks for the next mode (FUN_1401ea120).
- 0x10000 asks for the mode before (FUN_1401ea150).
- The pause menu's Camera setting (DAT_1409ba860 bit 2) swaps these two.
- One of them pressed while the other is held asks for the opposite mode (FUN_1401ea0d0). If the field is still
  turning, it asks for the next mode the last change's way instead.
- 0x20000 asks for the opposite mode.
- Each change plays sound 0xf36d5.

**The turn** (FUN_1401e94a0, once a frame):
- A request becomes the mode.
- The turn moves `wrap(target - turn)` × 0.2 toward the mode's angle, or × 0.1 while scripted. The angles are 0, −π/2,
  π and π/2.
- Within one degree it lands on the angle and bit 0 clears.
- The field's matrix is that turn, then the rail's matrix.

**The camera** (FUN_1401e2c40) turns toward the same angle:
- 6° a frame the short way, or 3° the change's way while scripted (DAT_1405a9cb8), scaled down within 45°.
- Its distance goes to 240, or 200 in mode 2 (DAT_140585efc).
- Only mode 0 trails the eye along the rail.

**The guns** (FUN_140202bd0) pick the quarter turn whose forward lies within 10° of the mode's direction. That direction
is +Z, −X, −Z or +X in modes 0 to 3, for a main-ship gun. Each frame the gun's matrix moves three tenths of the way to
that quarter turn (FUN_140217d40, DAT_140623a28).

## Changes [Rewrite]

`gummi::rail`:
- `Field` holds the mode, request, turn and flags.
- Its methods are `next`, `previous`, `opposite`, `update`, `angle` and `to_rail`.
- `Camera::update` takes the field: its target, the scripted step and direction, mode 2's distance, and no trail off
  mode 0.

`main::gummi_flight`:
- `Flight::field` is updated before the camera.
- `view_change` handles the buttons and the sound, and is logged as `gummi_view_change`.
- `ship_local` turns the ship's field offset into rail space. `ship_place`, the shots' muzzle, prizes, treasures and the
  ship's effects use it.
- `gun_turn` follows the mode's quarter turn at 0.3 a frame, and the shots leave along it.
- Tour aid: `KH2RW_GUMMI_VIEW=<tick>:<hex bits>,...` presses field buttons at those ticks.

## Runs

| Run | Result |
|---|---|
| `vw1` (`KH2RW_GUMMI_VIEW=900:8000,1300:20000 gummi.sh vw1 880,960,1040,1280,1400`, route 1-1) | The changes are logged at tick 900 (mode 0 to 1) and tick 1300 (to 3). Captures at 960/1040/1280 show the ship from its side, at the same screen corner as its field offset (−180, −140). Shots still hit enemies after the turns (`gummi_hit` from tick 1701 onwards in mode 3). |

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p gummi --no-deps -- -D warnings: PASS.
- cargo clippy -p main --bins --no-deps: no finding in the changed files. Other threads' files still have four.
- Compared with the installed game: NOT RUN.

## Uncertainty and what is not built

- [Not built] The gun blocks' own models do not turn yet. Only the shots' direction follows `gun_turn`.
- [Not built] Scripted turns (bit 3, objects 14023e730 / 14023e540 via FUN_1401e9f00) and the lock (bit 4).
- [Not built] The dodge's field-dependent mirror (FUN_1401e9a90).
- [Not built] The enemy routines that switch on the mode (FUN_14022d0b0, FUN_14022d520 and others).
- [I] Enemies, prizes' box and treasures stay placed in rail space, as before.
- [I] FUN_140217d40's matrix blend is taken as an angle blend.
- [I] The ship's model keeps facing along the rail; only its place turns with the field.

## Verdict

PASS at build and unattended-run level for the mode changes, camera, ship place and shots. NOT RUN against the game.

## Next

1. Turn the gun blocks' models with `gun_turn`.
2. Then the scripted turns and their objects.
