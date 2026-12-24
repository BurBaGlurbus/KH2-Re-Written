# T733 — OpenKH mods: `listpatch` for fifteen of the game's tables

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-18. Second part of burba's "make everything compatible so it works as easy as 1 2 3" (T732
was the first). Gate: none advanced; no game rule changes: the tables are the installed game's, changed only by a
mod the player turned on. Prerequisites: T732. Build identity: local `main` at `69da62a9`, package 0.1.2, Rust
1.99.0. Source: the owner's Steam KH2FM, read only. Primary source: OpenKH at
`41ac7b5fc542e92aa56b6b9b89973360877a5d96`: `OpenKh.Patcher/PatcherProcessor.cs` (`PatchList`, `characterMap`),
`OpenKh.Kh2/BaseTable.cs`, `OpenKh.Kh2/SystemData/{Trsr,Item,Cmd,Sklt}.cs`,
`OpenKh.Kh2/Battle/{Fmlv,Lvup,Bons,Atkp,Plrp,Enmp,Przt,Magc,Btlv,Vtbl,Limt}.cs`.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`dump-files`: the entries of the installed
`00battle.bin` and `03system.bin` written by the `file_dump` example; `mods-list`; `growth-base.jsonl`,
`growth-mod.jsonl`).

## Changes

- `source/data/src/game_lists.rs` (new): records read and written by a layout (field name as a mod's YAML spells
  it, kind, count; enums by name, several names adding up), OpenKH's two table headers, and `patch(kind, table,
  yaml)` with each kind's merge rule: `trsr`, `item` (with `InsertBefore` / `InsertAfter`), `fmlv`, `lvup`, `bons`,
  `atkp` (with the names after the records, as `Atkp.Write` keeps or rewrites them), `plrp`, `cmd`, `enmp`, `sklt`,
  `przt`, `magc`, `btlv`, `vtbl`, `limt`.
- `source/data/examples/list_roundtrip.rs` (new): reads each dumped installed table and writes it back unchanged.
- `source/data/src/mod_files.rs`: `Change::Lists`. `source/main/src/mods/openkh.rs`: `listpatch` at any level; a
  list type not built yet is counted and named.
- `docs/mods.md`, `NOTICE`.

Differences from OpenKH that are this project's own: bytes after a table's last record are kept (OpenKH cuts the
file at the table's end); a map entry whose record leaves out its own key (`trsr`, `bons`) gets the key from the
map; `plrp` and `magc` add a record that is not there (OpenKH's `First` throws); map entries are taken in key
order, not file order (the YAML reader's maps are sorted), which only changes where new records land.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `list_roundtrip` on the installed tables: all fifteen kinds read and written back byte for byte (`atkp` 130,509 bytes, `cmd` 36,056, `enmp` 21,076, `lvup` 20,708, `item` 15,272, `plrp` 8,200, `trsr` 5,164, `przt` 4,424, `vtbl` 3,382, `bons` 2,872, `magc` 2,024, `limt` 1,992, `btlv` 648, `fmlv` 368, `sklt` 216) | PASS |
| `cargo test -p main --locked --lib mods_folder` (now also a new treasure, a treasure's item alone, a keyed list with an enum by name, an unknown enum name refused) | PASS (1 test) |
| A test mod's `lvup` list in the game's level-up tour: Sora's Strength reads 54 at level 2 and 55 at level 3 where the installed table gives 5 and 7, level 4 unchanged; the same mod's empty `enmp` and `item` lists change nothing; the tour ends normally | PASS |
| The merge rules against OpenKH's own output for the same YAML | NOT RUN: OpenKH was not run |
| A published OpenKH mod | NOT RUN |

## Uncertainty

- The layouts are proven on the installed tables; the merge rules are read from `PatchList` and checked only by
  the small test and one tour.
- Enum fields accept OpenKH's member names; a mod written with numbers also reads.

Next: the other list types (`went`, `sstm`, `prty`, `lvpm`, `objentry`, `slct`, `localset`, `jigsaw`, `shop`,
`arif`, `place`, `soundinfo`, `libretto`, `memt`, `fmab`), then `synthpatch`, `spawnpoint`, `areadatascript`,
`bdscript` and the picture methods.
