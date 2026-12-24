# T991 — Ten tests out of quiet files

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T991 |
| **Gate** | none |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T706 |
| **Build/source identity** | rewrite at branch `wt/cutscene-open` off local main b1ba17a1 |

burba (2026-11-27): "reduce tests". The project rule is a suite of about one or two tests; T706 left two, and 38 had grown back.

## Changes

The `#[cfg(test)]` blocks of these files are removed (one test each): `audio/src/lib.rs`, `data/src/clip_import.rs`, `data/src/motion_mix.rs`, `game/player/src/controller/tick.rs`, `game/world_map/src/landing.rs`, `main/src/app_storage.rs`, `main/src/area/read_ahead.rs`, `main/src/sandbox.rs`, `main/src/touch_controls.rs`, `visual/src/touch_settings.rs`.

Kept: the BAR round trip (`data/src/bar.rs`), the jump arc (`player/src/actor_physics.rs`) and the prize flight (`player/src/enemy_prizes.rs`).

Not touched, 25 tests: files with another thread's uncommitted edits in the main folder (`creator/src/recipe.rs`, `data/src/creations.rs`, `main/src/mods.rs`, `main/src/test_room/move_runner.rs`), the rest of the creator and mod work in progress (`creator/src/{tables,import,look}.rs`, `main/src/mods/creator.rs`, `code_mods/src/tests.rs`), and the Android activity crate.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p audio -p data -p player -p world_map -p visual -p effect -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test` | NOT RUN (project rule) |

## Verdict

PASS at build level.

## Next

The 25 left, once their threads have landed.
