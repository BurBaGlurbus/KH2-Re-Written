# T747 — Mods in general: a whole-folder checker, files a mod adds, HD pictures placed as the mod tools place them

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. burba, project thread 11:30Z: "I dont want these specific mods to work i want all
the mods to work natively". Read as: stop fixing one mod at a time; find and close the gaps that any mod can hit,
and be able to say what is left. Branch `wt/openkh-mods`. Gate: none advanced; no game rule changes.
Prerequisites: T746. Build identity: `wt/openkh-mods` at `570bf86c`, package 0.1.2, Rust 1.99.0. Source: the
owner's Steam KH2FM, read only. Primary source: OpenKH at `41ac7b5fc542e92aa56b6b9b89973360877a5d96`,
`OpenKh.Egs/EgsTools.cs` (`Patch`, `AddFile`, `ReplaceFile`, `ReplaceRemasteredAssets`, `SDasset` with `BAR`,
`RAW`, `PAX`, `TM2`, `IMD`, `IMZ`), `OpenKh.Common/StreamExtensions.cs` (reads past the end give zeros).

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`mod-check-1.txt` .. `mod-check-3.txt`,
`hd-scan-paths.txt`, `hd-scan-2.txt`, captures `ta-hb6`).

## What was missing, for every mod

1. **No way to see what a mod hits short of playing it.** Each earlier fix came from one room run.
2. **A file the installed game does not have was ignored.** The package reader asked the mods only when the
   installed index had the path. Mods add models, motion sets, sounds and archives all the time (Terra & Aqua
   Ally: 14 here).
3. **HD pictures were matched to a changed file by the installed file's offsets** (T746 bound them in record
   order as a stopgap). The PC mod tools do something exact, and mods are made against it: the changed file is
   scanned for its pictures in a fixed order, the picture list is cut or grown to that count, the mod's pictures
   fill it in the tools' folder-listing order, and each takes the scanned offset of its place.
4. **An HD file kept in folders after its file** (`remastered/limit/us/trinity.bar/se/limit/se409`: a sound of
   `limit/us/trinity.bar`) was taken for a picture of a file named `.../se/limit`.

## Changes

- `source/main/examples/mod_check.rs` (new): every mod of a folder, with no play. Each replaced, added or changed
  file is read through the package hooks with only that mod on, each change inside a file is made one by one,
  and each part goes through the game's readers (BAR, model, model texture, motion and triggers, picture,
  picture pack, sequence, layout, AI script, spawn set, area script, event, effect); HD pictures are decoded
  from the list the game would get. A reader that takes the installed part and refuses the mod's is a gap; a
  panic is caught and named. Gaps are grouped by reader and message across all mods.
- `source/data/src/hd_asset_scan.rs` (new): OpenKH's `SDasset` scan (which members of a BAR hold pictures, in
  which order, at which offsets; model texture blocks with their `TEXA` animations, effects, TIM2s, IMGD, IMGZ,
  raw bitmaps, sounds), with its stream helpers' zeros past the end.
- `source/data/src/mod_files.rs`: `patched_pictures` (the HD list a patched package would hold: OpenKH's
  `ReplaceRemasteredAssets`, the `-10` ordering fix included), pictures also filed under every shorter file path
  (`nested`), the path of each digest, `added` / `provides` / `has_pictures`.
- `source/data/src/replacement_payload.rs`: the installed pictures are read as they are, then
  `patched_pictures` places the mods'; a changed file is read again as the mods leave it for the scan. The T746
  "-1, in order" stopgap is gone (`model_texture_routing.rs`, `source/visual/src/room.rs` back as before).
- `source/data/src/path_lookup.rs`: a path no package has and an enabled mod brings is found (index `MODS`), read
  with the mod's changes made, and its HD pictures come from the mod.
- `source/main/src/mods.rs`: the "matches nothing" note knows new files and pictures kept in folders.
- `source/data/examples/hd_scan_check.rs` (new), `replacement_names` prints each picture's asset offset.
- `docs/mods.md`, `NOTICE`.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy -p data -p visual -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib mods_folder`, `cargo test -p data --lib --locked` | PASS (1 + 1 tests) |
| `hd_scan_check` on 290 installed files with HD pictures (every ninth object model, weapon and object sound sets, 85 maps, limits, menus, command menus, spells): the scan gives the offset the installed package stores for 2,600 of 2,678 pictures, flag bits aside; 265 files exactly. The rest: effects whose textures share a place (the installed packages number them +1, +2; OpenKH gives them one offset), three object models whose blocks OpenKH's scan passes over, and the menus' pictures 9 and up, which the installed packages do not place by offset | PASS |
| `mod_check` on the owner's four mods (5,125 files): 3,019 of 3,019 replaced, added and changed files read cleanly (14 new to the game), 1,610 of 1,610 HD pictures decode, 170 HD sounds found with their files, 221 spare pictures beyond their files' places (unused by the real tools too), 80 pictures of a folder that is no file; "No gaps" | PASS |
| The four mods in `area-hb04-n` with the party tour: Terra and Aqua textured beside Sora through the scanned offsets, Chain CM's command menu, run ends normally | PASS |
| A wide set of published mods through `mod_check` | NOT RUN: needs the owner's leave to download them |
| A mod's DLL or Lua gameplay | Cannot apply: code for the original program |
| A person at the controls | NOT RUN |

## Uncertainty

- `mod_check` proves a file decodes, not that it plays right: a model that reads can still animate wrongly.
- The readers tried are the ones with a plain entry point; sounds (`.scd`), movies and a few entry types are
  counted as not checked.
- The scan is a port read from OpenKH's source and proven on installed files; OpenKH itself was not run.
- Effects that share a texture get one offset from the tools; how this game's effect pages take two HD pictures
  at one offset was not looked at.

Next: with the owner's leave, fetch a broad set of public OpenKH mods and KHPCPatchManager patches, run
`mod_check` over all of them, and close whatever kinds of gap it lists.
