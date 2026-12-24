<h1 align="center">Effects</h1>

<p align="center">
  <b>Executes particle and model effect programs.</b>
</p>

<p align="center">
  <a href="../../../README.md">README</a> ·
  <a href="../../../ARCHITECTURE.md">Architecture</a> ·
  <a href="../../../docs/folder-guide.md">Folder guide</a> ·
  <a href="../../main/README.md">Main</a> ·
  <a href="../../game/README.md">Game</a> ·
  <a href="../README.md">Visual</a> ·
  <b>Effects</b> ·
  <a href="../../data/README.md">Data</a> ·
  <a href="../../audio/README.md">Audio</a> ·
  <a href="../../../validation/README.md">Validation</a>
</p>

| File | What it does |
|---|---|
| `src/lib.rs` | Defines shared state and output |
| `src/programs.rs`, `ribbon.rs`, `thunder.rs` and related files | Execute effect types |

- File decoding lives in `data/src/object_effect.rs`.
- Drawing lives in `source/visual/src/effects.rs` and `effect_draw.rs` (texture, blend).
- No installed effect assets belong here.
