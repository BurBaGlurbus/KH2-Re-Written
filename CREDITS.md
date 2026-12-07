# Credits

KH2FinalRewrite is an unofficial fan project. Kingdom Hearts is a trademark of Square Enix and Disney. This repository contains no game files, textures, models, sounds or saves. The program reads them from the user's own copy of the game.

The project's own code and documents are Apache-2.0 (see [LICENSE](LICENSE)). The legal notices and pinned source details are in [NOTICE](NOTICE). This file is the readable summary.

## Projects whose code or formats we follow

| Project | Licence | How we use it |
|---|---|---|
| [OpenKH](https://git.openkh.dev/) (Open Kingdom Hearts Research and Development) | Apache-2.0 | Adapted into our package, model, message, motion and font readers. Pinned at commit `7a3b945c538d32c6a285128c98aefba093f52ceb`. Changes are listed in NOTICE. |
| [OpenKH documentation](https://openkh.dev/) | Apache-2.0 | The debug menu's and the logs' name lists (`source/data/src/openkh_*.tsv`): objects from docs/kh2/dictionary/obj.md at commit `2b068db7aa7d2ab9c8e0245ceabd8be524a9b57a` (unchanged at `2fc6c2c4a9783a7ab0124e2a82cd71fcbae4404b`), and enemies, commands, GET BONUS events and item icons from enemy.md, commands.md, events.md and icons.md at commit `2fc6c2c4a9783a7ab0124e2a82cd71fcbae4404b`; its page layout (the E3 2014 demo debug menu page) and its list of unused models (the unused content page). No game data is included. |
| [kh2-combat-kit](https://github.com/steferro78-HIV/kh2-combat-kit) by steferro78 | MIT | Reviewed for the combat rules. We used it only as a cross-check for the variable-height jump and the Square-button moves (T105). No code or data was copied. |
| .NET runtime | MIT | Math ordering for the bind and coordinate profiles (NOTICE; licence text in `docs/release/dotnet-runtime-LICENSE.txt`). |
| bevy_mikktspace | Zlib, and MIT or Apache-2.0 | Tangent generation for native mesh inspection (licence texts in `docs/release/`). |
| zlib-rs | Zlib | Pulled in through the image codec feature (licence text in `docs/release/zlib-rs-LICENSE.txt`). |
| DirectXTex (Microsoft) | MIT | Used only as a private reference for checking pixel formats. Nothing from it is in this repository or the distributed program. |
| MapStudio, EgsTools, msetDoc (kenjiuno) | Public documentation and rules | Used as references for file layouts and naming rules. No code copied. |
| [zcroker/kh2](https://github.com/zcroker/kh2), built on [GovanifY/kh2](https://github.com/GovanifY/kh2) | MIT | The PS2 KH2 Final Mix decompilation, used as a research reference for class and method names and program flow. No code copied. |

## Rust libraries

The program is built on many Rust crates, including Bevy, wgpu, image, png, flate2, lewton, fontdue, serde and sha2. Each one keeps its own licence, mostly MIT or Apache-2.0. The complete list, with versions and licence labels, is in [docs/release/dependency-inventory.csv](docs/release/dependency-inventory.csv). The labels there are metadata, not full licence texts. Release packaging still needs the full licence texts for every dependency.
