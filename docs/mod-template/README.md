<h1 align="center">Mod template</h1>

<p align="center">
  <b>Copy this folder, rename it, and it is a mod.</b>
</p>

Copy this whole folder into the game's `mods` folder, rename the copy, and it is a mod the game will list.
The full guide is [docs/mods.md](../mods.md).

1. Rename the folder. Its name becomes the name of the `.kh2mod` file you export.
2. Edit `mod.json`: the name, author, version and description shown on the Mods screen.
3. Replace `logo.png` with your own picture (a PNG; square looks best).
4. Put your replacement files in `files`, each at the path the game uses for the file it replaces.
5. Put new files of your own in `assets`: pictures in `assets/images`, sounds in `assets/sounds`, and so on (`assets/models`, `assets/fonts`, `assets/data`).
6. Open MODS on the title screen. Anything wrong with the mod is written there in orange.
7. When it works, select it there and press Insert (Start on a gamepad). The game writes `<folder name>.kh2mod` into the mods folder's `exported` folder. That one file is the mod players install.

> [!NOTE]
> You can delete this file and the `README.md` files in `files` and `assets` from your copy.
