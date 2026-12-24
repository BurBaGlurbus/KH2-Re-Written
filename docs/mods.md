<h1 align="center">Mods</h1>

<p align="center">
  <b>Install a mod, make one, or bring one over from OpenKH.</b>
</p>

<p align="center">
  <a href="../README.md">README</a> ·
  <b>Mods</b> ·
  <a href="modding/README.md">Modding</a> ·
  <a href="modding/tutorial.md">Tutorial</a> ·
  <a href="modding/cookbook.md">Cookbook</a> ·
  <a href="modding/api-reference.md">API reference</a> ·
  <a href="modding/testing.md">Testing</a> ·
  <a href="modding/publishing.md">Publishing</a> ·
  <a href="modding/MOD-TERMS.md">Terms</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [Install a mod](#install-a-mod)
- [Make a mod](#make-a-mod)
- [OpenKH mods](#openkh-mods)
- [PC patches (`.kh2pcpatch`)](#pc-patches-kh2pcpatch)
- [What the first launch makes](#what-the-first-launch-makes)
- [For developers](#for-developers)

</details>

A mod is one file ending in `.kh2mod`. Drop it into the game's `mods` folder and it is installed: there is nothing to unpack. The title screen's **MODS** row lists every mod with its logo, name and description, and turns each one on or off.

Mods are an addition of the rewrite; the original game has none. There are three ways to make one (Mythril Studio, files, and code mods): [modding/README.md](modding/README.md) compares them.

## Install a mod

1. Download the mod's `.kh2mod` file.
2. Put it in the `mods` folder. The quickest way to find the folder: start the game, choose **MODS** on the title screen, then **Open mods folder**.
3. Go back to the Mods screen. The mod is in the list already; there is no need to restart to see it.
4. A new mod is **On** unless its author made it start off. Press Enter (or the confirm button) on a mod to switch it On or Off.
5. Leave the screen with Esc. If you changed anything, the game asks to restart; say **Yes** and the change is in. Or say **No** and press **Shift+R**: most changes go in at once (see [Reloading mods](#reloading-mods-shiftr)).

To remove a mod, turn it Off, or delete its file.

A mod that came as a `.zip` works the same way, without renaming it. Only `.7z` and `.rar` files have to be unpacked first.

Mods made for OpenKH's Mods Manager go in the same folder; see [OpenKH mods](#openkh-mods). So do `.kh2pcpatch` patches made with KHPCPatchManager; see [PC patches](#pc-patches-kh2pcpatch).

### Where the mods folder is

The game makes the folder the first time it is opened, with a short note in it.

| How you run the game | The mods folder |
| --- | --- |
| A built game (`KH2RW Launcher.exe` somewhere on its own) | `mods` beside the executable |
| Built from this repository | `mods` at the top of the checkout |
| Android | `Internal storage/KH2RW/mods` |

The Mods screen's **Open mods folder** row shows the folder's full path.

### If something is wrong

- A row with **!** is something the game could not use as a mod. Select it to read why: the file is not a readable archive, there is no `mod.json` in it, or the `mod.json` has a mistake (the line is given). The rest of your mods are not affected.
- Orange lines under a mod's description are warnings: its logo could not be shown, a file of it matches nothing in the game, another mod replaces the same file, or a mod it needs is not installed, is turned off or is too old. The mod still loads.
- When a mod's file cannot be used, the game goes on with its own file where it can, and its log says which mod file was skipped ("Mod file skipped (the game's own is used): ...").
- If the game stops with "The game could not go on" and names your mods, one of them has a file the game cannot read and could not stand in for. Turn mods off on the Mods screen, or move them out of the mods folder, until you find which.

### Reloading mods (Shift+R)

Press **Shift+R** anywhere in the game (the title, the world map, the field) to read the mods folder again. A notice at the bottom of the screen says what happened, and the game's log lists each mod.

Applied at once:

- A mod's replacement files and changes to the game's files (its `files` folder, an OpenKH mod's assets, a `.kh2pcpatch`, the Creator Kit's maps, text and table recipes), changed, added or removed. In the field the room is entered again (at its first entrance) so it reads them. What the game read once and keeps, such as Sora's and the party's models, the HUD and the menus, shows the change after you leave for the world map or the title, or after a restart.
- Mods turned On or Off on the Mods screen, mods dropped into the folder and mods taken out, for those same parts.
- Code mods: when a `mod.wasm`, a code mod's `mod.json` or a file in its `assets` folder changed, or one was turned on or off, the running code mods stop and every enabled one starts again with its new code, settings and assets.

Waits for a restart (the notice says "Restart the game to load: ..." and why):

- What a mod creates with the Creator Kit that the game builds as it starts: new attacks, spells, items and abilities, enemies, item models and made cutscenes. Until then the game keeps what it built.
- A code mod whose files (`needs`) the game has not asked for yet: the game asks as it starts.

A mod whose `mod.json` cannot be read any more (a typo while you edit it) is kept as it was and named on the notice. Shift+R does nothing while the debug menu's search line takes letters or Game Settings is open, and asks you to wait while the game loads.

### Is it safe?

Most mods are data only: pictures, models, sounds, text and tables.

A **code mod** also carries a program (`mod.wasm`, WebAssembly; see [modding/](modding/README.md)). The game runs it in a sandbox: it can read the controller and keyboard, Sora's state, the camera, the room's walls and floors, the room's enemies and the game's events; it can lock and move Sora, pose him, take the camera, draw on the screen, hide the game's HUD and play its own sounds, but only the groups its Mods screen entry lists.

It can keep files in its own cache folder (512 MB unless it asks for more, up to 8 GB), and read files you chose for it on the Mods screen, read-only. It cannot read or write any other file, use the network, start a program, or see the clock. A code mod that crashes, takes too long or uses too much memory is turned off for that session and the game goes on.

The game cannot judge whether a mod's own game play is to your taste or tell whether it was sold: use mods from people you trust, and read the [terms](modding/MOD-TERMS.md) code mods are made under.

Nothing else in a mod is ever run: a DLL or a Lua script in a mod does nothing here.

> [!NOTE]
> Your installed copy of Kingdom Hearts is never changed. The game reads a mod's files in place of its own while the mod is On, and reads its own again once it is Off. Saves and settings are not touched.

## Make a mod

You build a mod as a plain folder, try it, then export it as a `.kh2mod` to share.

1. Copy [`docs/mod-template`](mod-template/) into the `mods` folder and rename the copy. A folder with a `mod.json` in it is a mod already, and the game lists it.
2. Edit `mod.json`, replace `logo.png`, and put your replacement files in `files`. New pictures, sounds and other files of your own go in `assets`.
3. Open **MODS** on the title screen. Anything wrong with the mod is written there in orange.
4. When it works, select it on the Mods screen and press **Insert** (Start on a gamepad). The game writes `<folder name>.kh2mod` into the mods folder's `exported` folder and opens that folder. That file is what you give to players.

```
my-mod/
  mod.json        what the Mods screen shows
  logo.png        the mod's picture
  files/          the replacement files (each at the game's own path)
  assets/         the mod's own new files, in a subfolder for each kind
    images/       pictures
    sounds/       sounds
    models/       models
    fonts/        fonts
    data/         anything else
```

Only `mod.json` has to be there. A mod made in Mythril Studio also has a `create` folder (its recipes), and a code mod a `mod.wasm`.

Nothing in `exported` is loaded, so your folder and its export never count as two mods.

### A .kh2mod is a ZIP file

`.kh2mod` is an ordinary ZIP archive under another name, with `mod.json` at its top. You can make one without the game: zip the mod's folder (in Windows, right-click it and choose "Compress to ZIP file") and rename the result from `.zip` to `.kh2mod`. Zipping the folder itself or only what is in it both work.

To look inside one, rename it to `.zip` and open it.

Password-protected archives cannot be read, and neither can archives packed with a method other than Deflate or Store (the usual ones).

### mod.json

```json
{
  "format_version": 1,
  "name": "My Mod",
  "author": "Your name",
  "version": "1.0",
  "description": "One or two sentences on what this mod changes.",
  "logo": "logo.png",
  "enabled_by_default": true
}
```

| Field | Needed | What it is |
| --- | --- | --- |
| `format_version` | no | The mod format the file is written in; this game writes and reads `1`. Left out, the mod is format 1. A mod in a newer format than the game reads is refused with a message saying a newer game is needed ([compatibility](modding/compatibility.md)). |
| `name` | recommended | Shown in the list (up to 48 characters). Without it the mod's file name is shown, with a warning. |
| `author` | no | Shown as "By ...". |
| `version` | no | Shown as "Version ...". Text or a number. |
| `description` | no | Up to 600 characters. `\n` starts a new line. |
| `logo` | no | A PNG inside the mod. Left out, `logo.png` is used when it is there. |
| `enabled_by_default` | no | `false` makes the mod start Off until the player turns it on. Default `true`. |
| `dependencies` | no | The other mods this one needs: see [Mods that need other mods](#mods-that-need-other-mods). |

Anything else in the file is ignored, so a later version of the game can add fields without breaking your mod. How the formats are versioned, and what the game keeps working: [modding/compatibility.md](modding/compatibility.md).

The logo is a PNG of any shape, at most 8 MB and 8192 pixels a side; it is shown in a square box, scaled to fit. 256 x 256 is plenty.

### files

A mod replaces files the game has, and can add files it does not have. Put each file in `files` at the path the game uses for it:

```
files/obj/P_EX100.mdlx        replaces obj/P_EX100.mdlx
files/msg/us/sys.bar          replaces msg/us/sys.bar
files/obj/MY_NEW_MODEL.mdlx   a new file, read when something points at it
```

A new file is read like any other when something asks for it by that path: a table the mod changes (an object entry naming a new model), or another file of the mod.

The PC version draws its HD pictures over a file's original ones. Those pictures are stored with the file, each under a name of its own. To replace one, put it under `remastered`, then the file's path, then the picture's name:

```
files/remastered/menu/us/title.2ld/US_title_2ld8.png
```

A replacement must be the same kind of file as the one it replaces (a `.mdlx` for a `.mdlx`, a PNG for a PNG picture, a DDS for a DDS).

When a mod changes a file itself (a model with its own textures, say) and brings HD pictures for it, the pictures are matched to the new file the way the PC mod tools match them when they patch the original game: the changed file is scanned for its pictures, and the mod's HD pictures fill those places in order (`-0.dds`, `-1.dds`, ... for a file's first, second, ... picture). A mod made for OpenKH's Mods Manager or KHPCPatchManager already follows this. A file's sounds stored the same way (`remastered/<file>/se/...`) are matched by name.

To replace a game file the path must match the game's exactly, capitals included (`obj/P_EX100.mdlx`, not `obj/p_ex100.mdlx`). The Mods screen notes when a file matches nothing in the game, and names one such file: either it is a new file, or its name is misspelt.

To list a file's HD picture names, from a checkout of this repository:

```powershell
cargo run -p data --release --example replacement_names --locked -- "<game folder>" "<source manifest>" menu/us/title.2ld
```

### assets

`files` is for files that take the place of the game's, at the game's own paths. Everything new that a mod brings goes in `assets`, at the top of the mod beside `mod.json`, sorted into subfolders by kind:

```
assets/images/icon.png
assets/sounds/jump.ogg
assets/models/sword.glb
assets/fonts/title.ttf
assets/data/levels.json
```

The subfolder names are a habit, not a rule the game enforces: it lists every file under `assets`, up to 16 folders deep. A file named `README` (with any ending, such as `README.md`) and anything whose name starts with a dot is left out.

Who reads them:

- A code mod reads its own assets, and makes textures and sounds of them (host API 1.13), and models, fonts and music (1.14), through the host API: see [the API reference](modding/api-reference.md#the-mods-own-files-assets-no-permission--113). It can read nothing else of the mod and nothing outside it.
- `mod.json` and the `create` recipes name a file of the mod by its path from the mod's top, so a recipe's model is `"file": "assets/models/sword.glb"` and a logo kept there is `"logo": "assets/images/logo.png"`.

Nothing in `assets` replaces a game file, so the game shows no "matches nothing" note for it. Mods made before the folder existed keep working as they are: a file a recipe names at another path (`models/sword.glb`) is still found there.

### What a mod can and cannot change

A mod can replace any file in Kingdom Hearts II's packages (`kh2_first` to `kh2_sixth`), any HD picture stored with one, and add new files: models, textures, maps, menus, sounds, music, text and the game's tables.

A mod cannot:

- remove a file;
- change the game's code, or run a script or program (a mod's DLL or Lua script does nothing here; see [Lua mods do not work here](#lua-mods-do-not-work-here)). A code mod's WebAssembly program is the one exception, and only through the game's host API: see [modding/](modding/README.md);
- replace the pre-rendered movies, which are not in the packages;
- touch the other games of the collection, your saves or your settings.

Replacing a file's original pictures alone usually shows no change, because the HD pictures are drawn over them. Replace the HD pictures under `remastered` as well.

### When two mods replace the same file

Mods are listed in file-name order, and the one higher in the list keeps the file. The mod that lost it says so on the Mods screen, with the winner's name and how many files. Rename a mod's file to change the order; the game then treats it as a new mod, so it goes back to its default On or Off.

There is one exception: a mod that [needs another mod](#mods-that-need-other-mods) is listed after it, and keeps the file over it.

### Mods that need other mods

A mod that builds on another (a patch for it, an add-on) names it in `mod.json`:

```json
{
  "name": "Camera Patch",
  "dependencies": [
    "better-camera",
    { "id": "HUD Pack", "version": "1.2" }
  ]
}
```

Each entry is the other mod's name as text, or `{ "id": ..., "version": ... }` where `version` is the lowest version of the other mod that will do (left out: any).

- **Which mod is meant.** The other mod's file or folder name in the mods folder, with or without its ending (`better-camera`, `better-camera.kh2mod`, also `.zip` and `.kh2pcpatch`), or the name its own `mod.json` gives it (`HUD Pack`). Capitals do not count. A file or folder name is looked for first, then a mod's name.
- **Versions.** The other mod's `version` is compared with the one asked for by the numbers each starts with, part by part: `1.10` is later than `1.9`, `1.2` is the same as `1.2.0`, and a `v` in front or words after the numbers (`1.2-beta`) do not count. Write the version as text: as a bare number, `1.10` is read as `1.1`.
- **The order.** The mod is put after every mod it needs, in the Mods screen's list and wherever mods are taken in turn: a code mod starts and ticks after the ones it needs, and a mod's replacement files and edits stand over those of the mods it needs. Only a mod that needs one further down the list is moved, to just below it; every other mod stays in file-name order.
- **What the Mods screen says.** The mod's details list what it needs, and an orange line names each one that is missing:
  - `Needs "Better Camera", which is not installed.`
  - `Needs "Better Camera", which is turned off.`
  - `Needs "Better Camera" 1.2 or later; 1.0 is installed.`
  - `Needs "Better Camera" 1.2 or later; the one installed has no version number to compare.`
  - `Needs "better-camera.kh2mod", which is in the mods folder but cannot be read.`
- **What the game does not do.** It downloads nothing, and it turns no mod on or off for another: a mod whose needs are not met still loads, as it did before, with the line above. Install and turn on the mods it names yourself.

A mistake in `dependencies` never stops the mod from loading: an entry that is neither form is left out with a warning, and so is a version that is not a number. Mods that need each other in a circle (A needs B, B needs A) keep their file-name order, and each says so.

### Limits

Up to 200 mods are read from the mods folder, and 20,000 files or 16 folders deep in one mod. A replacement larger than the game allows for that kind of file (32 MB for most, 160 MB for an HD picture) is skipped, and the game's own file is used. An export holds files of up to 1 GB each and 4 GB in all.

### Sharing

Share only what you made. This repository holds no game files and takes none: do not open a pull request that adds a mod containing files taken from the game.

## OpenKH mods

A mod made for [OpenKH](https://github.com/OpenKH/OpenKh)'s Mods Manager (a folder or ZIP with a `mod.yml` in it) is installed the same way as a `.kh2mod`: drop it in the mods folder. The ZIP that GitHub's "Download ZIP" gives works as it is, and so does the mod's folder. It is listed with its title, author, description and `icon.png`, marked "OpenKH mod", and turned on and off like any other.

Almost everything an OpenKH mod can do for Kingdom Hearts II is applied. The Mods screen says, for each mod, how many of its changes were left out and why.

| In `mod.yml` | Here |
| --- | --- |
| `method: copy` (a whole file, or an HD picture named `remastered/...`) | Applied |
| `method: binarc` with parts of any method below, found by name and type or by `index`, also a BAR inside a BAR | Applied |
| `multi` (the same change under more names) | Applied |
| `method: kh2msg` (texts replaced or added in a message file) | Applied, for the International text encoding |
| `method: listpatch`, every list type OpenKH has: `trsr`, `item`, `fmlv`, `lvup`, `bons`, `atkp`, `plrp`, `cmd`, `enmp`, `sklt`, `przt`, `magc`, `btlv`, `vtbl`, `limt`, `went`, `sstm`, `prty`, `fmab`, `lvpm`, `objentry`, `slct`, `localset`, `jigsaw`, `shop`, `arif`, `place`, `soundinfo`, `libretto`, `memt` | Applied, each merged by OpenKH's own rule |
| `method: synthpatch` (`recipe`, `condition`, `level` in `mixdata.bar`) | Applied |
| `method: spawnpoint` (an area's spawn set from YAML) | Applied |
| `method: areadatascript` (an area's script programs from OpenKH's text; the programs it names are replaced or added, the rest kept) | Applied |
| `method: bdscript` (an enemy or area AI script from OpenKH's assembly text) | Applied |
| `method: imgd`, `imgz`, `fac` (PS2 pictures from PNG files: 4- or 8-bit palette, or 8-bit RGBA; `isSwizzled` honoured) | Applied |
| `type: internal` (one of the game's own files in another's place, or one of its own HD pictures named `remastered/<file>/<picture>`) | Applied |
| A method OpenKH does not know | Treated as `copy`, as OpenKH does |
| `platform: ps2`, or a `game` other than `kh2` | Skipped, as OpenKH skips them on PC |
| `bbsarc`, `kh1ardresource` (methods for other games) | Left out |
| `kh2msg` with `language: jp`, `je` or `tr` | Left out where a file would have to be written in them (the Japanese and Turkish encodings are not written); changes to files this install does not have are passed over, as in OpenKH |
| Names under `raw/` (a file's whole record as the package stores it, HD pictures and all) | Applied: the record stands for the file and all its HD pictures, over any other mod's change to that file, as OpenKH's patcher writes it into the package unchanged |
| `required: true` | Applied: the change is made only when the game has the file. For a file this install lacks it is left out, as OpenKH leaves it out, and the Mods screen says which |
| `scripts/` (Lua) and `dlls/` | Never run, and never will be: see below. A mod with nothing else is marked **Lua** in the list |
| `collectionOptional` parts | Off until you turn them on, as in OpenKH: select the mod and press Right to list its optional parts, then Enter to turn each On or Off (Left or Esc goes back). The choice is kept in `mods.json` |
| `dependencies` | Looked for in the mods folder and never fetched: each names a repository (`author/repo`), and a mod whose file or folder is named `repo` (or `repo-main`, `repo-master`, as GitHub names a download) is taken to be it. The mod is then put after it, as for [`mod.json`'s own](#mods-that-need-other-mods), and the Mods screen says when it is turned off. One that is not found under that name is named on the Mods screen; if you have it under another name, the line can be ignored |

So a mod that swaps files (models, textures, sounds, whole archives or entries inside them), changes text, edits any of the game's tables (treasures, items, levels, bonuses, attacks, commands, shops, party and enemy stats, movement, rooms' music and more), places enemies, rewrites room or AI scripts, or replaces pictures works in full. Where OpenKH's own behaviour is odd (a float where it wants a whole number is refused, a palette's alpha is halved but a 32-bit picture's is not), the same thing happens here, so a mod comes out as OpenKH would build it.

### Lua mods do not work here

Many OpenKH mods are Lua scripts in `scripts/` (often with a DLL such as LuaBackend). The Mods screen marks a mod that is nothing but Lua scripts or DLLs with **Lua** in place of On or Off, and says "Lua only, does nothing in Re:Written" beside it; a mod with files as well says how many of its changes are Lua.

They do not change the game's files: while the original game runs, they read and write its memory at addresses inside the original `KINGDOM HEARTS II FINAL MIX.exe`. This game is a different program with its own memory, so those addresses mean nothing here, and a script cannot be made to work by translating it.

Nothing in a mod is ever run by this game, for safety as well. A mod that is only Lua does nothing; a mod with both files and Lua gets its files applied and says on the Mods screen that its scripts were left out. If you want a Lua mod's effect, it has to be made again as a change to the game's files (a `listpatch`, a script, a `.kh2mod`), as a [code mod](modding/README.md), or asked for as a feature of this game.

Message ids are the ones in the game's files, as OpenKH's tools show them (`0x432e`, not `0xc32e`).

The reading follows OpenKH's own patcher at a fixed commit (see `source/main/src/mods/openkh.rs`). `mod.yml` is read by a small YAML reader written for it: the usual block layout, quoted text (also over several lines), `|` and `>` text, comments and one-line `[ ]` and `{ }` are understood; anchors and tags are refused with the line number.

### Mods as they are published

This reading was run against 260 public OpenKH mods for Kingdom Hearts II, downloaded from GitHub as players download them (task T750). Every file, change and HD picture of all 260 reads, and the game was run with 25 of them on at a time. What that took is now how any mod is read:

- HD pictures may be PNG or any common DDS: uncompressed, DXT1, DXT3 or DXT5, with or without smaller levels, of any size up to 160 MB.
- Models, animation sets and effects made with modding tools are read where they differ from the game's own (a blanked shadow model, spare entries, padding, hand-edited animation tables, trigger lists cut short, 16-colour effect textures).
- A file a mod leaves incomplete does not stop the game: a missing animation is stood in for by the set's first, a menu picture of an odd size is resampled, and when two mods each bring half of a pair (one the model, one its animations) the model is posed with what fits.
- A mod's file the game cannot load at all (a model, its textures, an animation set, effects, a HUD file, a sound bank) is set aside for that load and the game's own file is used. The log names each one.
- A picture with no HD copy is drawn from the mod's own pixels: a HUD sheet, a face, a menu or an item picture made for the PS2 game shows as its author made it, at its original size. On a model, an HD picture that cannot be decoded leaves that one texture on the model's own pixels.
- A new file a mod adds (a model, weapon, effect or menu under a name the game does not have) is found by every part of the game that loads files, once something points at it.
- Changes for files this install does not have (another region's text or voices) are passed over without a warning, as OpenKH passes them over.

A mod that reads can still look wrong if it was made for the PS2 game and never finished for PC; that is the mod's state in the original game too.

A mod with both a `mod.json` and a `mod.yml` is read by its `mod.json`.

## PC patches (`.kh2pcpatch`)

A `.kh2pcpatch` made with KHPCPatchManager (often shared on Nexus Mods for the PC release) is installed the same way: drop the file in the mods folder as it is. It is read in place, never unpacked, and listed by its file name.

Inside, a patch has a folder for each of the game's packages it changes (`kh2_first`, `kh2_second`, ...). Its `original/<game path>` files replace those files, and its `remastered/<game path>/<picture name>` files replace HD pictures, exactly as a `.kh2mod`'s `files/` does. Files for another game of the collection (`kh1_...`, `bbs_...` and so on) are left out, and the Mods screen says how many. A file the patch names that this game does not have (some patches carry spare copies under other paths) is listed as matching nothing.

## What the first launch makes

The first time the launcher is opened it makes what the game keeps, where it is missing. Nothing that already exists is changed.

| Made | Where | What it is |
| --- | --- | --- |
| `mods` with a `README.txt` | see the table above | Where mods go |
| `mods.json` | the data folder | Which mods are on |
| `launcher.json` | the data folder | The launcher's settings: the game folder, preloading, touch controls |
| `saves` | the data folder | Your save files |

The data folder is `%LOCALAPPDATA%\KH2FinalRewrite` on Windows, `~/.local/share/KH2FinalRewrite` on Linux and `Internal storage/KH2RW/KH2FinalRewrite` on Android (a build run from its checkout uses the checkout's `.local/test-room`).

The game's own settings file, `kh2fm-settings.json`, is written a moment later, when you answer the keyboard layout question the title asks on a first run. It is not made ahead, because a missing file is how the title knows to ask.

## For developers

- The code is `source/main/src/mods.rs` (reading the folder and `.kh2mod` files, `mods.json`, the export, applying at start), `source/main/src/mods/openkh.rs` (OpenKH's `mod.yml`), `source/main/src/mods/pcpatch.rs` (`.kh2pcpatch`), `source/main/src/mods/screen.rs` (the screen), `source/data/src/mod_files.rs` (the table the package readers ask, and edits inside BAR files), `source/data/src/zip_archive.rs` (the ZIP reader and writer), `source/data/src/yaml_subset.rs`, and the writers for OpenKH's methods: `source/data/src/message_write.rs` (`kh2msg`), `game_lists.rs` (`listpatch`, `synthpatch`, `spawnpoint`), `area_script_write.rs` (`areadatascript`), `bdscript_write.rs` (`bdscript`) and `imgd_write.rs` (`imgd`, `imgz`, `fac`). The `list_roundtrip`, `area_script_roundtrip`, `bdscript_roundtrip` and `imgd_roundtrip` examples check them on the installed files.
- `source/data/src/hd_asset_scan.rs` is the mod tools' scan of a file for its pictures (`hd_scan_check` compares it with the offsets the installed packages store), and `mod_files::patched_pictures` the HD picture list a patched package would hold.
- To check a whole mods folder without playing: `cargo run -p main --release --example mod_check --locked -- "<game folder>" "<source manifest>" "<mods folder>"`. Every file a mod replaces, adds or changes and every HD picture goes through the package hooks and the game's own readers; a reader that takes the installed file but refuses the mod's is listed, grouped by cause, so one line stands for every mod with the same trouble. Run it on any batch of mods before fixing anything by hand. Its summary also counts the notes the Mods screen would show and how many mods have each kind of gap. After the readers it loads each file as the game does (a model with its textures and HD pictures bound, each motion of a set posed on the model beside it, an object's effects, face and sounds, HUD and menu sheets, sound banks), and counts a load the game's own file passes and the mod's fails, or passes only with the game's file standing in, as a gap. It still cannot see what only a room shows: for that, run a room with the mods on (`KH2RW_MODS_DIR`), in groups of mods that do not touch the same files so each mod's own files are the ones loaded.
- A file a mod adds is a record of the first package index, after the index's own (`ProbeSource::open_index`; `open_index_installed` gives the index as installed). `mod_files::is_added` tells the readers to take its bytes and pictures from the mod, so a loader that goes by index, ordinal and name needs nothing special for it.
- `mod_files::take_left_out` gives every mod file or change left out since the last call (unreadable, a change that could not be made, the game's own standing in).
- `mod_files::or_installed` wraps a reader of one file: when it fails and a mod changes that file, the read is made again with every mod set aside. Use it where a screen would otherwise refuse to load over one mod file.
- The mods' order is made in one place, `mods::scan`: file-name order, then `source/main/src/mods/dependencies.rs` puts each mod after the mods it needs (`order`). Everything that takes the mods in turn uses that list (the screen, the code mods' starts, what the mods create, Shift+R). `replacement_files` alone turns it round for a mod and the mods it needs (`dependencies::apply_order`), so the mod's files and edits stand over theirs. The same file reads `dependencies`, finds the mod each entry means and writes the screen's lines; its two tests use made-up mods in a temporary folder.
- A `.kh2mod` is never unpacked to disk. Its directory is read when the mods folder is scanned, and each file is read out of it (and its CRC-32 checked) when the game asks for the file it replaces.
- Which mods are on is kept in `mods.json` beside the launcher's settings (`launcher.json`), by the mod's file or folder name. An OpenKH mod's optional parts that are on are kept there too, under `options` (mod name -> the parts' asset names); a `mods.json` without it reads as before, every part off.
- An OpenKH `raw/` file is a whole stored package record (`data::mod_files::Change::Record`, decoded by `mod_files::decode_record` as the installed records are). `required: true` paths are kept out of the files the mods add (`ModFiles::require_installed`).
- KH1's PC remaster keeps an index into a table of PS2 texture sizes in the top byte of each HD picture's original offset (OpenKH commit a6b382d). Kingdom Hearts II's does not: across the installed packages that byte is only 0x00, 0x20, 0x40 or 0x60 and does not follow the HD picture's scale (`hd_scale_bits` example), and the game keys a picture by the offset's low 24 bits (`model_texture_routing`). Nothing of that fix applies here.
- The enabled mods are applied once, as the process starts, before any part reads a file. Parts keep what they decoded, which is why a change asks for a restart.
- Shift+R (`source/main/src/mods/hot_reload.rs`) compares digests of each mod (its file-table part, what is built at start, its code) as the game started, as applied now and as read again (`hot_reload::plan`, tested with synthetic digests), builds the file table again without `active_files`'s start-only work (`replacement_files`, the start's creations and made-room edits kept), restarts the code mods (`code::restart`, `code_mods::Runtime::end`) and warps the field to its room's entrance 0 (`hot_reload::field_room`).
- Every session still binds and verifies the installed source as before; a mod never changes what is checked.
- Unattended runs (`--autoplay...`, tours, the chain test) load no mods, so captures and comparisons stay on the installed files. `KH2RW_MODS_DIR=<folder>` names another mods folder, lets an unattended run load it, and keeps that run's `mods.json` in that folder.
- Scripted checks of the screen: `title ... --autoplay-settings <dir>` with `KH2RW_TITLE_PRESSES=700:down,760:decide` (the title's rows), `KH2RW_MODS_SCREEN=<tick>:<up|down|decide|back|insert|left|right>,...` and `KH2RW_TITLE_CAPTURES=<ticks>`.
- Code mods: `source/code_mods` (the Wasmtime sandbox, host API v1, limits; no engine in it, `cargo test -p code_mods`), `source/main/src/mods/code.rs` (reading `mod.json`'s code fields, starting the mods), `source/main/src/test_room/mod_hooks.rs` (the field's snapshot and the requests applied). Design and docs: `docs/modding/`; SDK, template and examples: `modding/`.
