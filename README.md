<p align="center">
  <img src="source/visual/assets/kingdom-hearts-final-rewrite-logo.png" alt="Kingdom Hearts II Re:Written logo" width="720">
</p>

<h1 align="center">Kingdom Hearts II Re:Written</h1>

<p align="center">
  A Rust and <a href="https://bevy.org">Bevy</a> rewrite of Kingdom Hearts II Final Mix that runs on your own installed copy of the game.
</p>

<p align="center">
  <a href="#getting-started">Getting started</a> ·
  <a href="docs/controls.md">Controls</a> ·
  <a href="#mods">Mods</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="CREDITS.md">Credits</a>
</p>

> [!IMPORTANT]
> **No game files are in this repository, only code.**
> To play it you need your own Steam copy of Kingdom Hearts HD 1.5 + 2.5 ReMIX, which the program reads at runtime.

## Status

**Very early.** The worlds can be explored and it works as a sandbox, but most of the game is not finished yet.

This is an AI-written project: the code is written with Claude Code under the owner's direction, and playtested by the owner.

## Getting started

1. **Install the tools.** You need [Rust](https://rustup.rs) and, on Windows, the Visual Studio C++ build tools.
   The toolchain version is pinned in `rust-toolchain.toml`, and rustup installs it on first use.
2. **Build it.** Run the script for your platform from this folder:

   | Platform | Script | Notes |
   |---|---|---|
   | Windows | `build.bat` | Builds the launcher |
   | Linux | `./build.sh` | Untested so far, see [docs/LINUX.md](docs/LINUX.md) |
   | Android | `build-mobile.bat` | Builds the APK (on Windows), see [docs/ANDROID.md](docs/ANDROID.md) |

3. **Start the launcher.** On Windows:

   ```powershell
   & '.\target\release\KH2RW Launcher.exe'
   ```

   On Linux, run `"target/release/KH2RW Launcher"`.

   On first launch it finds your Steam install (or lets you browse to it), checks that it is a supported version, and then offers the title screen and the test room.

The keyboard, mouse and controller follow the PC version. The full list is in [docs/controls.md](docs/controls.md).

## Mods

1. Put a mod's `.kh2mod` file in the `mods` folder.
2. Choose **MODS** on the title screen to turn it on or off.

[docs/mods.md](docs/mods.md) explains how to install mods, and how to make and export your own from the template.

## Documentation

| Page | What it covers |
|---|---|
| [Controls](docs/controls.md) | Keyboard, mouse and controller |
| [Mods](docs/mods.md) | Installing and making mods |
| [Contributing](CONTRIBUTING.md) | Building, checks and making a change |
| [Folder guide](docs/folder-guide.md) | Where to find things in the code |
| [Architecture](ARCHITECTURE.md) | How the parts fit together |
| [Progress report](docs/progress/README.md) | What has been checked against the original |

## Credits

Made by TheGlurbus ([@BurBaGlurbus](https://github.com/BurBaGlurbus)).
The game's file formats are read following [OpenKH](https://git.openkh.dev/).
Everyone else whose work helped is in [CREDITS.md](CREDITS.md).

## Disclaimer

Kingdom Hearts II Re:Written is an unofficial, non-commercial fan project.
It is not affiliated with or endorsed by Square Enix or Disney.
Kingdom Hearts and all of its content, including characters, models, textures, animations, audio and trademarks, belong to Square Enix and Disney.
No game data is included in or distributed with this repository.

- You need your own legitimately purchased copy of the game.
- Do not commit, upload or share anything taken from your game files.
- No warranty is given; use it at your own risk.
- Entirely coded with AI. (Claude Code)

If you are a rights holder and have a concern about this project, please open an issue.

## License

Apache-2.0, see [LICENSE](LICENSE). Third-party notices are in [NOTICE](NOTICE).
