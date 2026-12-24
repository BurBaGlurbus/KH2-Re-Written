# T1194 — OpenKH mods: optional parts, `raw/` records, `required: true`, Lua-only marks; the KH1 texture-size lead

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator (items 8 to 10 of the OpenKH report's
list: close the last OpenKH mod gaps in docs/mods.md, check the gray-face lead from OpenKH commit a6b382d, and mark
Lua-only mods). Gate: development of mods (an addition of the rewrite); no gate moves. Prerequisites: T731-T735,
T745-T752 (OpenKH mods), T1193 (HD pictures). Build identity: local `main` at `8a98f3f1` plus other threads' uncommitted
work in the shared checkout, Rust 1.99.0 Windows MSVC. Source: the selected Steam KH2FM build, validated at each run; the
install was only read. OpenKH reference: PatcherProcessor.cs, Metadata.cs and OpenKh.Egs/EgsTools.cs at the pinned
commit 41ac7b5fc542e92aa56b6b9b89973360877a5d96 (Apache-2.0, see NOTICE); OpenKH commit a6b382d (Panacea, KH1).

Private evidence (outside the checkout):
- `%USERPROFILE%/kh2-mods-out/size-index/survey.py` and its output (top byte of every installed HD picture's original
  offset), `scale.txt` (the `hd_scale_bits` example on ten models);
- `%USERPROFILE%/kh2-mods-out/raw-test/`: the one public mod's `raw/menu/us/save.2ld` (Napstio/Xion-Mod, fetched as a
  single file under the T750 leave), a test mods folder with it and OpenKH's mod template, and the `mod_check` output.

## What OpenKH does

- `collectionOptional: true`: the patcher applies the asset only when the Mods Manager's dictionary of chosen options,
  keyed by the asset's `name`, has it set to true; off otherwise. The `game` check comes first.
- `required: true`: for each of the asset's names, `if (assetFile.Required && !File.Exists(original)) continue;` the
  name is skipped when the extracted game lacks the file. Nothing else of the mod is refused. (The coordinator's brief
  said "refuse that mod"; OpenKH skips only the change, so this does the same and says so on the Mods screen.)
- `raw/<path>`: a name containing `raw` is a PC file put at the package folder's top, not under `original/`, so it lands
  in the patch's `raw` folder. EgsTools.ReplaceFile/AddFile then write the raw file into the package as it is, in place of
  the file's record: the 16-byte asset header, the HD pictures' 48-byte headers and every payload (the HED's actual length
  is the raw file's first word). The one public mod with `raw/` (Napstio/Xion-Mod, `raw/menu/<lang>/save.2ld`) carries
  exactly that: a header for 0x7ffa0 bytes, 3 HD pictures, compressed. The raw record wins over `original/` and
  `remastered/` of the same file.

## Built

- `data::mod_files::Change::Record`: a whole stored record; `ModFiles::add_change` keeps it per path (last added
  stands), `original`/`added` give its decoded file, `patched_pictures` its pictures, `edited` makes no other change over
  it; `decode_record` decodes it with the installed readers and every mod set aside. `provides`/`has_pictures` count it.
- `ModFiles::require_installed` and `mod_files::adds`: a `required` path is never a file the mods add
  (`ProbeSource::with_added`, `path_lookup::find_all`), so the change is made only to an installed file.
- `mods::Mod` gained `optional` (`OptionalPart`), `required`, `never_run` and `lua_only()`; `mods::State` gained
  `options` (mod id -> chosen parts' names), left out of `mods.json` when empty and read as empty from an old file;
  `active_files` adds the chosen parts' files and edits.
- `mods::openkh`: `take_asset` per asset into the mod or an optional part; `raw/` with `copy` becomes a record edit;
  Lua/DLL names are counted apart and named in their own line ("Lua only, does nothing in Re:Written" when that is all).
  `check_against` names required changes this install cannot take.
- Mods screen: Right on a mod with optional parts lists them (On/Off with Enter, saved at once, Left or Esc back); the
  details line shows "Options n of m"; a Lua-only mod shows "Lua" in place of On/Off.
- `hd_scale_bits` example (sizes and bits only).

## The KH1 texture-size lead

OpenKH found that KH1's PC build keeps an index into a table of PS2 texture sizes in the top byte of each remaster
picture's original offset, used for the HD scale; a face frame of another scale is skipped and blinks gray. Kingdom
Hearts II's installed packages (43,511 HD pictures in the six kh2 packages) hold only 0x00, 0x20, 0x40 and 0x60 in that
byte (32,880 are 0x20), not an index over a table. On ten models the byte does not follow the scale: 0x20 pictures are
x2, x4 and odd face strips, 0x60 pictures are x2 and x4. The rewrite already keys a picture by the low 24 bits, as the
exe does (`model_texture_routing::PLACE_BITS`, FUN_14012cd80). Nothing of the KH1 fix applies, and no binding was
changed. Gray or blinking modded faces, if seen, have another cause; T1193's strip rule is where face frames are bound.

## Checks

- `cargo test -p main --locked --lib openkh_options_raw_required_and_lua_only`: PASS (synthetic: an optional part off
  until chosen, an old `mods.json`, a plain raw record decoded, the required line, a Lua-only mod).
- `cargo check -p main --locked --examples --tests`: PASS (once other threads' half-saved files compiled).
- `mod_check` on `%USERPROFILE%/kh2-mods-out/raw-test/mods` (the Xion mod's `raw/menu/us/save.2ld` under a test
  `mod.yml`, and OpenKH's mod template as published): PASS, "2 mods read; 2 with every checked file reading", the raw
  save menu 1 of 1 read and 1 of 1 loads as the game makes it work; the template 9 of 11 read (the other two are the
  `jp` files this install lacks, passed over) and 9 of 9 loads. (`mod_check` still lists the template's
  `menu/jp/title.2ld` as a file new to the game: its own count does not know `required`; the game's does.)
- `raw_record_check` example on the raw save menu: PASS, the file decodes to 524,192 bytes (its header's 0x7ffa0) and
  its three HD pictures decode (1024x1024, 2048x1029, 3400x1700).
- Release launcher rebuilt with `tools/Build-Launcher.ps1`: PASS (`target/release/KH2RW Launcher.exe`).
- Mods screen by a person: NOT RUN. A room with the raw save menu on: NOT RUN. No public KH2 mod has a non-Lua
  optional part (the 10 KH2 ones in the 281-mod corpus are Lua scripts of KH PC Speedrun Tools), so the Options list
  was checked on synthetic bytes only.

## Verdict

PASS at build, unit and reader level; the Mods screen and a game run NOT RUN.

Next: none asked. If a modded face blinks gray, compare its strip and patch sizes (T1193) rather than the offset's top
byte.
