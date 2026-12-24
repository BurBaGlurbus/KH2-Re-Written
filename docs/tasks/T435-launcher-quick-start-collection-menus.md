# T435 — Launcher quick start, preloading and the 1.5+2.5 menus

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("when first opening the launcher it should go through a quickstart setting the game folder by opening a file explorer, asking if you want to preload all assets for less lag. and it should use the 1.5+2.5 menus and sfx and style extract those using ghidra 1:1."). Gate: P30 presentation; no gameplay gate moves. Prerequisites: T100 (one launcher), T433 (one window, the loading path). Build: local `main` from `53fb83e`; package 0.1.2, Rust 1.99.0 Windows MSVC, Bevy 0.19.1. Source: the selected Steam KH 1.5+2.5 install, only read; the launcher's art and sounds are read from it at run time and never stored.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\launcher-menu-20261107\` (`launcher-menu-spec.md` §1–§6, `pseudocode\` decompiles, probes `scripts\l2d.py`, `scd.py`, `ctd2.py`, `l2dcheck.py`, the plain headless Ghidra 12.1.4 project `ghidra-launcher` of `KINGDOM HEARTS HD 1.5+2.5 Launcher.exe`); launcher captures in the session scratchpad and `%USERPROFILE%\kh2-launcher-out\`.

## What the original does [launcher-menu-20261107]

- The collection launcher draws its settings menu and first-run menu from `Image/SettingMenu.hed/.pkg`, keyed by the MD5 of each path (`<lang>/l2d/setting_1525.l2d`, `<lang>/l2d/initialsetting.l2d`, `<lang>/font/menufont.inf/.cod/.tm2`, `sound/se7777.win32.scd`; `uk` is English). The KHC launcher's "English" layout (entry 74) was in fact `jp/`.
- L2D (`L2D@0500`, loaders 0x140139200 / 0x140142ad0, evaluation 0x14013e720): packs of sprites, parts, groups and sequences (eight anims of keyed layers: 12 channels, linear / Bezier / wave / hold), and layouts of nodes addressed by id; 960 × 540 logical units centred on the screen. Layer 0 of an anim is the root of the others; node blocks compose down the parent chain; one clock per node, +1 per update, loop counts hold / wrap.
- Sounds (`SslSePlay` 0x140184650): the settings and first-run menus play bank 7777 — 1 CLICK on every cursor move, 2 OK on decide, 3 OPEN for a window, 4 Cancel on back and "No", 5 Beep when refused; volume from the bank's sound table. The earlier length-based guess (cursor 7, decide 2, back 3, refused 4) was wrong.
- Lists (0x140164710): repeat after 20 updates, then every 4; wrapping past an end needs a new press. Light cursor (CLightCursor): glides 30 updates, `1 − (1 − t/30)^2.5`, at a row + (196, −10). Menu font: 32 × 32 cells, advance `width × size / 32 + 1`, line gap 6.
- Art alpha is stored PS2-style (0x80 opaque); colour bytes 0x80 = 1.0.

## Changes

| Change | Where |
|---|---|
| First launch opens the quick start: step 1 the game folder (the Steam install found, or File Explorer's own folder picker; the folder is checked against the supported build and a refused one says why), step 2 "Preload all assets for less lag?" Yes / No. A folder chosen before this asks step 2 once | `launcher.rs` (`Screen::Pick` with `quick`, `Screen::Ask`, `Action::PickFolder`, `SetPreload`), `launcher/folder_dialog.rs` |
| Settings: hold Shift while the game starts (or `KH2RW_SETTINGS`): Start the game, Game folder, Preload all assets ON/OFF, Controls, Quick start, Quit; also a Settings row on the developer test list | `launcher.rs` (`Screen::Settings`, `settings_key_held`), `audio::memory::shift_held` |
| Preloading: with it on, before the title the launcher reads every file the six KH2 packages hold once (the copy the game reads of each name, package by package, 4 MiB reads), with a progress bar and Skip; the bytes stay in the system's file cache, not in the game's memory; a PC with less memory reads what fits beside the game (physical memory − 6 GiB). In the room every Drive form's kit is built ahead, one at a time | `source/main/src/preload.rs`, `test_room::simulate`, `audio::memory::physical_memory`, `launcher.rs` (`Screen::Preloading`, `begin`) |
| L2D reader, sequence player and the menu font reader, with synthetic-byte tests | `source/data/src/l2d.rs`, `l2d_play.rs`, `menu_font.rs`, `tim2.rs` |
| The launcher's screens in the install's own menus: the quick start on the first-run menu (layout 1: title band node 2, panel node 10, rows 21/23/25 sequence 105, Yes/No 31/33 sequence 107, help node 35, key help node 3, finger sequence 104); every other screen on the settings menu (layout 100 background and band, layout 150 frame and panel with their 19/16-frame appear, divider node 181, description node 182, the row button sequence 210 at the rows' anchors, the light cursor sequence 101); text in the menu font; bank 7777's sounds. Before a folder is chosen (no art) the plain look stays | `launcher/collection_menu.rs`, `launcher/menu_screens.rs` |
| List keys repeat after 20 updates then every 4; a held key stops at the list's ends | `launcher.rs` (`read_input`, `move_cursor`) |
| `KH2RW_LAUNCHER_SHOT_AT=<s>` saves a launcher capture by itself after that long on a screen | `launcher.rs` (`screenshot`) |

Launcher design, not the original's: the quick start's wording and its two steps (the original's first run asks one question, the keyboard layout); the folder picker; preloading; the Settings rows; the right-hand panel's text, progress bar and controls table; more than seven rows with a scroll; the finger's place beside a row; the menu font's outline pass offset (the edge pass is traced, its offsets are not); the font sheet's colour taken PS2-style like its alpha.

## Checks

| Check | Group | Verdict |
|---|---|---|
| `cargo fmt --all --check` | Agent | PASS for this change's files (another thread's untracked `source/data/examples/reaction_inventory.rs` differs) |
| `cargo clippy --all-targets --locked -- -D warnings` | Agent | PASS |
| `cargo test --locked` | Agent | PASS |
| `build.bat` (release, Skate 3: `tools\Build-Launcher.ps1 -Skate3`) | Agent | PASS: only `KH2RW Launcher.exe` left; its Settings capture matches the debug one |
| L2D reader against the installed files (`initialsetting` 1 pack, 2 layouts, 28 nodes, 13 texts; `setting_1525` 4 packs, 21 layouts, 118 nodes, 44 texts; `launcher.l2d` 5 packs, 15 layouts) | Local | PASS: the counts match the Ghidra probe |
| Offline render of `initialsetting` layout 1 and `setting_1525` layouts 100/150 | Local | PASS: the first-run window and the settings page draw as the art intends |
| Launcher captures: first launch (plain), quick start step 2, Settings, preloading, developer test list | Local | PASS |
| The open animation (frame slide and fade) seen mid-way | Local | NOT RUN: captures before the art loads show the hold on black |
| The folder picker opened and a folder chosen by hand | Local | NOT RUN (needs a person at the PC) |
| The sounds by ear | Local | NOT RUN |
| Hitches with preloading on vs off in play | Local | NOT RUN |

## Feedback round (2026-11-07, burba)

burba: "i dont need all that empty space and left and right dont work its controlled by up and down which makes no sense, and theres no sfx which i asked to be included, also before this screen it needs to ask you to locate your location of the game for the first time".

| Finding | Cause | Change |
|---|---|---|
| No sound at all | Every stream of `sound/se7777.win32.scd` is codec 1, plain 16-bit PCM [installed-build observation: 8 streams, 48 kHz stereo]; `data::scd` decoded only MS-ADPCM (12) and Vorbis (6), and the launcher dropped the error, so it held no clips (KHC's se0000 is MS-ADPCM, so its launcher had sound) | `data::scd` decodes codec 1; the launcher logs how many menu sounds loaded and why one did not; `KH2RW_MENU_SOUND_LOG` logs each sound played and the mixer's output peak (`audio::Mixer::take_peak`) |
| Empty space | The first-run panel was drawn whole (351 units tall) | The window is built from the panel's own header, gradient and foot (texel rows 94/202/591/796), the gradient only as tall as its content; band and window centred |
| Left / Right did nothing on Yes / No | Lists moved on up / down only | Side-by-side choices move with left / right (arrows, A / D, d-pad, left stick); up / down leave them; the Settings Preload row changes with left / right |
| No folder step before the preload question | A folder remembered from before the quick start skipped step 1 | `Settings::quick_start` (version 1): an older or missing one runs the whole quick start from the folder step, the remembered or found folder offered first ("Use the folder found", "Choose a folder", "Quit"); that folder is checked quietly first so step 1 already has the install's menus and sounds. burba's `launcher.json` has no `quick_start`, so the next launch starts at step 1 |

| Check | Group | Verdict |
|---|---|---|
| se7777 sounds 1-5 decode, non-silent (peaks 12282, 17910, 10019, 8233, 8862) | Local | PASS |
| A run with burba's kind of settings (folder remembered, preload answered, no quick start version): step 1 first, Enter → step 2 with the OK sound (output peak 14328), Right → No with the cursor sound (output peak 8596) | Local | PASS (`KH2RW_LAUNCHER_PRESS=enter,right`) |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | Agent | PASS |
| The sounds heard through speakers | Local | NOT RUN (output samples checked, not by ear) |

## Uncertainty

- How the original's shaders scale vertex and font bytes is not traced; sprites use corner byte / 128, font texels are widened like the art's alpha [inference].
- The finger's place beside a row, the light cursor on the first-run menu, and the text outline offsets are not traced.
- Preloading warms the file cache; decode work on first use (effects, models) is unchanged except the Drive forms.

## Verdict

PARTIAL: the quick start, Settings, preloading and the install's own menus are built and seen; the folder picker by hand, the sounds by ear and a hitch measurement are not run.

## Next

burba's look and ear; a hitch comparison with preloading on and off; the game-select screen (`Mare.pkg` `launcher.l2d`) if the launcher should open on it.
