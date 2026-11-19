# Mod template

Copy this whole folder, rename the copy, and it is a mod the game will list.
The full guide is [docs/mods.md](../mods.md).

1. Rename the folder. Its name is how the game remembers whether the mod is on, so keep it once people use it.
2. Edit `mod.json`: the name, author, version and description shown on the Mods screen.
3. Replace `logo.png` with your own picture (a PNG; square looks best).
4. Put your replacement files in `files`, each at the path the game uses for the file it replaces.
5. Put the folder in the game's `mods` folder and open MODS on the title screen. Anything wrong with the mod is written there in orange.

You can delete this file and `files/README.md` from your copy.
