<h1 align="center">Your first code mod</h1>

<p align="center">
  <b>From nothing installed to a .kh2mod you can give to players, in about 20 minutes.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <a href="README.md">Modding</a> ·
  <b>Tutorial</b> ·
  <a href="cookbook.md">Cookbook</a> ·
  <a href="api-reference.md">API reference</a> ·
  <a href="testing.md">Testing</a> ·
  <a href="publishing.md">Publishing</a> ·
  <a href="MOD-TERMS.md">Terms</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [1. Install Rust and the WebAssembly target](#1-install-rust-and-the-webassembly-target)
- [2. Get the modding kit](#2-get-the-modding-kit)
- [3. Make your mod from the template](#3-make-your-mod-from-the-template)
- [4. Build and pack](#4-build-and-pack)
- [5. Try it in the game](#5-try-it-in-the-game)
- [6. Change it](#6-change-it)
- [7. Give it a logo, and publish](#7-give-it-a-logo-and-publish)
- [A file the player supplies (`needs`)](#a-file-the-player-supplies-needs)

</details>

From nothing installed to a `.kh2mod` you can give to players. About 20 minutes. The
commands are for Windows PowerShell; Linux and macOS steps are noted.

> [!IMPORTANT]
> Before you publish anything, read the [terms](MOD-TERMS.md): code mods are open source
> and free, always.

## 1. Install Rust and the WebAssembly target

1. Install Rust from <https://rustup.rs> (on Windows, `rustup-init.exe`; accept the
   defaults, including the Visual Studio build tools it asks for).
2. Open a new PowerShell window and check:

   ```powershell
   cargo --version
   ```

3. You do not have to add the WebAssembly target yourself: the `modding` folder's
   `rust-toolchain.toml` names Rust 1.99.0 with `wasm32-unknown-unknown`, and `cargo`
   installs both the first time you build there.

## 2. Get the modding kit

The kit is the `modding` folder of the game's repository: the SDK (`sdk`), the template
(`template/code-mod`) and the examples. Copy the whole folder somewhere of your own, for
example `Documents\kh2-modding`.

```
modding/
  Cargo.toml            the kit's workspace (lists every mod in it)
  rust-toolchain.toml   Rust 1.99.0 + wasm32-unknown-unknown
  .cargo/config.toml    builds for WebAssembly by default
  pack.ps1, pack.sh     build + pack a mod into a .kh2mod
  sdk/                  the kh2mod crate
  template/code-mod/    a mod to start from
  examples/             hud-counter, stamina, api-tour
```

## 3. Make your mod from the template

```powershell
cd $HOME\Documents\kh2-modding
mkdir mods
Copy-Item -Recurse template\code-mod mods\my-mod
```

Then:

1. In `mods\my-mod\Cargo.toml`, set `name = "my-mod"` (letters, digits and `-`).
2. In the kit's `Cargo.toml`, add your mod to the members:

   ```toml
   members = ["sdk", "template/code-mod", "examples/*", "mods/my-mod"]
   ```

3. In `mods\my-mod\mod.json`, set your mod's `name`, `author`, `description`,
   `license` (an SPDX id, e.g. `MIT`) and `source` (where you will publish the code).
   Leave `"api": 1` for now: the template uses only what host API 1.0 had. Section 6 says
   when to raise it.

The template's `src\lib.rs` is a complete mod: it shows Sora's HP while F7 is held.

## 4. Build and pack

```powershell
.\pack.ps1 mods\my-mod
```

This builds `mods\my-mod` for WebAssembly in release mode and writes:

- `mods\my-mod\out\my-mod\` — a folder mod (mod.json, mod.wasm, your logo, and your
  `assets`, `files` and `create` folders when the mod has them),
- `mods\my-mod\out\my-mod.kh2mod` — the same packed for players.

On Linux or macOS: `./pack.sh mods/my-mod` (needs `zip`).

## 5. Try it in the game

Install it straight into the game's mods folder as a folder mod:

```powershell
.\pack.ps1 mods\my-mod -Install "<the game's mods folder>"
```

The game's **MODS** screen shows the folder's path under **Open mods folder** (a built
game: `mods` beside the launcher; Android: `Internal storage/KH2RW/mods`).

Start the game, open **MODS** on the title screen and check your mod:

- **On**, and "Runs from the next start" (or "Running" once the field has started).
- "It may read the keyboard and controller, read Sora's position, health and pose, draw
  on the screen ..." lists the `permissions` you gave it.
- Anything in orange is a problem; see [testing.md](testing.md).

Turn it on if it is off, leave the screen (the game offers to restart), start the game
and hold F7 in the field.

After each new build, press **Shift+R** in the game: it reads the mods folder again,
ends the running code mods (each gets its `stop`) and starts every enabled one again
from its new `mod.wasm` (and `mod.json`, settings included), so the mod's own state
starts over. A notice at the bottom says what was applied. A mod whose files (`needs`)
the game has not asked for yet still needs a restart; the notice says so.

## 6. Change it

Open `mods\my-mod\src\lib.rs`. A mod is one type that implements `Mod`:

```rust
use kh2mod::prelude::*;

struct MyMod {
    show: Binding,
}

impl Mod for MyMod {
    // Once, before the first tick.
    fn init() -> Result<Self, String> {
        let show = Binding::new("Show info", Some(Key::F7), Some(Button::Select))
            .ok_or("no binding left")?;
        Ok(MyMod { show })
    }

    // 60 times a second: on field ticks (menus over the field included)
    // with "api": 1; on every screen with "api": "1.3" or later.
    fn tick(&mut self) {
        if !Field::now().running() || !self.show.down() {
            return;
        }
        let text = format!("HP {} / {}", player::hp(), player::max_hp());
        hud::rect(40., 40., 260., 56., Color(0, 0, 0, 160));
        hud::text(56., 52., 28., Color::WHITE, &text);
    }
}

export_mod!(MyMod);
```

Things to know:

- **Draw every tick.** Each tick's HUD list replaces the last.
- **Permissions.** Each SDK module says which `mod.json` permission it needs. There are
  21: `input`, `player`, `control`, `camera`, `hud`, `sound`, `world`, `enemies`,
  `needs`, `cache`, `attack`, `models`, `settings`, `save`, `spawn`, `party`, `net`,
  `session`, `players`, `room` and `online` (what each allows:
  [code-mods-design.md](code-mods-design.md#permission-groups)). Logging, the tick
  count, the screen, events and item names need none.
  Use a function without listing its group and the game will not run the mod, and say
  which function and group. List only what the mod uses: the Mods screen shows players
  each group in words, and warns about `save` and `net`.
- **The API version.** `"api"` in `mod.json` is the host API version the mod needs: the
  minor version of the newest function it uses, as text. The
  [API reference](api-reference.md) marks everything added after 1.0 with its version
  ("1.3", "1.12"); a mod that calls `sound::voice` (1.12) writes `"api": "1.12"`. `1`
  means 1.0. Write too low a number and the mod still runs on a game that has its
  functions, but an older game refuses it only with "it uses the host function ..."
  where it would have said the mod is newer than the game, and the compatibility check
  warns ([compatibility.md](compatibility.md)).
- **Every screen.** With `"api": "1.3"` or later the mod is ticked on the title screen,
  the world map, in cutscenes and while loading too (`Screen::now()` says where); with
  `"api": 1` only on field ticks. Off the field Sora, the camera and the room answer
  nothing, so check `Screen::now().in_field()` or `Field::now().running()` first.
- **Time.** A tick has 16 ms by default. Heavy setup goes in `init` (60 s).
- **State** lives in your struct for the whole session, across areas, until the game
  closes or Shift+R starts the mods again.
- **Crashes** (a panic, an out-of-bounds access) turn the mod off for the session; the
  game goes on and the Mods screen says why. Panic messages go to the log.
- Units: positions in field units, Y up, Sora about 171 tall; yaw in radians, forward
  `(sin yaw, 0, cos yaw)`; HUD canvas 1280 × 720.

Ideas to try next, each in the [cookbook](cookbook.md): a meter that drains, a key that
toggles something, a camera of your own, freezing Sora in place, reading the room's
floor with a ray, a row of your own on the title screen, the party, packets between two
games on one network.

## 7. Give it a logo, and publish

- Put a `logo.png` (256 × 256 is plenty) beside `mod.json`; `pack.ps1` includes it.
- Pictures and sounds of your own go in `assets\images` and `assets\sounds` beside
  `mod.json` (the template has both folders); `pack.ps1` includes the whole `assets`
  folder. The [cookbook](cookbook.md) shows how to load them.
- Publish the source (a GitHub repository, say) under the license you named.
- Pack it and post the `.kh2mod` with a link to the source. See
  [publishing.md](publishing.md).

## A file the player supplies (`needs`)

A mod that reads a file the player owns (a disc image) lists it in `"needs"`. How it is
chosen:

1. A need with a `"find"` block is looked for in the player's Steam libraries; found, it
   is chosen without a question.
2. Otherwise the launcher asks for it as the game starts: **Locate** or **Skip** (turning
   such a mod on in the Mods screen offers a restart for this). Locate opens File
   Explorer's picker on Windows; on Linux and Android the launcher browses in its own
   window.
3. The launcher's Settings (hold Shift as the game starts) changes it later.
4. A mod with a title row whose file is still missing is asked for it when the row is
   chosen (Windows).

The Mods screen shows which file each need has. The full rules are in
[code-mods-design.md](code-mods-design.md#how-a-needed-file-is-chosen).

### Writing the path by hand

The choices are kept in `mods.json` in the game's data folder
(`~/.local/share/KH2FinalRewrite` on Linux, `Internal storage/KH2RW/KH2FinalRewrite` on
Android), and can be written there:

```json
{
  "enabled": { "my-mod": true },
  "needs": { "my-mod": { "disc": "/home/me/games/disc.iso" } }
}
```

`my-mod` is the mod's folder or file name in the mods folder; `disc` the need's id.
