# T752 — Mods without Lua or DLL, every time: new files loaded everywhere, PS2 pictures drawn, the game's own file standing in, a checker that loads as the game does

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. burba, project thread: "let's focus and making all mods without Lua or dll work
flawlessly, continue to extend compatibility between these and focus on making it work all the time". (A Lua
layer was talked over in the thread and not asked for; nothing of it is here.) Branch `wt/openkh-mods`. Gate:
none advanced. Prerequisites: T750. Build identity: `wt/openkh-mods` at `db7578af`, package 0.1.2, Rust 1.99.0.
Source: the owner's Steam KH2FM, read only. Primary source: OpenKH at
`41ac7b5fc542e92aa56b6b9b89973360877a5d96` (`OpenKh.Patcher/PatcherProcessor.cs` `needToCopyOriginalFile`;
`OpenKh.Egs/EgsTools.cs` `ReplaceRemasteredAssets`), and the 260 public mods of T750.

Private evidence, outside Git (`kh2-mods-out\gh-mods\` in private storage): checker outputs `check-a5` ..
`check-b7`, `check-pick*`; the grouping script and the groups' room runs `gh-group-0-run` .. `gh-group-33-run`.

## What was still wrong after T750

T750's checker read each file with the game's readers and one room was run with mods on. Two things it could
not show:

1. **A file a mod adds was found by only some of the game.** The path lookup (`Library`) served it, but every
   loader that goes by index, ordinal and name (models, motion sets, HUD sheets, effects, sound banks) opens
   the installed index and found nothing: a new model named by a changed object list did not load.
2. **Reading is not loading.** The game's loaders ask more of a file than its readers: a model's HD pictures
   all had to decode, a 2D picture had to have an HD copy, a set had to hold every motion asked for.

## Changes

**New files.** `ProbeSource::open_index` lists the files the enabled mods add (no package has them) as
records after the first index's own, so `Library::find` and every loader see them as they see installed
files; `open_index_installed` is the index as installed. `mod_files::is_added` tells `read_original_limited`
and the replacement reader to take such a file's bytes and HD pictures from the mod; the record's place in
the package is never read. (`mod_files::provided`, `set_added`; the Mods screen's "matches nothing" count
uses the installed index.)

**Loads, as the game makes them, in the checker.** `mod_check` now also loads each file a mod touches with
the mod whole: a model with textures and HD pictures bound (`read_model_at`), each motion of a set posed on
the model beside it (`evaluate_shared`), an object's effects with their HD pages, its face sheet and kept
sounds, HUD sheets, menus, item pictures, sound banks, messages, the object list. A load that works on the
installed file and fails on the mod's is a gap; so is one that worked only because the game's own file stood
in (`mod_files::take_left_out`). It reports apart, as things to know and not faults, HD pictures of a mod
that bind no texture of its model and motions of a set made for another skeleton than the model beside it.

**What the loads showed, and the rule that now takes each** (each seen in the mods named in private evidence;
none of the rules names a mod):

| Seen | Rule now |
| --- | --- |
| A 2D picture with no HD copy (a HUD sheet, a face, a menu, an item picture made for the PS2 game, or brought new): the loaders required an HD picture | Drawn from the IMGD's own pixels (`imgd_write::rgba`), as the PC game draws a picture with nothing kept for it; in a file a mod changes, an HD picture is taken only where it names the IMGD, not by its place in the list |
| A model's HD picture with smaller levels that is not the installed kind of chain; one that is no picture at all | The first level alone; one that cannot be decoded is left out and its texture draws from the model's own pixels (before: the whole model failed) |
| Models with several 4096 x 4096 pictures | Texture and storage budgets of a load raised from 128 MiB to 1 GiB |
| A menu with more than 64 HD pictures (every language's in one list) | A file the mods change or bring pictures for is read under the map's limits |
| An item or menu picture's HD copy of an odd size | Resampled, as the field HUD's are |
| An object archive with no model (a mod taking an object or a weapon out of sight) | Nothing to load, textures included; the game's own model does not stand in |
| A motion edited by hand whose tangent indices run past their pool | The pool's last, as the time and value indices already took |

**The game's own file standing in.** `mod_files::or_installed_any`: a reader that fails on a mod's file is
run again with every mod set aside, and counts as a stand-in only when that second read works. Now around
the model loader (`read_models_profile`), `read_motion_ids`, `effects::load_pax`, besides T750's HUD sheets
and sound banks. The motion set cache is passed by for such a read. Every part of a mod left out (a file
that could not be read, a change that could not be made, a stand-in) is kept for `take_left_out` and printed
once.

Files: `source/data/src/probe_source.rs`, `mod_files.rs`, `original_payload.rs`, `replacement_payload.rs`,
`model_inspection.rs`, `model_inspection_textures.rs`, `motion.rs`, `imgd_write.rs`;
`source/visual/src/hud.rs`, `menu_screen.rs`, `effects.rs`; `source/main/src/mods.rs`;
`source/main/examples/mod_check.rs`; `source/data/examples/imgd_pixels_check.rs` (new); `docs/mods.md`.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p data --locked --lib writes_unedited_bars_back_byte_for_byte`; `cargo test -p main --features skate3 --locked --lib mods_folder_is_read` | PASS (1 + 1 tests) |
| `imgd_pixels_check` on installed files (item pictures, a field HUD file's four sheets, two faces): the IMGD's own pixels against the HD picture made from it, sampled down | PASS: mean difference a channel 0.0 to 13.4 for the 4-bit and 8-bit sheets and item pictures, 19 to 23 for the 48 x 48 faces (redrawn art); a wrong palette or pixel order gives several times that. No 32-bit IMGD was among them |
| `mod_check` with the loads, on the 260 mods, first run (113 mods in before it was stopped for speed) | nine kinds of gap, in the table above |
| `mod_check` with the loads, on the 260 mods, last build | PASS: 260 clean, no gap; 9,457 of 9,510 loads work, and the other 53 fail on the installed file the same way (models this loader does not take, read by the enemy and crowd paths instead). To know: 19 motion sets hold motions for another skeleton than the model beside them (ally swaps that keep the replaced character's motions in the slots their author left); in one mod, one HD picture of each of 4 models binds no texture: the model's texture file has two textures and a face animation, the mod brings two pictures, and the third place keeps the game's own picture, which names nothing in the new file (the animation draws from the mod's pixels) |
| The party room (`area-hb04-n`, party tour) with the 179 mods that bring no Lua or DLL, in 34 groups in which no two mods name the same file, last build | PASS: all 34 groups load and play to the tour's end (268 captures each); nothing rejected; one stand-in in all of them (a Keyblade effect file that names no sound bank: the game's own bank is used, T750). An earlier run of the same groups had one stop early when its window was closed from outside; it ran through on the rerun |
| The same room with no mods | runs as before (T750) |
| A new model a mod adds, seen in the game (it needs the mod's object list change to be reached in play) | NOT RUN; the checker loads each such model through the game's loader |
| Each mod on its own; rooms other than the party room; menus and the title with a mod's 2D files on screen | NOT RUN |
| OpenKH itself run on the same mods, to compare built files | NOT RUN |
| A person at the controls | NOT RUN |

## Uncertainty

- A load that works is not a look that is right: no picture of these runs was compared with the original
  game running the same mod.
- Where a mod changes a file and brings no HD pictures for it, the PC mod tools keep the game's pictures
  and re-place them by order on the changed file's textures (often the wrong picture on a new model). This
  game leaves them unbound unless their offsets still match, and draws the mod's own pixels. That is a
  choice for the player's sake, not the original's behaviour; a mod that changed a file's layout but not
  its pictures therefore shows those pictures at PS2 quality here.
- The stand-in keeps the game going with the game's own file; the mod's change for that file is then
  missing, and only the log says so. The Mods screen does not show it yet.
- `raw/` assets, `collectionOptional` choices and `required: true` are as in T750.

Next: show left-out mod files on the Mods screen; a room configuration for a mod's own rooms.
