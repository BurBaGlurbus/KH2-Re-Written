<h1 align="center">Audio output</h1>

<p align="center">
  <b>Mixes the game's sounds and plays them on each system.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../../ARCHITECTURE.md">Architecture</a> ·
  <a href="../../docs/folder-guide.md">Folder guide</a> ·
  <a href="../main/README.md">Main</a> ·
  <a href="../game/README.md">Game</a> ·
  <a href="../visual/README.md">Visual</a> ·
  <a href="../visual/effect/README.md">Effects</a> ·
  <a href="../data/README.md">Data</a> ·
  <b>Audio</b> ·
  <a href="../../validation/README.md">Validation</a>
</p>

| File | What it does |
|---|---|
| `src/lib.rs` | Mixes sounds |
| `src/winmm.rs` | Adapts output to Windows |
| `src/cpal_device.rs` | Adapts output to other systems |

Sound-file readers live in `data/`; scene sound requests live in `visual/`.
