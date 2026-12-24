# T1283: the debug menu as a window, with Quick pins and Tools

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | owner request 2026-12-13 (redo the F3 debug menu: names, layout, animation, a quick page, one-click enemy spawns, keyboard and mouse, a real window, no pause by default, a Settings page). Not part of the original game; no gameplay gate moves. |
| **Owner** | debug menu thread, 2026-12-13. |
| **Prerequisites** | the old F3 menu (T121 onward), T420 HUD canvas. |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at the run (source manifest 02, arena config 07). |

## What changed

- `debug_menu.rs` (rewritten) with `window.rs`, `prefs.rs`, `pages.rs`,
  `tools.rs` and `draw.rs` (new): the menu is a window on the HUD canvas.
  - Window: drag the title to move, edges and corners to resize (the mouse
    cursor changes over them), minimize to a title chip, fill the screen
    and restore (button or double-click on the title), close (X, same as
    F3). Kept on the screen; at least 200 x 140 layout units.
  - Input: the keyboard and pad as before (arrows, Enter, Esc/Backspace,
    Tab/Shift+Tab, PgUp/PgDn/Home/End, typing searches), plus the mouse:
    hover, click, the wheel, `<`/`>` on value rows, a right-click menu
    (Use, Less, More, Pin/Unpin, Move up/down). The menu has the keys when
    it opens; a click outside gives them to the game, a click on the window
    takes them back (pad: View/Select swaps). While it has them Sora stands
    (neutral pad); while the mouse is over it the camera does not turn and
    clicks do not attack.
  - No pause by default: `camp_menu::field_running` and
    `mod_hooks::FieldMenus` ask `DebugMenu::holds_field`, true only with
    Settings → Pause the game while open (or in an unattended run). With
    pause on, warps, form and body changes close the menu so they play out.
  - Tabs down the side: Quick, Player, Party, Enemies, Items, Tools, World,
    Models, Settings, Help.
    - Quick: pinned rows (star on hover, Ctrl+P, right-click), reordered by
      dragging, Ctrl+Up/Down or the right-click menu, Delete unpins. A pin is
      the row of its own page. 14 default pins (Restore, Invincible, One-hit
      kills, Infinite MP, Infinite Drive, Defeat all, Spawn again, Remove
      all spawned, Level up, Game speed, Freeze time, Free camera, Reload
      this room, Unlock everything).
    - Enemies: one click spawns by name (How many: 1-50), grouped
      Heartless / Nobodies / Bosses / Other enemies, sorted, model code in
      the footer; a spawn turns its AI on where `enemy_battle::supported`.
      Spawn again, Defeat all, Bring them back, Remove all spawned, Spawned.
    - Items: one list under plain kind headings (Battle items, Keyblades,
      Donald's staffs ... Reports), Fill every item.
    - Tools (new): Invincible, One-hit kills (new `debug_config` switch, Sora's
      hits), Infinite MP, Infinite Drive (gauge, form and
      summon time kept full), Infinite items, Free growth abilities, Enemies
      frozen, damage/EXP percents, Button turbo; Game speed 0.1x-3x, Freeze
      time (pauses `Time<Virtual>`), Step one frame, Play time; Free camera
      (WASD, E/Space up, Q down, mouse, Shift fast, Ctrl slow; Sora stands),
      Move Sora to the camera, Field of view 50-175 %, Hide the HUD; Move
      speed, Jump height 50-600 % (PRTY's jump and High Jump's rows, kept
      through form changes); views: collision and push shapes, Enemy HP bars
      (Scan), position readout, performance overlay; Game values; Reset
      every tool.
    - Settings (new, saved in the data folder's `debug_menu.json`, never
      read or written by an unattended run): Pause the game while open
      (off), Open on the last page, Menu sounds, Opacity, Text and row size,
      Remember place and size, Reset the window, Put back the first pins,
      Unpin everything.
  - Merged and removed: the Sora/Enemies/Warp/System tabs, Config (into
    Tools), Items by category and By icon (one Items list), Outfits +
    Capture (one Change body page; Drive form objects stay on Drive forms),
    Friend + member outfits (one body page per member under Party), the
    battle-enemy rows (Defeat all / Bring them back cover them), Summon
    rosters (Enemies), Free ability action (the switch only). Code names
    became plain names (OBJENTRY types, Tuning blocks, model codes moved to
    the footer).
  - Motion: open and close fade and scale (0.14 s / 0.10 s), pages slide,
    the cursor bar and the tab bar follow, the window eases between
    places, the inside fades in as it grows.
- `room_input.rs`, `camp_menu.rs`, `mod_hooks.rs`, `room_camera.rs`,
  `room_hud.rs`: the input, pause, free camera / field of view, Hide the
  HUD and readout hooks above.
- `enemy_gallery.rs`: `queue_fighter` (a spawn that turns its AI on),
  `defeat_all`.
- `player::debug_config`: `ONE_HIT_KILLS`.
- `docs/controls.md`: the F3 lines.
- Test aid: `KH2RW_DEBUG_MENU_PAGE=<tick>:<page>[,..]` shows tour pages in
  an unattended run for captures.

## Evidence

- Private runs (outside the checkout, `kh2-issues-out/debug-menu-20261213`):
  arena config 07, `KH2RW_DEBUG_MENU_PAGE`, 1280x720 captures.
  - run1 (800 frames): Quick, Player, Party, Enemies, Items, Models, World
    and Help pages drawn with the field running (Sora walked, attacked and
    levelled up under the window). Captures 5 and 6 came back 1x1 (the
    capture reader, not the menu; the log shows the ticks passed).
  - run2 (380 frames, exit 0): Tools, Party and Settings pages.
  - run3 (310 frames, exit 0) after a text fix: the font's ( ) [ ] < > ;
    now draw (encode_text leaves them out), and party headings drop
    OpenKH's "(P) " tag.

## Checks

- rustfmt on the changed files: PASS.
- cargo clippy -p main -p player --no-deps -D warnings: PASS for these
  files; the crate's run fails on two lints in other sessions' uncommitted
  files (room_simulate.rs, world_map/made.rs), as in T1280/T1281.
- cargo test -p main window_layout_and_moves_stay_on_screen pins_read_back:
  PASS (2 tests). The full suite was not run (project rule).
- Release build (tools/Build-Launcher.ps1): PASS (cargo build --release -p main, then the launcher script).

## Skipped tools and why

- Noclip/fly for Sora: the player controller has no collision-off path;
  the free camera covers looking around, and Move Sora to the camera places
  him.
- Enemies ignore Sora: each enemy script picks its own target; no shared
  switch without changes to the script VM.
- Limit and summon recharge: the game has no separate recharge gauges; a
  Limit costs MP (Infinite MP covers it) and summons use the Drive gauge
  (Infinite Drive covers it).
- Trigger zones, attack hitboxes and hurtboxes, damage numbers, an FPS
  graph: no drawer exists for them; the collision overlay shows floors,
  walls and push bodies, the performance overlay shows numbers.

## Uncertainty / left

- Menu timings and colours are the rewrite's own choice, not the game's.
- A person's hand test of the mouse (drag, resize, pins), the free camera
  and the pad's focus swap NOT RUN; the unattended runs show the pages and
  that the field runs under the window, not the mouse.
- Party member names come from OpenKH's object names; guests' Change body
  pages are titled "Party member".

## Verdict

PASS at build, lint (own files), the two tests and unattended-run level; a person's hand test NOT RUN.

## Next

Owner's hand test; answers to the report's questions.
