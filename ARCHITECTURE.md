<h1 align="center">Architecture</h1>

<p align="center">
  <b>How the parts of Kingdom Hearts II Re:Written fit together, and where each one lives.</b>
</p>

<p align="center">
  <a href="README.md">README</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <b>Architecture</b> ·
  <a href="CREDITS.md">Credits</a>
</p>

This is a Rust/Bevy rewrite of Kingdom Hearts II Final Mix for Windows (and, untested so far, Linux; see [docs/LINUX.md](docs/LINUX.md)). It reads the selected Steam installation without modifying it.

Scope and acceptance are in the [fidelity contract](docs/fidelity-contract.md), [milestones](docs/milestones.md) and [unknowns](docs/unknowns.md).

> [!TIP]
> Looking for the file to edit? Start with the [folder guide](docs/folder-guide.md). It has examples of common edits, a glossary and the old-to-new name table.

## How data flows

```mermaid
flowchart LR
    install[("Your Steam install<br/>(read only)")] --> validation["validation<br/>checks the files"]
    validation --> data["data<br/>decodes them"]
    data --> game["source/game<br/>game rules"]
    data --> effect["effect<br/>runs effects"]
    game --> visual["visual<br/>draws the state"]
    effect --> visual
    game --> audio["audio<br/>mixes sound"]
```

`main` starts the program and wires these parts together.

- **Checked first.** Every gameplay and installed-data inspection session validates the selected files. Folder names do not qualify a supported build.
- **One direction.** Presentation reads the state. Game rules must not depend on Bevy or the window.
- **Sound is output.** `audio` supplies output rather than game rules.

## Folder map

### Game rules

| Folder | What belongs here | Package |
|---|---|---|
| `source/game/player/` | Player movement, abilities, combat, forms, targeting, party members and some enemy controllers | `player` |
| `source/game/enemy/` | Enemy and boss behavior driven by the game's own object scripts | `enemy` |
| `source/game/area/` | Area setup, spawn activation, exits and progress | `area` |
| `source/game/collision/` | Movement against room geometry | `collision` |
| `source/game/event/` | Cutscene timeline and camera state | `event` |
| `source/game/world_map/` | World map objects, cursor, camera and landing | `world_map` |
| `source/game/gummi/` | Gummi Ship rules, mission records and results | `gummi` |
| `source/game/minigame/` | Minigames | `minigame` |
| `source/game/save/` | Saving and loading, in the PC version's own save format | `save` |

### Picture and sound

| Folder | What belongs here | Package |
|---|---|---|
| `source/visual/` | Rendering, menus, HUD, controller input and scene presentation | `visual` |
| `source/visual/effect/` | Particle and model effect execution; it sits inside the visual folder because it draws what the game produces | `effect` |
| `source/audio/` | Mixing and sound output (waveOut on Windows, cpal elsewhere) | `audio` |
| `source/movie/` | Pre-rendered movie decoding (Windows only) | `movie` |

### Files and startup

| Folder | What belongs here | Package |
|---|---|---|
| `source/main/` | Launcher, application startup, playable scene assembly and developer programs | `main` |
| `source/data/` | Bounded readers for game packages, models, motion, images, text and sound | `data` |
| `validation/` | Selected-install validation, hashing and manifest tools; every gameplay session runs it first | `validation` |
| `source/crash_report/` | The crash log and the crash dialog | `crash_report` |
| `source/android/` | The Android app; see [docs/ANDROID.md](docs/ANDROID.md) | Built only by `tools/Build-Android.ps1` |

### Mods

| Folder | What belongs here | Package |
|---|---|---|
| `source/code_mods/` | The sandbox that runs code mods, and the functions it offers them | `code_mods` |
| `source/creator/` | Recipes a mod carries for new attacks, items, enemies and more | `creator` |
| `modding/` | The code mod SDK, template and examples; see the [modding guide](docs/modding/README.md) | Its own workspace |

### Everything else

| Folder | What belongs here |
|---|---|
| `tools/` | Build helpers and research/verification scripts |
| `docs/` | Guides, evidence, scope, roadmap and acceptance records |

`Cargo.toml` at the root lists the workspace members. Each package has its own `Cargo.toml` and Rust source under `src/`; the folder guide explains these Rust conventions. New folders are added when working code needs them.

## How the program starts

1. `source/main/src/main.rs` starts the KH2RW launcher.
2. `source/main/src/launcher/` checks the game folder and prepares the launch configurations.
3. The launcher, title, world map, field and event then share one process and window. A hand-over loads the next part behind the loading screen (`source/main/src/host.rs`).

The developer test list and the viewers still start the executable again with a program name (`title`, `room`, `model_inspector`, `image_inspector`, ...), so there is no separate game or viewer executable.

The player launcher is selected with `--bin KH2RW` or built with `build.bat`, which names it `KH2RW Launcher.exe`. The default `cargo run -p main` program is the source-free smoke window.

## Where the main pieces are

| Piece | Files |
|---|---|
| The field: the game itself | `source/main/src/test_room.rs` and `test_room/` (the module keeps its historical name; it runs as the `room` program) |
| Areas and cutscenes, connecting state to scenes | `source/main/src/area.rs`, `cutscene/` |
| Title screen | `source/main/src/title.rs` assembles it; its state and banner are `source/visual/src/title.rs` and `title_banner.rs` |
| Pause menu | `source/visual/src/pause_menu.rs`, `pause_menu/` |
| 2D display | `source/visual/src/overlay.rs`, `overlay.wgsl` |
| Shared presentation modules | Listed in `source/visual/src/lib.rs` |
| Model and image viewers | `source/main/src/model_inspector.rs`, `image_inspector.rs` |
| Smoke window and research probes | `source/main/src/bin/` |

## Current limitations

- The visual package still contains menu/title state and input adapters.
- The main package still assembles gameplay and rendering in the field (`test_room`).
- The Shadow, Dusk and Soldier controllers still share the player package.
- A source-bound transactional cache is still planned.

Future behavior work should extract state where it needs independent verification. The current layout does not mean that a simulation or gameplay gate has been completed.

## Private local files

| Place | What it holds |
|---|---|
| `target/` | Disposable compiler outputs |
| `.local/` | Ignored development storage, including historical local test-room files |
| Private storage outside the checkout | Source data, manifests, saves, captures, disassembly, research output, logs and backups |

Do not create tracked asset or mod-data folders containing installed game content. The default-deny `.gitignore` admits only maintained code, documentation, authored fixtures and explicitly reviewed project images.

---

For build commands and required checks, see [CONTRIBUTING.md](CONTRIBUTING.md). For naming and placement rules, see the [folder guide](docs/folder-guide.md).
