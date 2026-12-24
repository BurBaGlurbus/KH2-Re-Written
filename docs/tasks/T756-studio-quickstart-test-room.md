# T756 — Mythril Studio quickstart, Home window, test room view and the Add menu

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-21. Ask (owner, through the coordinator): a new first-run quickstart (where the Steam KH2 1.5 + 2.5 install is, auto-detected and confirmed or browsed; where projects are saved; where exported projects go), then a very simple Home window (Create blank project, Open project, Recent projects, Settings); a blank project opens in the game's test room in 3D where the user flies around and edits things (example: whether Donald and Goofy are there when testing begins); friendly, simple, smooth animations; a top-bar Add listing what can be made (for now Items and Potions with a submenu of items including Keyblades, Abilities, Magic); the existing setup and path logic reused.

Scope: this step only; the Ability Builder is not started. Gate: none advanced; rewrite design (the original has no such tool). Prerequisites: T755. Build identity: branch `wip/creation-flow` from `9f0c656b`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: the session's scratch folder (Studio scripts `tour1.sh` to `tour4.sh` with
pictures `s0`..`s4`, `r0`..`r6`, `t5`, `h1`, `set`; the scratch projects folder `qs1`; the game capture `cap-noparty`).

## Changes

1. **Quickstart** (`creator_app/setup.rs`, rewritten). One card, three steps: Your game (found installs or Browse;
   Next starts `launcher::start_check`, shows its progress beside Browse and goes on when it passes; "Go on without
   it" only after a check that did not pass), Projects, Exports (each a path card and Change, a folder dialog).
   Finish keeps the folders in the Studio's settings (`Store::projects_dir`, `exports_dir`, `quickstart_done`); the
   game's folder is saved by the check in the launcher's own settings, as before. A Studio set up before T756 shows
   the quickstart once (`quickstart_done` is new). Detection, the check and the settings files are the launcher's
   (`install::detect_installs`, `find_game_below`, `start_check`, `load_settings`/`save_settings`); nothing was
   copied.
2. **Folders.** The projects folder is the Studio's `mods_dir` (the mods folder unless one was chosen; a test's
   `KH2RW_MODS_DIR` comes first). `actions::exports_dir` is where Export writes. Settings has both with Change;
   projects already made are not moved.
3. **Home** (`creator_app/home.rs`, rewritten): a whole window with Create blank project, Open project (a folder
   dialog, any folder with a `mod.json`), Settings and the recent projects. The night-sky hero and the quick-link
   cards are gone; the links are a line of text.
4. **Test room view** (`creator_app/room_view.rs`, new): the arena, Sora, Donald, Goofy and the Shadow, a flying
   camera, name tags, a panel with the party switches, Play and Add. A blank project opens in it (no type picker);
   the list of a project's things is under Things.
5. **Party switches reach the game.** `room_view::party_env` gives Play's start (`actions::start_game`) the
   `KH2RW_PARTY` list of the project's `mod.json` `test_room`. No game code changed: the test room's own reader
   takes the list.
6. **Add** in the ribbon, the sidebar and the room's panel: Items and potions (submenu, `flow::create_like` makes
   the item from the game's item of that name), Abilities, Magic.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --bin KH2RWCreatorKit --locked -- -D warnings` | PASS |
| `the_party_list_follows_the_test_room` (synthetic `mod.json`: nothing given with both in, one name with one out, a list of no names with both out; the camera looks where pointed, a point ahead lands mid-picture) | PASS |
| Studio script from an empty folder (1600 x 900): quickstart step 1 with the found install, Next (check passed, step 2), step 3, Finish, Home, Create blank project, the name asked, the test room with all four and the panel | PASS (pictures `s0`..`s4`) |
| Studio script on that project: both switches off (models and tags gone, rows "Left out", `mod.json` holds `test_room`), Add menu, Items and potions submenu, Potion (a "New Potion" item made and its steps opened) | PASS (pictures `r1`..`r4`) |
| A second Studio start on that project shows the room without Donald and Goofy; Home lists the project; Settings shows the two folders with Change | FAIL first for the room (the view read the switches only on mouse input), PASS after the fix (read in the view's own system; pictures `h1`, `r6`, `set`) |
| The game's test room with `KH2RW_PARTY=,` (debug build, 260 frames, capture at 200) | PASS: Sora alone, no member faces on the HUD, exit 0 |
| Play pressed in the Studio with both switches off (scripted, `--frames 400`) | PASS: the game ran and closed with no error card. An earlier scripted run with a `--log` path failed with "os error 123"; the same arguments by hand showed the shell had rewritten the path, not the Studio |
| Flying by hand (drag, W A S D, Q E, Shift, wheel), a click on someone in the room, the folder dialogs, Open project on a folder, Settings' Change buttons, the slide and rise animations seen moving | NOT RUN (a scripted run does not pass through the mouse and key input) |
| Release build (`tools/Build-CreatorTools.ps1` in the owner's clone, after the branch was moved there) | PASS (`target\release\Mythril Studio.exe`) |
| Full test suite (by instruction) | NOT RUN |

## Round 2: the owner's answers (2026-11-21)

Answers to the quickstart questions: the folders default to Documents\Mythril Studio; step 1 also preloads the
game's files after the check; Home and its recent list as built; the test is always the test room and its enemy a
Shadow with endless health; the Add menu's first entry is "Items" (field items, Keyblades, armor, accessories and
such); the top bar is kept.

1. **Folders.** The first quickstart offers `Mythril Studio\Projects` and `Mythril Studio\Exports` in the user's
   Documents (`workshop::documents_dir`: the shell's `Personal` folder, which may be inside OneDrive; a test's
   `KH2RW_MODS_DIR` and a later quickstart keep the folders in use). Projects made before stay where they are, so
   the Studio now remembers the projects opened last from any folder (`Store::recent`, seeded with the last
   project) and Home lists those first.
2. **Preload.** After the check passes, `actions::start_preload` starts the launcher's `preload::start` on the
   checked folder; the game step waits for it (Next goes on at once) and its progress shows on the card, at Home
   and in the status bar. Every later start preloads in the background unless the launcher's Preload setting is
   off; a scripted run does not.
3. **Endless Shadow.** `Shadow::endless` (game): HP back to full when a hit takes it to 0, nothing else changed.
   The test room sets it from `KH2RW_ENDLESS_SHADOW`, which the Studio's Play gives the game.
4. **Items.** `actions::ADD_ITEMS`: Field item, Keyblade, Staff, Shield, Armor, Accessory, each an `ItemStart`
   (the item kind, the game's item to start from, the new one's name) for `flow::starter_like`.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `project_list_duplicate_rename_delete` (now also: opened projects first from any folder, a missing one left out; the shell's Documents line read and its `%NAME%`s filled) and `the_party_list_follows_the_test_room` | PASS |
| Studio script from an empty folder: Next on the game step shows "Preloading the game's files 4%" on the card and "Reading them ahead" beside Browse; the step went on by itself when the preload ended ("Preloaded 15.15 GiB in 32.8 s"); Home; a blank project; Add shows Items, Abilities, Magic; Items shows the six kinds | PASS (pictures `p0`..`p2`, `i0`, `i1`, `a0`, `a1`) |
| One of each item kind made from the list (New Item from Potion, New Keyblade from Kingdom Key, New Staff, New Shield, New Armor, New Accessory), then `kh2create check` on the project | PASS ("The mod is good") |
| The game's growth tour (debug build) with and without `KH2RW_ENDLESS_SHADOW` | PASS: without it the Shadow's HP reaches 0, act Dead, 2 kills counted; with it HP goes 10, 5, 2 and back to 10, no Dead act, no kill |
| The Documents default seen on the quickstart's card (a run with the Studio's real settings folder would rewrite the owner's saved window place) | NOT RUN; the shell's line on this PC was read by hand |
| A new staff, shield, armor or accessory worn in the game; the endless Shadow hit by a person | NOT RUN |

## Uncertainty

- The room's people stand still (their first motion's first frame); Sora holds no Keyblade there.
- The switches change only the Studio's Play. A game started another way keeps Donald and Goofy.
- Changing the projects folder does not move projects; ones in the old folder leave the list until opened by folder
  (after that Home's recent list keeps them).
- The preload reads about 15 GB on this PC at every Studio start (half a minute here with the files already in
  memory; a cold start was not timed).
- `test_room` travels in an exported `.kh2mod` (the game reads past it).

Verdict: PASS for the rows above; NOT RUN rows stay open. Next: the owner's answers on the quickstart, then the
Ability Builder (not started).
