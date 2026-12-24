# T1074: a code mod's own meshes (host API 1.2)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1074 |
| **Gate** | none (modding kit; no gameplay gate moves) |
| **Owner** | Claude, for burba (project thread, 2026-11-29) |
| **Prerequisites** | T1064 (code mods), T1073 (host API 1.1) |
| **Build / source identity** | branch `claude/project-thread-1m2yyv` from local main `8a4ab14b`; the selected KH2FM source validated by the room run as always. |

## Why

burba asked for MW2 mode's rifle to be drawn (the Skate 3 Riding mod's MW2 mode, which
reads MW2's own M4A1 from the player's own Modern Warfare 2 install). The host could only
show the game's own `obj/` models (`model_show`), so a mod had no way to draw geometry of
its own.

## What

Host API 1.2, group `models`:

- `mesh_create(vertices, vertex_count, indices, index_count, width, height, rgba) -> id`:
  36-byte vertices (position, normal, texture position, colour), `u32` indices, an
  optional RGBA picture. Up to 32 meshes, 65,536 vertices and 262,144 indices each,
  400,000 vertices in all.
- `mesh_update(id, vertices, vertex_count)`: the vertices replaced (the same count), for
  a mesh the mod skins or moves itself each tick.
- `mesh_delete(id)`.
- `mesh_show(id, matrix, flags)`: drawn this tick in world space, up to 32 a tick; flag 1
  draws it in front of the room (unfogged, with a depth bias) for a first-person weapon.

The game does not light a mod's mesh (unlit, the vertex colour times the picture, as the
game's own models are drawn); the picture is taken as gamma space, as the game's own
textures. A mod turned off loses its meshes.

- `source/code_mods/src/frame.rs`: `MeshVertex`, `MeshOp`, `MeshDraw`, in `Requests`.
- `source/code_mods/src/api.rs`: the three functions, their limits, `ADDED` (2).
- `source/code_mods/src/spec.rs`: `HOST_API` 1.2.
- `source/main/src/test_room/mod_hooks.rs`: `mod_meshes` (in `RoomSet::ObjectPresent`).
- `modding/sdk`: `mesh::{Mesh, Vertex, FRONT}`, `API_MINOR` 2.
- `docs/modding`: api-reference, compatibility, code-mods-design; FOR-AI regenerated.

## Checks

- `cargo test --locked -p code_mods`: PASS (`mesh_create_show_delete` added).
- `cargo build --locked --release -p main`: PASS.
- `cargo fmt --all --check`: PASS.
- `cargo clippy --locked -p code_mods -p main --all-targets -- -D warnings`: PASS (the
  two crates changed; the whole workspace was NOT RUN).
- `cargo test --locked` for the whole workspace and the 180-frame smoke: NOT RUN.
- Second room run after `mesh_update` was added: the mod's skinned hands and rifle (four
  meshes, about 6,900 vertices, updated every tick) drawn and moving; the mod's tick
  took 1.16 ms on average. `cargo clippy` on `code_mods` PASS after the change; on `main`
  NOT RUN again after it (the release build passed).
- Room run with the Skate 3 Riding mod (MW2 mode entered by its test hook, the M4A1 mesh
  of 3,833 vertices with its 1024 x 1024 picture drawn with flag 1 each tick): the rifle
  is on screen at the hip, in front of the room. Evidence: private local captures of
  that run (`mw2gun2`, outside the checkout, not in Git).

## Uncertainty

- The depth bias that keeps a `flags` 1 mesh in front of the room is a constant
  (`FRONT_DEPTH_BIAS`); a wall nearer than the weapon's own depth can still cut it. Not
  measured against every room.
- The game does no skinning for a mod: a mod that animates a mesh computes its vertices
  and hands them over each tick (`mesh_update`), which uploads the mesh again.

## Verdict

PASS for the API as specified above (unit test and one room run). Not a gameplay gate.

The row for this record in `docs/tasks/README.md` is left to the merge into main (the
index has other threads' uncommitted rows there).

## Next

Hands and animated parts for MW2 mode's view model (the mod's side: MW2's `xanim`
format); a skinned or updatable mesh in the API if rigid parts are not enough.
