# T734 — OpenKH mods: every `listpatch` table, `synthpatch` and `spawnpoint`

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. Third part of burba's "make everything compatible so it works as easy as 1 2 3" (T732, T733 before it), on branch `wt/openkh-mods` (the OpenKH half of the mod work, stacked on `wt/kh2mod`). Gate: none advanced; no game rule changes: the tables are the installed game's, changed only by a mod the player turned on.

Prerequisites: T733. Build identity: `wt/openkh-mods` at `86f1ccf7`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM, read only. Primary source: OpenKH at `41ac7b5fc542e92aa56b6b9b89973360877a5d96`: `OpenKh.Patcher/PatcherProcessor.cs` (`PatchList`, `PatchSynth`, `PatchSpawnPoint`, `worldIndexMap`, `wentNameMap`), `OpenKh.Kh2/BaseTable.cs`, `OpenKh.Kh2/SystemData/Pref/{BasePrefTable,Sstm,Prty,Fmab}.cs`, `OpenKh.Kh2/SystemData/{Went,Shop,Arif,Memt}.cs`, `OpenKh.Kh2/Battle/{Lvpm,LvpmHelper}.cs`, `OpenKh.Kh2/{Objentry,Slct,Localset,Jigsaw,Place,Soundinfo,Libretto}.cs`, `OpenKh.Kh2/Mixdata/*_LP.cs`, `OpenKh.Kh2/Ard/SpawnPoint.cs`, `docs/tool/GUI.ModsManager/{creatingMods,listpatch_information}.md`.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`dump-lists`: one installed table of every kind,
named by kind; `dump-files2`, `dump-files3`: every world's `soundinfo` and `libretto`, `menu/us/mixdata.bar`;
`dump-ard`, `dump-spawn`: the entries of six areas and their 77 spawn sets).

## Changes

- `source/data/src/game_lists.rs`: the other fifteen list types, each with OpenKH's merge rule: `went` (weapon
  sets by name, slots grown in order, the 70 shared offsets kept pointing at their sets), `sstm` and `prty` (only
  the named fields change; `prty` by character, where characters share a record they share the change), `fmab`
  (a growth level's whole record), `lvpm` (a level's whole record by its place), `objentry` (a map from object id;
  the flag names `NoApdx`..`Hift` set their bits; the list is written in id order), `slct`, `localset`,
  `jigsaw` (world by name, spaces allowed), `shop` (shops by `ShopID`, stock lists and products by index, the
  offsets worked out again), `arif` (worlds by name, rooms by number; a field changes only where the mod's
  value is not zero, rooms past the end added), `place` and `soundinfo` (by index, past the end added),
  `libretto` (a talk message by id), `memt` (entries by index with `FlagForWorld` adding 1024 per world; member
  sets by index). Then `synthpatch`'s `recipe`, `condition` and `level`, and `spawnpoint` (the YAML is the
  whole spawn set). `spawn_points_yaml` writes a spawn set as the YAML OpenKH's tool would, for checking.
- `source/data/examples/list_roundtrip.rs`: the synthesis kinds too, and every `.spawnpoint` file through
  `spawn_points_yaml` and back.
- `source/main/src/mods/openkh.rs`: `synthpatch` and `spawnpoint` applied (no longer counted as not built).
- `source/main/src/mods.rs`: the one mods test checks an added talk message, a list grown by index and a story
  flag by world name; its OpenKH mod now has one part left out, not two.

Differences from OpenKH that are this project's own (besides T733's): `libretto` keeps the bytes of every
message a mod leaves alone where they are and puts new lines after them (OpenKH reads every message as lines
and writes them out again, which on the world map's file, whose type-4 messages hold something else, would lose
8 KB); `arif` skips a world it does not know (OpenKH warns and patches the first world); `memt` keeps an entry's
members when the YAML gives none (OpenKH fails); a negative `place` index is refused; `sstm` and `prty` field
names are matched whatever their capitals.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p data --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `list_roundtrip` on the installed tables: all 33 kinds read and written back byte for byte, among them `objentry` 182,416 bytes, `arif` 22,676, `shop` 4,256, `went` 3,828, `prty` 2,000, `memt` 1,960, `slct` 1,608, `lvpm` 1,188, `recipe` 976, `sstm` 388, `fmab` 364, `place` 271 (three bytes after its last record kept); every world's `soundinfo` (19), `libretto` (17, the world map's 9,072 bytes among them), the 19 `place` and 19 `localset` entries | PASS |
| `spawnpoint`: 75 of 77 spawn sets of six areas written back byte for byte from the YAML OpenKH's tool would write for them; the other two are empty entries, which come back as an empty set's 8 bytes, as OpenKH writes them | PASS |
| `cargo test -p main --locked --lib mods_folder` | PASS (1 test) |
| A mod of each new kind seen in the game | NOT RUN |
| The merge rules against OpenKH's own output for the same YAML | NOT RUN: OpenKH was not run |
| A published OpenKH mod | NOT RUN |

## Uncertainty

- The layouts are proven on the installed tables; the merge rules are read from `PatchList`, `PatchSynth` and
  `PatchSpawnPoint` and checked only by the small test.
- What the game does with a changed `went`, `sstm`, `prty`, `fmab`, `memt`, `arif` or spawn set depends on this
  rewrite reading that table; not every table is read by the rewrite yet, and a change to one it does not read
  has no effect.

Next: `areadatascript`, `bdscript` and the picture methods (`imgd`, `imgz`, `fac`).
