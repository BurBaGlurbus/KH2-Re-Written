<h1 align="center">Application and launcher</h1>

<p align="center">
  <b>Starts KH2RW, checks the game folder and assembles the scenes.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../../ARCHITECTURE.md">Architecture</a> ·
  <a href="../../docs/folder-guide.md">Folder guide</a> ·
  <b>Main</b> ·
  <a href="../game/README.md">Game</a> ·
  <a href="../visual/README.md">Visual</a> ·
  <a href="../visual/effect/README.md">Effects</a> ·
  <a href="../data/README.md">Data</a> ·
  <a href="../audio/README.md">Audio</a> ·
  <a href="../../validation/README.md">Validation</a>
</p>

| Path | What it does |
|---|---|
| `src/main.rs` | Starts KH2RW |
| `src/launcher/` | Checks the game folder and prepares configurations |
| `src/test_room/`, `src/area.rs`, `src/cutscene/` | Assemble scenes |
| `src/bin/` | The smoke window and developer probes |
| `model_inspector.rs`, `image_inspector.rs` | The model and image viewers, which run inside the launcher |

Launch:

```powershell
cargo run -p main --bin KH2RW --locked
```

Smoke test:

```powershell
cargo run -p main --locked -- --frames 180
```

`build.bat` names the built launcher `KH2RW Launcher.exe`; it is the only executable the build leaves.
