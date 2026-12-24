<h1 align="center">Selected game source</h1>

<p align="center">
  <b>Checks that the chosen game files are the ones the program supports.</b>
</p>

<p align="center">
  <a href="../README.md">README</a> ·
  <a href="../ARCHITECTURE.md">Architecture</a> ·
  <a href="../docs/folder-guide.md">Folder guide</a> ·
  <a href="../source/main/README.md">Main</a> ·
  <a href="../source/game/README.md">Game</a> ·
  <a href="../source/visual/README.md">Visual</a> ·
  <a href="../source/visual/effect/README.md">Effects</a> ·
  <a href="../source/data/README.md">Data</a> ·
  <a href="../source/audio/README.md">Audio</a> ·
  <b>Validation</b>
</p>

| File | What it does |
|---|---|
| `src/lib.rs` | Validates and hashes the selected files |
| `src/main.rs` | The manifest command, below |

```powershell
cargo run -p validation --locked -- <install-root> <private-manifest>
```

> [!IMPORTANT]
> Every gameplay session validates the selected source. Cached names and remembered paths cannot admit a build. Keep the installation read-only.
