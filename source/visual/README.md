<h1 align="center">Visuals and presentation</h1>

<p align="center">
  <b>Draws the rooms, the HUD and the menus, and reads the controls.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../../ARCHITECTURE.md">Architecture</a> ·
  <a href="../../docs/folder-guide.md">Folder guide</a> ·
  <a href="../main/README.md">Main</a> ·
  <a href="../game/README.md">Game</a> ·
  <b>Visual</b> ·
  <a href="effect/README.md">Effects</a> ·
  <a href="../data/README.md">Data</a> ·
  <a href="../audio/README.md">Audio</a> ·
  <a href="../../validation/README.md">Validation</a>
</p>

| Path | What it does |
|---|---|
| `src/pause_menu/` | Equipment, abilities, items and journal screens |
| `src/hud.rs`, `gauge.rs`, `level_up.rs` | Draw the HUD |
| `src/room.rs`, `scenery.rs` | Load scene presentation |
| `src/overlay.rs`, `overlay.wgsl` | Compose the 2D display |
| `src/input.rs`, `controller.rs` | Adapt input |
| `src/lib.rs` | Lists the shared modules |

> [!NOTE]
> Menu and title state still lives here; see the limitations in [ARCHITECTURE.md](../../ARCHITECTURE.md).
