# T1065 — Code mod API: attack volumes, game models, a preload panel

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-27, requested by burba for the Skate 3 riding mod: "the
skateboard model should be using the kh2 skateboard model. tricking against enimes
should do damage to them ... it should def add a new menu to preload skate 3 first".
Brief from the project's coordinator session: host functions for attack volumes and
for drawing the game's own models, and a "Preloading mods" panel.

Gate: none (a rewrite addition; the original has no mods). No gameplay gate moves.
Prerequisites: T1064 (code mods). Build: branch `mod-api-models-attacks` from
`cd0d9c8f`, Rust 1.99.0. Source: the selected Steam KH2FM install, read only, admitted
by `verify_session` for the one model measurement below.

## What changed

- `source/code_mods`: groups `attack` and `models`; host functions
  `attack_sphere(key, atkp, x, y, z, radius, height) -> i32` (16 a tick),
  `model_show(name_ptr, name_len, matrix_ptr) -> i32` (4 a tick, names
  `[A-Za-z0-9_]{1,32}`) and `model_bounds(name_ptr, name_len, out) -> i32`;
  `Requests::{attacks, models, model_loads}` (one tick), `Snapshot::models`.
- `test_room::mod_hooks`: each tick the mods' spheres become `Game::mod_attacks`
  (instance key `1 << 55 | slot << 40 | key << 8 | 2 << 5`; spheres of one key are one
  volume; ATKP 0 is row 126). `enemy_battle_hits::push_other_volumes` and
  `room_enemy::weapon_volumes` strike with them as Sora's own volumes, so damage,
  sparks, sounds, the hit record and the `HIT_DEALT` event are the normal path.
  Models are read once on a worker thread (bind pose, `merge_parts_by_texture`) and
  drawn under the field's root with `room_spawn::spawn_model`; not shown, hidden.
- `mods::preload_panel`: while any code mod is `Starting`, a corner panel names it
  (title and field); failures stay 6 s after every start ended.
- SDK `kh2mod::attack::{sphere, cylinder, DEFAULT}`, `kh2mod::model::{show, bounds,
  place}`; docs api-reference, design, tutorial, schema; FOR-AI regenerated.

Dedupe, as read in the code: a volume key maps to an attack id in
`EnemyRuntime::instance_ids` while the key is seen every tick (`retire` frees it the
tick it is not); each enemy's record keeps the ids that struck it (`record_mut().hit`,
`record.has`), so one key held over ticks strikes each enemy once. [rewrite design]

## Evidence

| Check | Result |
| --- | --- |
| `cargo test -p code_mods --locked` | PASS, 5 tests (3 new: groups refused, attack checks/cap, model checks/cap/bounds) |
| `cargo clippy -p main -p code_mods --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy --target wasm32-unknown-unknown --locked -- -D warnings` in `modding/` | PASS |
| `cargo fmt --all --check` | PASS |
| `cargo build --release --locked -p main` | PASS |
| `cargo test --locked -p main` | PASS, 7 tests |
| F_TT010 / F_TT010_SORA measured (private scratch probe, not kept) | 358 vertices, 8 bones; bind pose x −28.7..28.7, y 0..17.55, z −59.9..59.9 |
| In-game run of a mod using the new functions | NOT RUN |

## Uncertainty

- ATKP 126 as the default is taken from T064/T434's ground combo list; its row was not
  dumped here. Hits were not seen in game (NOT RUN).
- Which end of the board is its nose is not known (the mesh is near symmetric in z).

Verdict: PASS at build and unit-test level; in-game behaviour NOT RUN.
Next: the Skate 3 mod uses `attack::sphere` for tricks and `model::show("F_TT010", ..)`
on its deck transform; run it in a field room with enemies.
