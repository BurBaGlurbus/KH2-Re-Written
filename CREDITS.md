<h1 align="center">Credits</h1>

<p align="center">
  <b>The people and projects behind Kingdom Hearts II Re:Written.</b>
</p>

<p align="center">
  <a href="README.md">README</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="ARCHITECTURE.md">Architecture</a> ·
  <b>Credits</b>
</p>

> [!NOTE]
> This is an unofficial fan project. Kingdom Hearts is a trademark of Square Enix and Disney.
> This repository contains no game files, textures, models, sounds or saves. The program reads them from the user's own copy of the game.

Made by TheGlurbus ([@BurBaGlurbus](https://github.com/BurBaGlurbus)), with code written by Claude Code.

This page is the readable summary. The legal notices and pinned source details are in [NOTICE](NOTICE), and the project's own code and documents are Apache-2.0 (see [LICENSE](LICENSE)).

## Built on

Code, formats or name lists from these projects are part of this one.

| Project | What it gave us | Licence |
|---|---|---|
| [OpenKH](https://git.openkh.dev/)<br>Open Kingdom Hearts Research and Development | Our package, model, message, motion and font readers, and support for OpenKH mods | Apache-2.0 |
| [OpenKH documentation](https://openkh.dev/) | The name lists in the debug menu and the logs, the debug menu's page layout and the list of unused models | Apache-2.0 |
| .NET runtime | Math ordering for the bind and coordinate profiles | MIT |
| bevy_mikktspace | Tangent generation for native mesh inspection | Zlib, and MIT or Apache-2.0 |
| zlib-rs | Pulled in through the image codec feature | Zlib |
| android-activity | The Android app's activity glue, included here with a patch ([details](source/android/android-activity/PATCHED.md)) | MIT or Apache-2.0 |

<details>
<summary><b>Exact versions and files</b></summary>
<br>

**OpenKH**
- Readers: pinned at commit `7a3b945c538d32c6a285128c98aefba093f52ceb`.
- Mod support: commit `41ac7b5fc542e92aa56b6b9b89973360877a5d96`.
- Changes are listed in [NOTICE](NOTICE).

**OpenKH documentation** (name lists in `source/data/src/openkh_*.tsv`)
- Objects: `docs/kh2/dictionary/obj.md` at commit `2b068db7aa7d2ab9c8e0245ceabd8be524a9b57a` (unchanged at `2fc6c2c4a9783a7ab0124e2a82cd71fcbae4404b`).
- Enemies, commands, GET BONUS events and item icons: `enemy.md`, `commands.md`, `events.md` and `icons.md` at commit `2fc6c2c4a9783a7ab0124e2a82cd71fcbae4404b`.
- Page layout: the E3 2014 demo debug menu page.
- Unused models: the unused content page.
- No game data is included.

**Licence texts** (in `docs/release/`)
- .NET runtime: [dotnet-runtime-LICENSE.txt](docs/release/dotnet-runtime-LICENSE.txt)
- bevy_mikktspace: [bevy-mikktspace-MIT.txt](docs/release/bevy-mikktspace-MIT.txt) and [bevy-mikktspace-Zlib.txt](docs/release/bevy-mikktspace-Zlib.txt)
- zlib-rs: [zlib-rs-LICENSE.txt](docs/release/zlib-rs-LICENSE.txt)

</details>

## Learned from

These were used to check or understand things. No code from them was copied.

| Project | How it helped | Licence |
|---|---|---|
| [zcroker/kh2](https://github.com/zcroker/kh2)<br>built on [GovanifY/kh2](https://github.com/GovanifY/kh2) | The PS2 KH2 Final Mix decompilation: a reference for class and method names and program flow | MIT |
| [kh2-combat-kit](https://github.com/steferro78-HIV/kh2-combat-kit)<br>by steferro78 | A cross-check of the combat rules for the variable-height jump and the Square-button moves (T105); no data was copied either | MIT |
| MapStudio, EgsTools and msetDoc<br>by kenjiuno | References for file layouts and naming rules | Public documentation and rules |
| DirectXTex<br>by Microsoft | A private reference for checking pixel formats; nothing from it is in this repository or the distributed program | MIT |

## Rust libraries

The program is built on many Rust crates, including Bevy, wgpu, image, png, flate2, lewton, fontdue, serde and sha2. Each one keeps its own licence, mostly MIT or Apache-2.0.

The complete list, with versions and licence labels, is in [docs/release/dependency-inventory.csv](docs/release/dependency-inventory.csv). The labels there are metadata, not full licence texts. Release packaging still needs the full licence texts for every dependency.
