# T1285: debug menu round 2: themes, colour motion, views, noclip, E3 names

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | owner request 2026-12-13 (round 2 of T1283: do what was left out, use the E3 debug-menu research, editable colours and themes with light and dark mode, colour animations and smoother use; keep the window where it was left, keep its size, guests by their names, more starting pins). A development aid, not part of the original game; no gameplay gate moves. |
| **Owner** | debug menu thread, 2026-12-13. |
| **Prerequisites** | T1283 (the window), T420 HUD canvas, `data::debug_names` (the install's `dbg/` files). |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at the run (source manifest 02, arena config 07). |

## What changed

- Themes (`debug_menu/theme.rs`, new): five colours a person can change
  (accent, background, panel, text, highlight); presets KH2 Blue (the
  first look, default), Dark, Light, Organization, Twilight, Crimson,
  Forest. Every colour the window draws is worked out from the five, and
  text on a pale bar turns dark, so a person's own colours stay readable.
  Settings > Look: Theme (page), Light or dark, Colour animations. The
  Theme page: preset (Left/Right), light or dark, the five colours (each
  with a swatch and its hex) opening a colour page (typed hex, Hue,
  Saturation, Brightness, Red, Green, Blue), My theme 1-3 (keep, use),
  Back to KH2 Blue. Saved in `debug_menu.json` (`theme`, `my_themes`,
  `colour_motion`). `draw.rs` lost its fixed colour constants.
- Colour motion (`DebugMenu::animate`, `draw.rs`), all off with Colour
  animations off: the row, tab and title-button glow fades in and out under
  the mouse (0.12 s); a used row flashes (0.35 s); the cursor bar's edge
  pulses slowly while the menu has the keys; On/Off rows are switches whose
  knob slides and whose track fills with the accent; a theme change
  cross-fades. The list eases to a scroll of a few rows (rows past the
  list's ends fade) whatever the setting.
- Views over the field (`debug_menu/overlay.rs`, new; Tools > Views, all
  pinnable): Hitboxes and hurtboxes (player-side attack volumes orange,
  enemies' live attack shapes red, Sora's body spheres blue, enemy target
  shapes yellow; read from `enemy_battle_hits` each battle tick only while
  on), Trigger zones (the area's object zones, box / cylinder / infinite,
  green), Damage numbers (each counted hit's damage rises and fades over
  its target, Sora's own in red), Enemy HP numbers (HP / max over each
  fighting enemy), Frame time graph (150 frames, 60/30 FPS lines, average
  FPS and ms). Shapes are projected through the room's own 3D camera in
  `hud_present`, so they follow the free camera too; they stay with Hide
  the HUD.
- Noclip (fly) and Fly speed (`player::debug_config::NOCLIP` / `FLY_SPEED`,
  `Player::tick_noclip`): Sora stands in his idle motion and moves along the
  stick through walls and floors, Jump held rises, Guard held sinks, at
  0-1000 % of his run speed (200 % at first); no gravity, knockback or collision.
- Enemies ignore Sora (`debug_config::ENEMIES_IGNORE`): each enemy's AI is
  given a place 50 000 units above itself for Sora, and `sora_takes_hit`
  counts none of their hits.
- World > World events (`dbg/worldflag.dbg` names; marks one as
  `trap_worldflag_set` does, says when the game holds it back) and Menu
  flags (the developers' names; set runs the link table, clear clears).
- Player > Munny (Left/Right by 1000) and Max out munny (999 999,
  `MUNNY_CAP`).
- Guests by their names (`bodies::member_name`): Party headings and body
  pages read Auron, Mulan, Aladdin, Jack Sparrow, Beast, Jack Skellington,
  Simba, Tron, Riku, Ping as well as Donald and Goofy; the body in use goes
  to the footer.
- Quick pins for a first run (20): adds Fill every item, Noclip, Enemies
  ignore Sora, Hide the HUD, Hitboxes, Boss fights (warps). A saved pin list
  is kept; Settings > Put back the first pins takes the new list.
- E3 names: rows that were in the original developer menu show its name
  small in the footer after any code ("E3 menu: ...").

## Where the names came from

- OpenKH's E3 2014 KH2FM+ debug menu notes (private copy
  `kh2-mods-out\openkh-dict\demo_debug.md`): STATUS, CAPTURE, FRIEND,
  MAPJUMP, LOCALSET, PROGRESS, SIGNAL, MISSION, ITEM, DEBUG DRAW,
  OBJENTRY (1/3/5/10/20/30/50 OBJ, LEAVE ALL), CONFIG > EDIT (movement
  speed, attack damage, EXP, Drive any time, infinite items, lobotomize
  AI, ONIOSHI = button turbo, FREE ABILITY), SYSTEM (GAME SPEED, PLAY
  TIME), MAP (free camera), TOZAWA (max munny).
- The install's `dbg/` files through `data::debug_names` (already read by
  T1283's pages): `worldflag.dbg` (World events, new here), the menu flag
  list (Menu flags, new here), `progress-*.dbg`, `localset-*.bin`,
  `mission-*.dbg`, `signal.bin`, `motion.bin`.
- Rewrite names, not the developers': Noclip, Fly speed, Enemies ignore
  Sora, One-hit kills, the views, the themes.

## Not done, and why

- The E3 menu's SAVERAM / CACHE BUFF / VSYNC / SHOW MODE, CHECK
  CACHEBUFFER, CASH SAVE: PS2 memory tools with nothing to show in the
  rewrite.
- The E3 menu's PLAYER/FRIEND overrides on MAPJUMP and the `member.bin`
  party settings: the rewrite's party loads from each area's own setting;
  not traced how the developers' override was applied.
- `test_entries` and `bonus_levels` from `dbg/`: Bonus levels already have
  their page (named by OpenKH's GET BONUS list); the test entries are not
  understood.
- Enemies ignore Sora leaves a party member's own targeting alone (the
  members fight on), and an enemy whose script reads Sora by another route
  than its brain's player place may still turn to him.

## Checks

- `cargo check -p main` and `cargo clippy -p main -p player --all-targets
  --locked --no-deps`: clean in this task's files; the two warnings left
  are in other threads' uncommitted files (`room_simulate.rs:838`,
  `world_map/made.rs:222`).
- rustfmt (edition 2024) on this task's files only.
- Tests (only the ones that cover the change): `theme_colours_round_trip`
  (new: every preset's JSON and HSV round trip, hex, light/dark, dark text
  on a pale highlight) and `pins_read_back` (the 20 first pins and the new
  actions read back). Both PASS (2 passed).
- `cargo build --locked --release -p main --bin KH2RW`: PASS.
- Unattended runs (captures and logs outside the checkout, private:
  `kh2-issues-out\debug-menu-20261213\run4`, `run5`), aids
  `KH2RW_DEBUG_MENU_PAGE`, `KH2RW_DEBUG_MENU_THEME`, `KH2RW_DEBUG_VIEWS`:
  - run4 (arena config 07, Light theme, all views, 420 frames, exit 0):
    Quick with the 20 pins and switches; Tools' lower half (Noclip, Fly
    speed, the views); Theme page; Accent's colour page; Party; World
    events (empty there: the arena loads no area, so no dbg names; the page
    now says "Needs a game room loaded"). Hitboxes drawn on Sora's
    body and the party's attacks; frame graph shown.
  - run5 (area-bb02-guest, Dark theme, all views, 430 frames, exit 0):
    Party reads Beast and Goofy; World events lists the 151 worldflag.dbg
    names (START marked); trigger zones drawn; frame graph at the top
    right; Quick shows "Reload this room" and "Boss fights" live.
  - Not seen in a capture: damage numbers rising (no counted hit landed in
    the capture frames), Enemy HP numbers (no fighting enemy in view),
    noclip flight and Enemies ignore Sora (need input), the colour motion
    itself (captures settle the motion).
- Pre-existing, not changed: the system font draws "00" with its outlines
  overlapping ("100%" looks like "10|0%"), as in T1283's captures.

## Verdict

PASS at build, lint (own files), two tests and unattended-run level for
the pages, themes, guest names, world events and the hitbox, zone and
graph views. NOT RUN: a person's hand test of noclip, Enemies ignore Sora,
damage and HP numbers, the colour editor's typing and the colour motion.

## Next

- A person's hand test of the items above.
