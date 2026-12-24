# T1286: debug menu round 3: windows of its own, move while open, fixes

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | owner report 2026-12-13 (round 3 of T1283/T1285: the right-click menu drawn wrong, no memory of where the menu was left, opacity not working and limited, spawn counts limited, the window cut off at the HUD area, duplicate growth abilities in the Abilities screen, "sometimes the game won't let me attack"; asked for: sub-windows, max growth on Quick, stopping enemy spawns, hiding HUD parts, moving while the menu is open). The owner's answers came through the project thread: some pages slide open, some open as their own window; Sora moves while the menu is open; any spawn count, with a warning; the duplicates are in the pause menu's Abilities; the owner plays on a controller. A development aid, not part of the original game; no gameplay gate moves. |
| **Owner** | debug menu thread, 2026-12-13. |
| **Prerequisites** | T1283 (the window), T1285 (themes, views), T420 HUD canvas, T707 window-sized canvas. |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at the run (source manifest 02, arena config 07). |

## What each reported problem was

- Right-click menu: it was drawn into the window's own two batches (all
  shapes, then all text), so every row's text landed on top of the popup,
  and its width was fixed at 112 units, too narrow for "Unpin from Quick".
  Now it is its own two draws after the window, solid (not faded by the
  window's opacity), with a drop shadow, sized to its longest line, kept on
  the screen, and it takes the keys (Up/Down, Enter, Esc) as well as the
  mouse.
- Opacity: the window's frame was a filled rectangle of the border colour
  under the see-through body, so lowering the opacity showed the border
  colour, not the game. The frame is an outline now; the body, side and
  title bar fade (the title bar never below 35%, so it can be found).
  Any whole percent 0..100 (Left/Right by 5, or type it and press Enter).
- Clipping: the HUD canvas was the 16:9 picture's size, so on a wider
  window the menu could not go past the picture's sides, and the window's
  moves were held to the picture. The canvas now reaches the whole view
  (`hud_canvas::wide_canvas_size`, `screen_compose::resize_hud`; the HUD
  itself stays in the middle), and the window keeps 60 units on the screen
  to grab it back.
- Memory: the place was saved, but the page always reset to Quick
  (Settings' "Open on the last page" was off by default). Now on by default
  under a new name ("Open where I left it"), and the page, its cursor and
  its first shown row are saved in `debug_menu.json` on every close, so the
  next launch opens there too. The saved place is no longer squeezed into
  the 16:9 picture at load.
- Duplicate growth abilities: `Forms::add_exp` gives Sora a growth tier by
  replacing the tier below it, and the first tier by filling an empty slot.
  The sandbox (and Unlock everything) already gives Sora the top tier, so
  every form level-up from Unlock everything's form EXP (or Drive play)
  added a second, lower copy (High Jump LV3 and LV2, and so on). Now
  (`forms::grow_sora`) a Sora holding the family at that tier or above gets
  nothing, one holding a lower tier has it raised in place, and
  `forms::merge_growth` folds any family held twice into one slot at its
  highest tier (equipped if any copy was) when a save loads and after
  Unlock everything. [test-room carry-over: in the real game Sora never
  holds a family before its first form level.]
- "Can't attack": a won mission sets `battle_rules.battle_won`, which turns
  off every decide press (Attack, Magic, Items, Drive) as the exe's won
  state does, but nothing cleared it except launching the game, so after
  any won fight (a boss, a Coliseum round, Defeat all in a boss fight) the
  commands stayed dead in every room. It is now cleared with each area load
  and when the debug menu spawns or brings back enemies. A script's menu
  locks (`event_layer_off`, `lock_group`) are cleared with the area load
  too. Noclip (pinned on Quick) also takes attacks by design; the screen
  now names it while the menu is closed, with the free camera, frozen time
  and stopped spawns. Checked and ruled out: a stuck held button (the pad
  word is re-read each frame), the menu keeping the pad after closing.
- "(a?) axel": Spawn again turned the game's own name bytes into plain
  lower-case text and back. The row shows the bytes as the Enemies list
  does; notices keep their capitals.

## What was added

- Windows of their own (`debug_menu/panes.rs`, new): World events, Menu
  flags, a world's rooms (warp list), Game values, Change body, an object
  type's spawn list and a theme colour open in a window of their own;
  other pages slide open in the menu. Each window has the menu's title bar
  (minimize, fill, close), moves and resizes, has no tabs, closes with Esc
  or Back on its first page, and keeps its place in `debug_menu.json`.
  Several can be open; a click brings one to the front and gives it the
  keys. Right-click: "Open in its own window" / "Open here instead" on a
  row that opens a page (remembered), "This page in its own window" in the
  menu (any page or tab, e.g. Enemies or Items), "Dock back into the
  menu" in a window.
- Move while the menu is open (Settings, on by default): the game reads the
  keys the menu does not use and only the sticks; no button reaches the
  game, so nothing the menu takes triggers an action. With it on, typing
  to search starts with / (or Ctrl+F, or a click on the search line), so
  WASD move Sora; Esc on an empty search gives the letters back.
- Quick: "Equip all growth abilities at MAX" (High Jump, Quick Run, Aerial
  Dodge, Glide, Dodge Roll at MAX in Sora's own slots, equipped, AP not
  counted; the Growth page steps through MAX too) and "Stop enemy spawns"
  (No / This room only / Everywhere; turning it on removes the fighters
  already there; room spawns, scripts' summons and crowds place none). Both
  join the default pins, and a saved pin list gets them once
  (`pins_version`).
- Tools > Hide HUD parts: command menu, HP/MP/Drive gauge, party faces,
  minimap, lock-on marker, reaction command and prompts, mission gauges and
  timers, room name and tutorial messages, enemy and boss HP bars, munny/EXP
  and item messages. Hide the HUD still hides everything.
- Spawn count: any number 1..999 (Left/Right by 1, or type it). More than
  50, or more than the free places, asks first ("This many enemies may
  slow the game or not all fit. Continue?", Yes/No), unless Settings' Warn
  before big spawns is off; a spawn says how many fit. Munny takes a typed
  amount too.

## Evidence

- Captures (private, outside the checkout):
  the private `debug-menu-20261213\run6` folder and later.
- Test aid pages (`KH2RW_DEBUG_MENU_PAGE`): 19 a window of its own (World
  events) beside Quick, 20 Settings at 35% opacity with its right-click
  menu, 21 Hide HUD parts with three parts hidden, 22 the window past the
  picture's left edge.

## Checks

- `cargo check -p main --locked`: PASS.
- `cargo clippy -p main -p player -p visual --all-targets --locked
  --no-deps -- -D warnings`: no finding in this task's files; two findings
  in other threads' uncommitted files (`room_simulate.rs:838`,
  `world_map/made.rs:222`) stop the run, as in T1285.
- `rustfmt --edition 2024` on this task's files.
- Tests: `cargo test -p main --locked --lib -- pins_read_back
  window_layout_and_moves_stay_on_screen`: 2 passed.
- Release build of KH2RW: PASS.
- Unattended run run6 (pages 19-22, captures at ticks 120/200/280/360):
  a World Events window of its own beside the menu with its own title
  bar; Settings at 35% with the game showing through and the right-click
  menu solid, shadowed and over the rows; Hide HUD parts with the command
  menu, gauge and minimap gone from the field; the window held at the
  picture's left edge with its right part shown. PASS for those looks.

## Uncertainty

- The exe's own clear of the won state (DAT_142a11400 bit 1) is not
  traced; clearing it at the area load is a test-room choice.
- MAX growth on Sora: the abilities table has level-4 bits for every
  family; whether the installed game ever gives Sora a MAX tier is not
  checked (the dev inventory leaves it to the forms).
- Move while open was not driven with a real pad or keyboard in a run.

## Verdict

PASS at build, lint (own files), two tests and unattended-run level for
the looks above. NOT RUN: a person's hand test (mouse moves, child window
drag and raise, docking, move while open on a pad, typed numbers, the big
spawn question, stop spawns in a story room, max growth, a save with
duplicate growth loading merged, attacking after a won fight); a window
wider than 16:9 was not run.

## Next task

T1287 (none planned).
