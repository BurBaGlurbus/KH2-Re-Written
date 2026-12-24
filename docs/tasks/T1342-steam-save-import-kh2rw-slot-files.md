# T1342: Steam PC saves dropped on the window; one KH2RW_NN file per slot; Load on the title

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | owner request 2026-12-15 (saves from the Steam PC version work in the rewrite: drag a save file in, the file named after its Load Game slot, e.g. `KH2RW_05`; Load Game on the main menu). Related: #82. |
| **Owner** | Steam save import thread, 2026-12-15. |
| **Prerequisites** | T323-T329 (save capture/load, `save` crate container and slot list), T1189 (file menu art), T381 (sandbox title), T1341 (atomic save writes). |
| **Build/source identity** | local main after 237d99e8; a real KHIIFM.png from the owner (private, not in Git). |

## What the original does (already in `save::container` / `save::slots`)

The PNG's private `sqEX` chunk is a virtual memory card: a 16-byte key, 100 entries of 0x158 bytes (name, times,
size), 100 data blocks of 0x10fc0 bytes; the first 0x100 bytes are masked. Load Game slot NN is the file named
`BISLPM-66675FM-%02d` with NN - 1 (FUN_140100e50, a name search), each a "KH2J" version 0x3a save image with the
255-loop CRC at +8. The owner's file: `BISLPM-66675FM-SYS`, `-00`..`-04` (slots 01-05) and two files named
"New save" that the original's menu never finds; every checksum is right.

## What changed

- `save::slot_files` (new): `KH2RW_NN` names (NN = the menu's slot number, 01-99), and `read_container`, which takes
  the slots out of any account's container (mask recovered from the file, chunks walked, no fixed offsets): named
  files are their own slots; save images under other names take the first numbers no named file uses; the system
  file is left out; a wrong checksum is sealed again (`SaveData::from_bytes_lenient`) and reported.
- `save::container`: `files()` and `open_any()`.
- `save_files::FileBackend` keeps the rewrite's saves as `saves\KH2RW_NN` files (the raw 0x10fc0 image, the same
  bytes the old container held), written atomically after each Save or Delete. The menu still works on a container
  in memory built from the files.
- Migration: an old `saves\KHIIFM_WW.png` (the rewrite's single container until now) becomes `KH2RW_NN` files for
  the slots that have none, and is renamed `KHIIFM_WW.png.migrated` (kept). A folder with no saves at all still
  starts from the original game's file of the Steam account (read only, once; `steam-saves-taken.txt`).
- `save_import` (new): a file dropped on the game's window in any part, a Steam container PNG or one `KH2RW_NN`
  file, is imported into the save folder slot for slot. A different save already in a slot is first copied to
  `KH2RW_NN.bak` (`.bak2`, ... if taken); an identical one is left alone. Each file keeps the save's own time, so
  the Load list opens on the newest save as before. The notice (the Shift+R notice, `Notice::show`) says which
  slots came in, which were kept as backups and which were extra. Open file menus read the folder again when they
  next open (`FileBackend::refresh`). Test aid `KH2RW_TEST_DROP=<file>` (`KH2RW_TEST_DROP_FRAME`, default 120).
- Title: the sandbox title has five rows: NEW GAME, LOAD (the layout's own label), SANDBOX, CUTSCENES, MODS. The
  rows are the cursor layout's (each a label, a bar, a right-hand bar and the lit row's ornaments, 28 layout units
  apart); MODS is a dim row's pieces copied a row lower, and with MODS lit the fourth row's lit pieces move down to
  it while a dim copy fills the fourth. The five rows are packed 11 units higher and 2 units closer each, so they
  fit between the SQUARE ENIX credit and the bottom of the screen (`continue_row::Rows`, measured each frame).

## Field coverage

The rewrite's save state is the KH2FM save image itself (`save::state::Persistent`, `Record`, `FormRecord` read
from it), so an imported slot carries every field byte for byte: place (world, area, entrance), play time and per
world times, munny, difficulty, EXP, party records (HP/MP and maxima, AP, stats, level, weapons, armor,
accessories, item slots, abilities), Drive gauge and forms (levels, EXP, abilities), item stock, party table,
story flags and programs, world map points, journal and Gummi data. What the running game does with each is the
same as for a save made in the rewrite (T323 onward); fields the rewrite does not model stay in the image and are
written back unchanged.

## Evidence (private, outside the checkout)

- `%USERPROFILE%\kh2-issues-out\steam-save-import\game-run.ps1` and `runs\` (stderr/stdout and captures).
  `saves-a\` is a copy of the owner's saves folder; the owner's own folder was not touched.
- `runA-slot01`: migration (`01, 94, 95, 96` from the old container), then the drop: `written 01..07`,
  `kept KH2RW_01.bak`; the Load list after the drop shows 01-04 with their rooms.
- `runA2-slot01`: title Load, slot 01 decided, the room opens in Disney Castle, Hall of the Cornerstone.
- `rows2\caps\`: the five rows with NEW GAME, CUTSCENES and MODS lit (debug build, title alone).
- `runB3-slot04`: Load row, the list at slot 04, the room (Disney Castle, the LV 1 save at 27:34).
- `runC-slot03`: slot 03 into Twilight Town's mansion (Roxas's face on the HUD, from that save's Roxas bit).
- `dc-repro\runs\before1`, `after1`: T1341's landing before and after.

## Checks

- `cargo test -p save --lib slot_files`: PASS (synthetic container: named, unnamed, system, broken, junk files).
- cargo build -p main: PASS; rustfmt on the changed files: PASS; clippy -p save -p visual -p main --no-deps:
  no finding in the changed files (four in files other threads have open: boss.rs, reaction_command.rs,
  room_simulate.rs, world_map/made.rs).
- Real drag and drop from Explorer: NOT RUN (the test aid feeds the same code a path).

## Uncertainty

- [I] The two "New save" files in the owner's container are not slots of the original's menu; they come in as
  slots 06 and 07 so nothing is lost. Where they came from is not known.

## Verdict

PASS at unit and build level and in unattended game runs (import, migration with backup, Load list, slots 01, 03
and 04 into their rooms, the five title rows).

## Next

A real drag from Explorer by the owner; the Load list could show which slots came from a Steam file.
