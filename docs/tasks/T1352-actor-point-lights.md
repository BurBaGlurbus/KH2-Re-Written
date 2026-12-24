# T1352: Characters take the map's point lights (#214)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #214; actor lighting (T768). |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | `visual::actor_light` (the light table under the feet). |
| **Build/source identity** | local main after 142a80a2; installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

- FUN_14016ffa0, the map's set-up, ends with FUN_140171b60(type-27 entry, the load's group mask).
  - The entry starts with a header: +0 is the offset to the rows, +4 their byte length.
  - Each row is 0x18 bytes: +0 a group number, +4/+8/+0xc the centre, +0x10 the radius, +0x14 RGBA bytes.
  - Each light keeps its colour / 255. It is on only when its group's bit is in the mask.
  - The falloff terms are fixed: 0.125 (DAT_140623a0c), 0.5 (DAT_140623a4c) and 16 (DAT_140623bc4).
- FUN_140170c10 (each frame, each object):
  - It looks up the light table entry under the feet, then calls FUN_140171850 with the point 100 above the feet.
  - FUN_140171850 takes the entry / 255 and finds the first light that is on and whose radius holds the point
    (FUN_140179670, 3D distance).
  - With d = distance / radius, f = clamp(1 / (0.125 + 0.5 d + 16 d²), 0, 1).
  - The colour becomes clamp(entry × (1 − f)) + light × f, clamped. The result × 255 is cut to bytes, alpha
    included, so the shadow's strength changes too.
- Seventeen maps have a type-27 entry (`bar_list` over every map): bb00, bb08, bb12, ca00, ca06, ca23, dc04, dc05,
  he07, he08, mu05, mu10, nm09, po07, tt03, tt10 and wi00.

## What changed

- `visual::actor_light`:
  - `PointLight` and `read_point_lights` (FUN_140171b60), plus `point_lit` (FUN_140171850).
  - `AreaLight::with_points` and `colour_at`. `light_actors` eases toward `colour_at`.
- `visual::room::LoadedRoom::point_lights`: the type-27 entry's bytes.
- `room_spawn`: the lights are read with the room's group mask, and a load prints how many there are and how many
  are on.
- `data/examples/bar_list.rs` skips names the packages do not hold, so it can be handed every area of every world.

## Runs

- pl1: `marker-tt10.json`, 200 frames, release build. Printed "point lights: 4 (4 on)".
- pl2: `issues-nm09.json`, 200 frames. Printed "point lights: 10 (10 on)".

## Checks

- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- `cargo clippy -p visual -p main --lib --bins --no-deps --locked`: no findings in the changed code.
- A character's colour beside a light compared with the installed game: NOT RUN.

## Uncertainty

- [I] The load's group mask is taken to be the room's background group mask (`bg_mask`), the one the map's
  collision and model get. A group switch later in the room does not change which lights are on. No caller was seen
  that reruns FUN_140171b60.

## Verdict

PASS at build and run level; NOT RUN against the installed game.

## Next

A character walked past one of tt10's lights, side by side with the installed game.
