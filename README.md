> [!WARNING]
> **This project is entirely written with AI.**
> The code is written with Claude Code under the owner's direction, and playtested by the owner.
> Everything ever prompted and output responded are in [docs/tasks](docs/tasks)
>
> - **Making something with AI?** Always open source it.
> - **Downloading something made with AI?** Always check the source of what you're downloading first. All of this project's code is in this repository.

<p align="center">
  <img src="docs/images/readme-banner.webp" alt="Kingdom Hearts II Re:Written" width="100%">
</p>

<h1 align="center">Kingdom Hearts II Re:Written</h1>

<p align="center">
  <b>A Rust and Bevy rewrite of Kingdom Hearts II Final Mix that runs on your own installed copy of the game.</b>
</p>

<p align="center">
  <a href="https://rust-lang.org"><img src="https://img.shields.io/badge/built_with-Rust-e0662a?style=for-the-badge&labelColor=16255e" alt="Built with Rust"></a>
  <a href="https://bevy.org"><img src="https://img.shields.io/badge/engine-Bevy-c98a12?style=for-the-badge&labelColor=16255e" alt="Engine: Bevy"></a>
  <a href="docs/mods.md"><img src="https://img.shields.io/badge/mods-.kh2mod-2456c8?style=for-the-badge&labelColor=16255e" alt="Mods: .kh2mod"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache_2.0-5b6270?style=for-the-badge&labelColor=16255e" alt="License: Apache 2.0"></a>
</p>

<p align="center">
  <a href="#getting-started">Getting started</a> ·
  <a href="docs/controls.md">Controls</a> ·
  <a href="#mods">Mods</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#credits">Credits</a>
</p>

> [!IMPORTANT]
> **No game files are in this repository, only code.**
> To play it you need your own Steam copy of Kingdom Hearts HD 1.5 + 2.5 ReMIX, which the program reads at runtime.

<table>
  <tr>
    <td width="50%" valign="top">
      <b>Runs on your own game</b><br>
      The launcher finds your Steam install, checks it and reads it as you play. Your game files are never changed.
    </td>
    <td width="50%" valign="top">
      <b>Plays like the PC version</b><br>
      Keyboard, mouse and controller follow the original, including your own key settings. See the <a href="docs/controls.md">controls</a>.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <b>Mods built in</b><br>
      Drop a mod in one folder and switch it on or off from the title screen. OpenKH mods and <code>.kh2pcpatch</code> patches work too.
    </td>
    <td width="50%" valign="top">
      <b>Make your own</b><br>
      Swap models, textures and sounds, or write code mods that run in a sandbox. Start with the <a href="docs/modding/README.md">modding guide</a>.
    </td>
  </tr>
</table>

## Status

**Very early.** The worlds can be explored and it works as a sandbox, but most of the game is not finished yet.

## Getting started

1. Install [Rust](https://rustup.rs) and the Visual Studio C++ build tools.
   The toolchain version is pinned in `rust-toolchain.toml`, and rustup installs it on first use.
2. Run `build.bat` from this folder.
3. Start the launcher:

   ```powershell
   & '.\target\release\KH2RW Launcher.exe'
   ```

On first launch it finds your Steam install (or lets you browse to it), checks that it is a supported version, and then offers the title screen and the test room.

<details>
<summary><b>Linux</b> (untested so far)</summary>
<br>

Install Rust and the system packages listed in [docs/LINUX.md](docs/LINUX.md), then build and start the launcher:

```bash
./build.sh
"target/release/KH2RW Launcher"
```

</details>

<details>
<summary><b>Android</b></summary>
<br>

On Windows, `build-mobile.bat` builds the APK and copies it to the Desktop.
[docs/ANDROID.md](docs/ANDROID.md) lists the tools it needs and where the game files go on the phone.

</details>

## Mods

1. Put a mod's `.kh2mod` file in the `mods` folder.
2. Choose **MODS** on the title screen to turn it on or off.

[docs/mods.md](docs/mods.md) explains how to install mods, and how to make and export your own from the template.

## Documentation

| Playing and modding | Working on the code |
|---|---|
| [Controls](docs/controls.md) | [Building, checks and contributing](CONTRIBUTING.md) |
| [Installing and making mods](docs/mods.md) | [Folder guide](docs/folder-guide.md) |
| [Modding guide](docs/modding/README.md) | [Architecture](ARCHITECTURE.md) |
| [Progress report](docs/progress/README.md) | [All documentation](docs/README.md) |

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

If you are a rights holder and have a concern about this project, please open an issue.

## License

Apache-2.0, see [LICENSE](LICENSE). Third-party notices are in [NOTICE](NOTICE).
