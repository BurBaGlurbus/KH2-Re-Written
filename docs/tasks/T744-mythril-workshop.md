# T744 — Mythril Workshop: the Creator Kit window as Home, Library, Studio and Share

Owner Claude, 2026-11-19. burba, 21:57Z, project thread: "using this new markdown file make the Mythril Workshop a
thing and make everything until done. use the already existing mod tool to upgrade. and still using the kh2mod
file format", with the product concept "KH2 Modding Creator Tool" (kept outside Git, in the clone's
`.local/mythril-workshop/concept.md`). The coordinator's defaults for the concept's open questions: the original
game through this rewrite's loader only, Windows first, offline first (sharing = exporting a `.kh2mod`), "Mythril
Workshop" a placeholder name, mods hold only their maker's changes, no Square Enix or Disney art, logos or fonts.
Gate: none advanced; rewrite design. Prerequisites: T742, T743. Build identity: branch `wt/creator-tool` from
`65891c2e`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM (Steam build 15194255), read only.

Private evidence, outside Git: the session's scratch folder (`mw-mods`: a synthetic mods folder of three made-up
folder mods and one made-up `.kh2mod`; `shots`, `shots2` to `shots4`: the program's pictures) and the clone's
`.local/mythril-workshop/` (the concept, the release build's pictures).

## Changes

- `source/main/src/creator_app.rs` and `creator_app/`: the window is the Mythril Workshop. `shell.rs` (sidebar, top
  bar with the profile menu, the Ctrl+K palette and Play, status bar, the running game's card, notes with Undo,
  problem cards, a dropped mod's question), `setup.rs` (first run), `home.rs`, `library.rs`, `share.rs`,
  `settings.rs`, `tools.rs` (asset browser, play log, the models tab's "coming later"), `draw.rs` (the Studio in the
  new look, Before/After, the history), `theme.rs` (colours, starfield, line icons, controls; every control is a
  place to click and to reach with Tab), `actions.rs` (what each does), `workshop.rs` (the Workshop's own file,
  profiles, the Library read from the mods folder, which mods fight over a file, restore points, set-aside mods,
  taking in a dropped file, profile codes). docs/creator-kit.md, "The window", has the whole of it.
- Item and text recipes: `source/creator/src/tables.rs` (`create/items`, `create/text`: readers, the YAML an OpenKH
  `listpatch` of `item` and a `kh2msg` would hold), `creator::game::items` and `texts`, and
  `mods::creator::read_edits` turning them into the mod's edits (`Change::Bar` with `Lists` or `Messages`). Their
  YAML is held in memory: `data::mod_files::Source::Made`.
- `mods.json` gains an optional `order` (`mods::State::arrange`), followed at the game's start and on its Mods
  screen; without it nothing changes. The `.kh2mod` format is unchanged; the Share page's fields are `mod.json`
  fields the game already reads past.
- The launcher's painter gains three faces (Segoe UI, Segoe UI Bold, Consolas), read only when first drawn with, so
  the launcher reads no more fonts than before. The folder dialog module gains a named file picker.
- `build-creator-tools.bat` / `tools/Build-CreatorTools.ps1`: the window is now `Mythril Workshop.exe`; an old
  `KH2RW Creator Kit.exe` in the output folder is taken away. `tools/Build-Launcher.ps1` leaves the new name alone.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt` on `main`, `creator`, `data` | PASS |
| `cargo fmt --all --check`; `cargo clippy -p main -p creator -p data --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --lib profile_order_decides` (new: two synthetic mods fight over one file; the profile's order picks the winner; `mods.json` carries the order to `scan`; a profile survives its code) | PASS |
| `cargo test -p creator --lib item_recipe_keeps` (new: an item recipe keeps the game's row but for what it names; its texts and numbers become YAML) | PASS |
| An item and a text change applied, in memory, to the installed `03system.bin` and `msg/us/sys.bar` by the loader's own `apply_change` (a temporary example, deleted): text 507 reads the new words; Kingdom Key's Strength 3 becomes 9, Magic and AP kept | PASS |
| Scripted runs on the synthetic mods folder (`KH2RW_CREATOR_KEYS`, now with `go:`, `drop:`, `palette`, `clear`, `undo`, `tab`): first run (game found by itself, the check passes, Library chosen); a conflict shown and its words; list view with order reasons; the palette narrowed; the profile menu; a made-up `.kh2mod` dropped, previewed and installed, `mods.json` written with it on and last; a Keyblade change made from New, Strength stepped, Before/After; a text found by search and changed, then undone; the history; Share's checklist completed (tag, note) and the export written to `exported` with only the project's files; a new profile with every mod off; a non-mod file dropped giving a problem card; the asset browser; Tab focus | PASS |
| Pictures of every place looked at | PASS |
| Play: the game started from the Workshop (test room or the profile's title), the running card, Reload changes, the log filling, a crash card | NOT RUN (a scripted run does not start the game; the path is T743's with its output kept) |
| The OS's own drag and drop onto the window; the file and folder pickers; sound; Windows' animation setting read; text at 130% | NOT RUN |
| A person at the mouse and keyboard; another window shape; Linux | NOT RUN |

## Uncertainty

- Whether the rewrite's game uses every item-table number a Keyblade recipe changes (Strength, Magic, AP, ability)
  in a fight was not looked at here; the change reaches the file the game reads, by OpenKH's own rule.
- Text recipes change English only (`msg/us`).
- Windows' "Animation effects" is read from `MinAnimate`, which that switch sets with the client-area animations.
- "Reload changes" restarts the game: the game reads mods only as it starts.

## Verdict

PASS for what is listed as PASS; the rest NOT RUN, as listed.

## Next

A person's pass over the real window; Play from the Workshop watched once; the model viewer (needs the game's model
drawing in this window); share links and `mythril://` install (need hosting); other languages for text recipes.
