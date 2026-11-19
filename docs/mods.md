# Mods

A mod is a folder you drop into the game's `mods` folder. The title screen's **MODS** row lists every mod with its logo, name and description, and turns each one on or off.

Mods are an addition of the rewrite; the original game has none.

## Install a mod

1. Download the mod. If it came as a `.zip`, unpack it. You should end up with one folder that has a `mod.json` in it.
2. Put that folder in the `mods` folder. The quickest way to find it: start the game, choose **MODS** on the title screen, then **Open mods folder**.
3. Go back to the Mods screen. The mod is in the list already; there is no need to restart to see it.
4. A new mod is **On** unless its author made it start off. Press Enter (or the confirm button) on a mod to switch it On or Off.
5. Leave the screen with Esc. If you changed anything, the game asks to restart; say **Yes** and the change is in.

To remove a mod, turn it Off, or delete its folder.

### Where the mods folder is

| How you run the game | The mods folder |
| --- | --- |
| A built game (`KH2RW Launcher.exe` somewhere on its own) | `mods` beside the executable |
| Built from this repository | `mods` at the top of the checkout |
| Android | `Internal storage/KH2RW/mods` |

The Mods screen makes the folder if it is missing, and its **Open mods folder** row shows the folder's full path.

### If something is wrong

- A row with **!** is a folder the game could not use as a mod. Select it to read why: there is no `mod.json`, the `mod.json` has a mistake (the line is given), or it is an archive that still needs unpacking. The rest of your mods are not affected.
- Orange lines under a mod's description are warnings: its logo could not be shown, a file of it matches nothing in the game, or another mod replaces the same file. The mod still loads.
- If the game stops with "The game could not go on" and names your mods, one of them has a file the game cannot read. Turn mods off on the Mods screen, or move their folders out of the mods folder, until you find which.

### Is it safe?

A mod is data only: pictures, models, sounds, text and tables. The game never runs anything from a mod, so a mod cannot start a program on your computer.

Your installed copy of Kingdom Hearts is never changed. The game reads a mod's files in place of its own while the mod is On, and reads its own again once it is Off. Saves and settings are not touched.

## Make a mod

Copy [`docs/mod-template`](mod-template/) and rename the copy. It has everything a mod needs:

```
my-mod/
  mod.json        what the Mods screen shows
  logo.png        the mod's picture
  files/          the replacement files
```

### mod.json

```json
{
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
| `name` | recommended | Shown in the list (up to 48 characters). Without it the folder's name is shown, with a warning. |
| `author` | no | Shown as "By ...". |
| `version` | no | Shown as "Version ...". Text or a number. |
| `description` | no | Up to 600 characters. `\n` starts a new line. |
| `logo` | no | A PNG inside the mod's folder. Left out, `logo.png` is used when it is there. |
| `enabled_by_default` | no | `false` makes the mod start Off until the player turns it on. Default `true`. |

Anything else in the file is ignored, so a later version of the game can add fields without breaking your mod.

The logo is a PNG of any shape, at most 8 MB and 8192 pixels a side; it is shown in a square box, scaled to fit. 256 x 256 is plenty.

### files

A mod replaces files the game already has. Put each replacement in `files` at the path the game uses for it:

```
files/obj/P_EX100.mdlx        replaces obj/P_EX100.mdlx
files/msg/us/sys.bar          replaces msg/us/sys.bar
```

The PC version draws its HD pictures over a file's original ones. Those pictures are stored with the file, each under a name of its own. To replace one, put it under `remastered`, then the file's path, then the picture's name:

```
files/remastered/menu/us/title.2ld/US_title_2ld8.png
```

A replacement must be the same kind of file as the one it replaces (a `.mdlx` for a `.mdlx`, a PNG for a PNG picture, a DDS for a DDS).

Paths must match the game's exactly, capitals included (`obj/P_EX100.mdlx`, not `obj/p_ex100.mdlx`). The Mods screen warns when a file matches nothing, and names one such file.

To list a file's HD picture names, from a checkout of this repository:

```powershell
cargo run -p data --release --example replacement_names --locked -- "<game folder>" "<source manifest>" menu/us/title.2ld
```

### What a mod can and cannot change

A mod can replace any file in Kingdom Hearts II's packages (`kh2_first` to `kh2_sixth`), and any HD picture stored with one: models, textures, maps, menus, sounds, music, text and the game's tables.

A mod cannot:

- add a file the game does not already have, or remove one;
- change the game's code, or run a script or program;
- replace the pre-rendered movies, which are not in the packages;
- touch the other games of the collection, your saves or your settings.

Replacing a file's original pictures alone usually shows no change, because the HD pictures are drawn over them. Replace the HD pictures under `remastered` as well.

### When two mods replace the same file

Mods are listed in folder-name order, and the one higher in the list keeps the file. The mod that lost it says so on the Mods screen, with the winner's name and how many files. Rename a folder to change the order; the game then treats it as a new mod, so it goes back to its default On or Off.

### Limits

Up to 200 folders are read from the mods folder, and 20,000 files or 16 folders deep in one mod. A replacement larger than the game allows for that kind of file (32 MB for most) is skipped, and the game's own file is used.

### Sharing

Share only what you made. This repository holds no game files and takes none: do not open a pull request that adds a mod containing files taken from the game.

## For developers

- The code is `source/main/src/mods.rs` (reading the folder, `mods.json`, applying at start), `source/main/src/mods/screen.rs` (the screen) and `source/data/src/mod_files.rs` (the table the package readers ask).
- Which mods are on is kept in `mods.json` beside the launcher's settings (`launcher.json`), by folder name.
- The enabled mods are applied once, as the process starts, before any part reads a file. Parts keep what they decoded, which is why a change asks for a restart.
- Every session still binds and verifies the installed source as before; a mod never changes what is checked.
- Unattended runs (`--autoplay...`, tours, the chain test) load no mods, so captures and comparisons stay on the installed files. `KH2RW_MODS_DIR=<folder>` names another mods folder, lets an unattended run load it, and keeps that run's `mods.json` in that folder.
- Scripted checks of the screen: `title ... --autoplay-settings <dir>` with `KH2RW_TITLE_PRESSES=700:down,760:decide` (the title's rows), `KH2RW_MODS_SCREEN=<tick>:<up|down|decide|back|left|right>,...` and `KH2RW_TITLE_CAPTURES=<ticks>`.
