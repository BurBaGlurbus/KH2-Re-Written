# T750 — OpenKH mods as published: 260 public mods read and loaded, the readers and loaders made to take them

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. burba, project thread: "you can get mods from github to test and I want you to extend
compatibility with openkh mods until it just works when u install". Read as: fetch a wide set of public OpenKH
mods, find every kind of thing that stops one from working here, and close each kind in general (no fix tied to
one mod, as asked three times before). Branch `wt/openkh-mods`. Gate: none advanced. Prerequisites: T747.
Build identity: `wt/openkh-mods` at `1e4ddcce`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM,
read only. Primary source: OpenKH at `41ac7b5fc542e92aa56b6b9b89973360877a5d96` (`OpenKh.Patcher/PatcherProcessor.cs`:
`Patch`, `needToCopyOriginalFile`, `PatchList` "bons"; `OpenKh.Egs/EgsTools.cs`: `ReplaceRemasteredAssets`,
`SDasset`), and the mods themselves.

Private evidence, outside Git (`kh2-mods-out\gh-mods\` in private storage): the list of repositories found, the
downloaded ZIPs, every `mod.yml`, the checker's outputs `check-a1` .. `check-b4`, the scripts that fetch,
survey and summarise them; room runs `gh-try-1-run`, `gh-try-2-run`, `gh-batch-0-run` .. `gh-batch-6-run`.
No mod, and nothing taken from one, is in Git.

## The mods

A GitHub code search for `mod.yml` files with OpenKH's keys gave 298 hits in 274 repositories; each repository
was downloaded as GitHub's own ZIP (4.5 GB), which is how a player gets one. 281 `mod.yml` files were read on
their own first; 260 of the ZIPs are Kingdom Hearts II mods this game lists (the rest: not mods, mods for
another game of the collection, one `mod.yml` that is not valid YAML).

What they use: `copy` 273 mods, `binarc` 161, `listpatch` 88, `kh2msg` 69, `areadatascript` 12, `spawnpoint`
10, PS2 pictures about 12, `bdscript` 4. 81 bring Lua scripts or DLLs, and 43 of those bring nothing else.

## What stopped them, by kind, and the rule that now takes each

`mod_check` (T747) on all 260: 178 read cleanly at first. Every gap was opened in the failing files before a
rule was written; each rule is general and none names a mod.

Reading a mod:

| Seen | Rule now |
| --- | --- |
| Changes to files this install does not have (other regions' text, `msg/jp`, `.a.fm`) raised warnings and checker gaps | Passed over without a word, as OpenKH's `needToCopyOriginalFile` does; `kh2msg` for Japanese or Turkish is refused only where the file would have to be written |
| A quoted text running over several lines after its key; a tab at the start of a line of `|` text | Read as YAML has them (line ends fold to spaces, empty lines to line ends; a tab after the indentation is text) |
| `bons` list with a character name outside OpenKH's fifteen | A row of its own with the id it gives, as OpenKH's dictionary makes one |
| `type: internal` naming one of the game's own HD pictures (`remastered/<file>/<picture>`): 949 files | The installed picture is read by name, alone |
| HD pictures over 32 MiB (4096 x 4096 uncompressed): 13 files | Up to 160 MiB each |

Reading a mod's files (the game's readers were written against the installed files and refused what modding
tools write):

| Seen | Rule now |
| --- | --- |
| DDS pictures as DXT1, DXT3, DXT5 with smaller levels, sizes that are no multiple of four, the `DX10` header: 630 files | `hd_image::decode_other_dds`: the top level of any of these; trailing bytes passed over |
| A model's linked shadow block blanked to zeros (102 files) | A linked block that is neither body nor shadow ends the list |
| A spare entry after a group's last bone list (17 files) | A packet takes as many of its list's bones as its own header counts, as OpenKH's parser indexes them |
| A shadow block at the very end of the file with no fixed region after it | What is there is taken |
| Kilobytes of zeros after a model's textures | Passed over as padding |
| Animation key table shortened by hand, curves still pointing past it | Keys are read where the curves point, as the game reads them (no bound in the format) |
| Padding before the next animation table | Whole records only |
| Trigger lists whose archive entry is shorter than their counts | The whole records before the end are kept |
| An empty motion slot (size 0) that happens to point at data | Stays empty |
| A BAR's last, empty entry pointing past the end of an unpadded file | Holds nothing |
| 16-colour effect textures (PS2 effects carried over) | Decoded; any other format leaves a clear picture for the remaster page to cover |

Loading in the game (found by running a room with mods on; the checker cannot see these):

| Seen | Rule now |
| --- | --- |
| A weapon's sound bank gone because the mod's changed file names none (the PC tools drop it) | The game's own archive is read for it; failing that the object goes without its sounds |
| A mod's field HUD file without a sheet the game asks for; an HD face picture that does not decode | `mod_files::or_installed`: the read is made again with every mod set aside, and a line says which mod file was skipped |
| A mod's motion set without a motion the kit asks for, or with one that does not read | The set's first motion stands in |
| A model part naming a texture the mod's texture file does not have | Drawn with the last texture there is |
| Two mods each adding a model to one archive | The first model of the archive, as the game takes the first of a kind |
| A menu's HD picture that is no whole multiple of the original | Resampled to the nearest whole multiple, as the field HUD's are |
| A model under a motion set made for a longer or shorter skeleton (two mods, each winning one of the two files) | The model's bones take their own joints of the motion; the rest keep their bind pose or are dropped |

## Changes

- `source/data/src/hd_image.rs` (`decode_other_dds`, input and decoded bounds), `model_skeleton.rs`,
  `model_geometry.rs`, `model_texture.rs`, `model_texture_routing.rs`, `model_inspection.rs`, `motion.rs`,
  `motion_trigger.rs`, `motion_eval.rs` (`evaluate_shared`), `object_effect.rs` (`PSMT4`), `bar.rs`,
  `yaml_subset.rs`, `game_lists.rs` (`bons`).
- `source/data/src/mod_files.rs`: `or_installed`, `PICTURE_LIMIT`, empty slots kept by `widen_nested_bars`,
  the lazy refusal of Japanese and Turkish text. `replacement_payload.rs` (`read_named_replacement`),
  `path_lookup.rs` (`read_replacement_named`), `probe_source.rs` (an installed HD picture as a source).
- `source/visual/src/hud.rs`, `sound.rs`, `menu_screen.rs`; `source/main/src/test_room/room_load.rs`,
  `character_kit.rs`, `field_npcs.rs`, `room_enemy.rs`.
- `source/main/src/mods.rs`, `mods/openkh.rs`: the "matches nothing" note and `kh2msg` reading as above.
- `source/main/examples/mod_check.rs`: the notes the Mods screen would show, counted across mods; how many
  mods have each kind of gap; edits and internal copies of files this install lacks passed over; a map's
  model read by the map reader.
- `docs/mods.md`.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p data --locked --lib writes_unedited_bars_back_byte_for_byte`; `cargo test -p main --features skate3 --locked --lib mods_folder_is_read` (now with a quoted text over two lines) | PASS (1 + 1 tests) |
| `mod_check` on the 260 mods, first run (before this task's changes) | 178 clean; gaps in 82 |
| `mod_check` on the 260 mods, last run | PASS: 260 clean, no gap of any kind |
| Room `area-hb04-n` with the party tour and three mods on (a Sora reskin with odd-sized pictures, a Keyblade, an ally over Goofy made with modding tools) | PASS: all three show, textured and animated |
| The same room with the largest randomizer base (1,202 files, 841 changes inside files) and a 1,250-file weapon pack | PASS: loads and plays |
| The same room with 25 mods on at once, seven batches (175 mods between 100 KB and 40 MB) | PASS: every batch loads and plays to the tour's end. Four batches were refused at first; each cause is in the third table |
| The tour's exit code | 1 in most runs, with and without mods: the tour's second capture (tick 80) falls on the room's white fade and its blank-frame check trips when the frame is all white. The same run with no mods exits 1 the same way; the check was left as it is |
| Each of the 260 mods on its own in the game; rooms other than the one used; the randomizer base's own rooms and scripts in play | NOT RUN |
| The 16 mid-sized mods the batches did not reach, and those over 40 MB other than the two named | NOT RUN in the game (`mod_check` covers their files) |
| Sound files (`.scd`), movies | not read by `mod_check`; NOT RUN |
| A mod's Lua or DLL gameplay (81 of 281 mods; 43 are nothing else) | Cannot apply: code for the original program |
| OpenKH itself run on the same mods, to compare built files | NOT RUN |
| A person at the controls | NOT RUN |

## Uncertainty

- A mod that reads and loads can still look or play wrong; pictures were looked at for three runs only.
- The stand-ins are this game's choices where the original would read past a table or show a broken pose
  (marked `[rewrite design]` in the code): a missing motion, a texture index out of range, a motion for
  another skeleton. They keep the game going; they are not the original's behaviour.
- A weapon whose mod drops its sound bank keeps the game's own sounds here; the patched original plays it
  silent.
- `raw/` assets (one mod) and `collectionOptional` choices are still left out, and `required: true` on a
  `copy` is not looked at (one use).
- Mods for another game with no `game:` key are listed as Kingdom Hearts II mods and match nothing.
- The search is what GitHub's code search returned on one day; mods published elsewhere (Nexus, Discord) were
  not fetched.

Next: the Mods screen could say when a mod is only Lua before the player turns it on; try the randomizer
base's hub room once a room configuration for it exists.
