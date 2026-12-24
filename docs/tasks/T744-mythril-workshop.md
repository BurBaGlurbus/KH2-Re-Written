# T744 — Mythril Workshop, then KH2 Mod Studio: the Creator Kit window as a mod maker

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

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

## Follow-up, 2026-11-20: KH2 Mod Studio, a mod maker only

burba, 00:46Z (via the coordinator): "i dont want this as a mod installer, i only want it as a mod maker". 00:47Z,
with a mockup ("follow this"): make it feel like a game-making studio built for KH2 modding, named KH2 Mod Studio:
a ribbon (Home, Model, Test, View, Plugins), a sidebar, a landing page of its own, an Explorer, Properties and an
Output, a blue accent, the KH2 logo and art from the user's install (never committed). Same branch, from
`4f680572`; package 0.1.2; Rust 1.99.0; Steam build 15194255, read only. Gate: none advanced; rewrite design.

Private evidence, outside Git: the session's scratch folder (`mods1` to `mods3`: synthetic mods folders the scripted
runs made projects in; `shots1` to `shots3`: the program's pictures; `title/`: the install's title pictures, dumped
once by a temporary example, deleted, to find the logo's parts).

### Removed

- Everything that managed or installed mods: the Library (mod cards with on/off switches, load order and dragging,
  conflict cards and winners, tag filters, health), profiles (the top bar's menu, profile codes, new, duplicate,
  rename, delete), installing a dropped or picked `.kh2mod` with "Add to current profile?", restore points, Verify
  and Repair, the "Your mods" card on Home, the status bar's mod warnings, and their palette entries. The code went
  with them: `creator_app/library.rs`, the Library, profile, fight, restore and install parts of `workshop.rs`, and
  their test (`profile_order_decides_fights_and_survives_its_code`).
- The game side of T744's load order: `mods.json`'s `order` and `mods::State::arrange` are reverted (`mods.rs`,
  `mods/screen.rs`, docs/mods.md), so the game is as before `b2d2bb8a`. Play does not need them: it copies the open
  project into a temporary mods folder of its own and points the game at it.
- The play log tool (the game's lines go to the Output) and the gold, midnight-blue and starfield look.

### Built

- `workshop.rs` is now the Studio's settings (`kh2-mod-studio.json`, reading an old `mythril-workshop.json` once)
  with the panels shown, and the user's projects: listed newest first with name, last edit, cover and parts;
  duplicated, renamed, deleted (moved to `.deleted-projects`). New test `project_list_duplicate_rename_delete`.
- `shell.rs`: the ribbon (every button wired to something real; gray when it cannot act; terrain, collisions and team
  test left out), the sidebar (logo, Home, New, Open and Recent projects, Plugins, Settings, About, the open
  project's parts), the docked panels with close buttons, the status bar. `creator_app.rs`: `Layout` (the centre, the
  Explorer over the Properties, the Output; Export and Settings as whole pages), the Explorer's tree (the project's
  parts, "later" parts, Game assets by kind with counts, a filter), ribbon and place script tokens
  (`ribbon:<tab>`, `go:<projects|plugins|about|tutorials|later>`).
- `home.rs` (landing page: hero, New and Open Project, Recent Projects with Continue, Quick Links), `projects.rs`
  (Projects page), `info_pages.rs` (Tutorials with five built-in guides, Plugins' honest empty state, About,
  "coming later" pages), `output.rs` (timestamped lines, All Messages and All Contexts menus, filter, Copy, Clear;
  the game's log routed in), `art.rs` (the logo and art read from the install at run time).
- `draw.rs` and `tools.rs` laid out in the new centre and docks; `theme.rs` dark charcoal with one blue;
  `actions.rs` with the new actions (projects, panels, Output, Check, Play from title, Duplicate and Delete of a
  part, docs and community links). `creator::game::Game::picture` decodes one of a file's PC pictures.
- First run: find the game, check it is clean, Make my first mod. Renamed: window title, `KH2 Mod Studio.exe`
  (build-creator-tools.bat, `tools/Build-CreatorTools.ps1`; earlier names removed from the output folder;
  `tools/Build-Launcher.ps1` leaves it alone), README, docs/creator-kit.md ("The window" rewritten).
- Coming later (pages, not built): character editing, Sora and party customization, the model viewer, Import 3D,
  enemy and boss configuration, abilities on their own, effects, audio, plugins.

### Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p main -p creator -p data --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --lib project_list_duplicate_rename_delete` (new) | PASS |
| Scripted runs (`KH2RW_CREATOR_KEYS`) on synthetic mods folders: Keyblade and attack projects made from the palette, the Model and Test tabs, Check into the Output, the landing page, Projects, Tutorials, a "coming later" page, About, Export; the logo and painting read from the install; pictures looked at | PASS |
| `build-creator-tools.bat` (release) in the creator clone | see the commit report |
| Play from the Studio (test room and title), Reload, the game's lines in the Output, a crash card | NOT RUN (a scripted run does not start the game) |
| Mouse clicks on every ribbon button, Duplicate, Rename and Delete of a project by hand, the panels closed and reset by hand, OS pickers, sound | NOT RUN |
| The Studio without the install found (plain-letter fallback) | NOT RUN |

### Uncertainty

- The logo's crop rectangles (heart, wordmark) were measured on this install's US title picture 7; another language
  or build may differ, and then the sidebar shows the plain letters only if the read fails, not if the picture moved.
- The Community link opens the repository named in the README; whether it is public was not checked.
- Output times are local time from Windows' offset, read once in the background (UTC for the first second).

### Verdict

PASS for what is listed as PASS; the rest NOT RUN, as listed.

### Next

A person's pass over the window and Play watched once; the "coming later" parts, the model viewer first; a plugin
system if wanted.
