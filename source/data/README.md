<h1 align="center">Game file readers</h1>

<p align="center">
  <b>Reads the formats of the installed game. This contains code, not game assets.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../../ARCHITECTURE.md">Architecture</a> ·
  <a href="../../docs/folder-guide.md">Folder guide</a> ·
  <a href="../main/README.md">Main</a> ·
  <a href="../game/README.md">Game</a> ·
  <a href="../visual/README.md">Visual</a> ·
  <a href="../visual/effect/README.md">Effects</a> ·
  <b>Data</b> ·
  <a href="../audio/README.md">Audio</a> ·
  <a href="../../validation/README.md">Validation</a>
</p>

| Files | What they read |
|---|---|
| `src/model_*.rs` | Models and textures |
| `src/motion*.rs` | Animation |
| `src/room_*.rs` | Room geometry and collision |
| `src/*_table.rs` | Tables |
| `src/message*.rs`, `src/font*.rs` | Text |
| `src/object_effect.rs` | Effects |
| `src/bar.rs`, `ard.rs`, `ptya.rs`, `scd.rs` | Game formats; see the [folder guide](../../docs/folder-guide.md#a-few-rust-words) |
| `src/bin/` | Inspection commands |
| `examples/` | Generated boundary checks |

Gameplay rules belong in `game/`.
