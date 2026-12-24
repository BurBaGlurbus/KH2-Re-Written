# T421 — Objects' own collision meshes: stand on them, ride them

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("keep working on them", then "tell everyone to keep on working and making everything 1:1" after the question whether to start this). Issues #155 (riding platforms) and #156 (dynamic colliders in the map hit record). Gate: development of map collision in the test room; no final gate is inferred.
Prerequisites: T219, T401, T418. Build identity: branch `issue-156-dynamic` from local `main` at `81deca4` plus this change, rebased onto `main`, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a read-only project copy.

Private evidence (outside the checkout): `research\issues-20261106\out\` (`d15`..`d19`: FUN_1403b2b80, FUN_1403bf5e0, FUN_1403bfab0, FUN_14040a2b0, FUN_14040a380, FUN_140409de0/e70/f30/f60/fc0, FUN_14040a000/060, FUN_14040a0a0, FUN_1401638f0, FUN_140163750, FUN_140163a90, FUN_1401639b0, FUN_140174470, FUN_140173ef0, the traps FUN_14042c440..c500; `d16` FUN_1403da940; `a2` its disassembly; `f9c0.txt`, `f9c8.txt` field users; `dd3.txt` DAT_140751008), `research\playable-room-20261008\combo-01\g\d16\1401752e0_FUN_1401752e0.c` and the T219 decompiles; the census `%USERPROFILE%\kh2-issues-out\colobj.txt`; runs `g2`..`g5` under `%USERPROFILE%\kh2-issues-out\i156\`.

## What the executable does

- **Where the meshes come from.** FUN_1403da940 looks up BAR type 0x26 in the object's archive (FUN_1403a6420) and hands it to FUN_14040a2b0 with objentry +0x48 bit 6. The entry holds a mesh count at +4 and one record per mesh from +8: the bone code that places it and the offset of its COCT. Each COCT becomes a collision world (FUN_1401722f0, every group on), linked into one list (`DAT_140abccc0`) with the object's collider id (`DAT_142ae9de0`). Without bit 6 the mesh gets +0x10 bit 0: it holds bodies up but doesn't push them. In the installed archives 21 objects have meshes, all in `obj/<model>.a.us`: B_HE100 (59 meshes), B_MU120, B_MU130, B_LK120, B_EX180, B_EX340, and fifteen gimmicks (F_BB120, F_WI360, F_TR060..100, F_TT000, F_EH050/060/110, F_HB050/060/140).
- **Placing them.** Objects with meshes update before the others (FUN_1403bf5e0). FUN_14040a380 gives each mesh the matrix of its bone code (FUN_1403b50f0) through FUN_140174470, keeping the last two (the +0x10 index flips).
- **The solve.** FUN_14016fec0 first sweeps the body against every mesh that is on, pushes and isn't its own (FUN_1401638f0). A push that the sweep reports restarts the displacement from the result. Then it sweeps the map. Then it probes floors on the meshes (FUN_140163750), the highest found floor winning, and sweeps the map again from it; only without a mesh floor does it probe the map's floor. A mesh query moves into the mesh's space through the inverse matrix and its results come back through the matrix (FUN_1401752e0, FUN_140173b30, FUN_140172640, FUN_140173500 when W+0xe5 is 0).
- **Riding.** After a grounded move whose floor is a mesh, FUN_140409e70 keeps that object and mesh (obj+0x9d8). Next tick FUN_14040a0a0 carries the body by the mesh's change from its previous matrix to its current one, and turns its heading by the angle the world +z direction is turned through.
- **Scripts.** 1:255 / 1:256 switch all of the object's meshes off or on, and 1:335 / 1:336 those on one bone (+0x10 bit 1). 1:344 clears them.

## Changes

- `collision::World`: a world matrix and its inverse (`set_matrix`, `degenerate`), used by the sweep, the rays, the floor side test and the normals. `solve_with` runs FUN_14016fec0 over the colliders, and `Solved::collider` reports which collider gave the floor (or whose floor ray hit last). The world is now cloneable.
- `data::object_collision_meshes`: reads the type 0x26 entry. The `collision_objects` research tool lists the objects that have one.
- `enemy_combat`: a battle object's meshes are loaded with its assets (`object_meshes`), and `mesh_matrix` places a mesh by its bone code in the engine's frame, the same way shapes are placed.
- `MapWorld`: the object meshes join Sora's solve. They are placed every tick by `enemy_battle`, switched by the scripts' 1:255/256/335/336 calls, and dropped with their actor. Sora's move records what he stands on, and his next tick takes the mesh's carry and turn (`ride`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| Unit tests `a_moved_mesh_answers_rays_and_normals_in_the_world`, `a_raised_collider_floor_wins_and_names_its_collider`, `a_solid_moved_wall_pushes_and_a_floor_only_one_does_not`; `object_collision_meshes` reader test (generated data) | PASS |
| Census of the installed archives (`colobj.txt`) | 21 objects, every mesh read |
| Groundshaker fight (lk area 15, programs 59/59), `--enemy-combat-tour`, release (`g2`..`g5`) | PASS as far as it reaches: exit 0. Both B_LK120 objects joined their two meshes (bones 0x4c and 0x75, floor-only); the meshes' frames followed the bones as the boss moved (logged every 600 ticks). Sora never got onto it in the tour, so no `sora_rides` record |
| Standing on and riding a mesh in a run | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- The engine-frame matrix is built from the posed bones the way `transform_shapes` places collision shapes [I]. It hasn't been checked against a capture.
- Only Sora meets the meshes. Enemies' and party members' body solves (`body_move`) don't yet, because their own collider id would have to be passed through.
- FUN_1401638f0 keeps a collider's push only when the sweep reports a touch. Knee-sphere pushes don't count, so a mode-1 body standing still can pass through a solid mesh's side, as translated.
- The ride's vertical carry is dropped: Sora's push takes x and z only, and the floor snap follows the mesh.
- The order is approximate: meshes are placed with their actor's tick, not all before every other object (FUN_1403bf5e0).
- 1:344 (`obj_clear_occ`) isn't routed, and the gimmicks (F_*) aren't spawned as objects in this room.

## Verdict

PASS for the solver, the meshes and Sora's side; standing and riding haven't been seen in a run.

## Next

#155 and #156: enemies and the party in the mesh solve, the gimmick objects, and a run where Sora reaches a mesh (a lift or the Groundshaker's back).
