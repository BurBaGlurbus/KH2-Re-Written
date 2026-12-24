<h1 align="center">Game rules</h1>

<p align="center">
  <b>How the game plays, kept apart from how it is drawn.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../../ARCHITECTURE.md">Architecture</a> ·
  <a href="../../docs/folder-guide.md">Folder guide</a> ·
  <a href="../main/README.md">Main</a> ·
  <b>Game</b> ·
  <a href="../visual/README.md">Visual</a> ·
  <a href="../visual/effect/README.md">Effects</a> ·
  <a href="../data/README.md">Data</a> ·
  <a href="../audio/README.md">Audio</a> ·
  <a href="../../validation/README.md">Validation</a>
</p>

| Start in | For |
|---|---|
| `player/` | Movement, combat, abilities and current enemy controllers |
| `area/` | Rooms, exits and progress |
| `collision/` | Walls and floors |
| `event/` | Cutscene timeline and camera state |

Game state should be testable without the renderer.
