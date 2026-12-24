# T1301 — Debug menu: the Enemies window with a model preview, and spawn options

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1301 |
| **Gate** | none (a development aid, not part of the original game; no gameplay gate moves) |
| **Owner** | Claude (project thread, owner's ask 2026-12-14) |
| **Prerequisites** | T1283 (the debug menu as a window), T1285 (themes, views, Enemies ignore Sora), T1286 (windows of its own), T1197 (enemy names), T432 (`enemy_prepare`) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at the run (source manifest 02, arena config 07); rewrite on local `main` |

Private evidence (outside the checkout): the runs `run-t1301b` (bind pose) and `run-t1301c` (posed), each with its two captures, run log and console output, in the pass's run folder `debug-menu-20261214`.

## The ask

The owner (2026-12-14): the F3 menu's Enemies section should be more useful: a separate window, showing the model of the Heartless you are about to spawn before spawning, and options to make the spawn have infinite health and not attack back.

## What was built

- **Enemies in its own window.** The Enemies tab now opens as a window of its own by default (`DebugMenu::opens_as_window`), with the sub-window system of T1286: it moves, resizes, minimizes, fills, closes, keeps its place in `debug_menu.json`, and can be docked back from the right-click menu ("Dock back into the menu"), or from the menu's own Enemies tab ("Show the enemies in this menu"). A first opening is 470 x 340 units, beside the menu or at the screen's right edge. While Enemies is in its own window, the menu's Enemies tab shows two rows: "Open the Enemies window" and "Show the enemies in this menu". A click on the tab, or L1/R1 onto it, opens the window (or brings it forward) with the keys.
- **Model preview pane** (`debug_menu/preview.rs`, `window::Layout::with_preview`). The Enemies page holds a pane beside its rows (a body 330 units wide or more), or above them in a narrower window. It shows the enemy under the mouse, else the one under the cursor, else the last one shown, with its name (the game's own name bytes, as the list) and a note line ("Loading...", "Drag to turn it", "No idle motion: its first pose", "No model for it in the install", "Its model could not be shown").
  - The model is read off the main thread with the spawn's own reader (`enemy_prepare::kind`), once the cursor has rested on a row for 0.12 s, so scrolling the list reads nothing. The last six read enemies are kept while the window is open.
  - It is drawn alone by a camera of its own (render layer 28) into a 512 x 512 picture, framed on the box of its first pose, and laid over the HUD in the pane (`screen_compose::compose_2d` → `Preview::compose`). It plays its idle motion (the script's `idle` action, else the set's `A000`, else the set's motions in slot order, the first that decodes and poses; none: its bind pose, and the run log says why), turns slowly, and a mouse drag over the picture turns it by hand (the slow turn resumes 2.5 s later).
  - The picture is not drawn while the window opens, closes, is minimized, or while another of the menu's windows or a right-click menu covers it.
  - Two seconds after the window closes or leaves the page, the model, its camera and the kept enemies are dropped (the picture's 1 MiB image stays: the 2D layer keeps its sheets).
- **Spawn options** (rows under "Spawn", switches, saved in `debug_menu.json` as `spawn_infinite_health` and `spawn_no_attacks`, pinnable to Quick):
  - *Infinite health:* each enemy spawned while it is on keeps `SpawnRules::endless_hp`. Before any hit of a tick lands, its HP is set back to its maximum, and a script enemy's pool 0 floor is held at 1 or more (`ScriptBrain::hold_hp`), so the engine's own HP change (FUN_140431140's floor) stops a killing hit at 1. Hits land, react and show damage numbers. Defeat all still defeats it (that path sets the HP to 0 directly).
  - *Doesn't attack back:* each enemy spawned while it is on keeps `SpawnRules::harmless`. Its AI is given Sora far above itself, as "Enemies ignore Sora" does for every enemy (`SpawnRules::sora_for_ai`). Its attack windows, gun shots and direct strikes reach no one (Sora or the party); its script's strike queue is still emptied. It still moves, idles and takes hits.
  - The options are taken per enemy at its spawn (`GalleryActor::rules` → `BattleActor::rules`), so only enemies spawned with them on are affected. Spawn again uses the options as they are at that moment.
- Test aid: `KH2RW_DEBUG_MENU_PAGE` page 23 opens the Enemies window with its cursor on a Heartless.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main --locked` (and the release build) | PASS |
| `cargo clippy -p main --all-targets --locked --no-deps -- -D warnings` | No finding in this task's files. The crate does not pass as a whole: four findings in other files (`boss.rs`, `reaction_command.rs`, and two files other work has open, `room_simulate.rs`, `world_map/made.rs`) |
| `rustfmt --edition 2024` on this task's files | PASS |
| Tests: `window_layout_and_moves_stay_on_screen` (with the preview pane's shapes), `spawn_options_reach_the_spawn` (new) | PASS (2 passed). The full suite NOT RUN (by the project's rule) |
| Release build (`tools\Build-Launcher.ps1`) | PASS |
| Unattended run, `KH2RW_DEBUG_MENU_PAGE=100:23`, arena config 07, captures at 200 and 300 | PASS: the Enemies window opens beside the menu with its cursor on Aerial Viking; the pane shows the model posed and moving between the two captures, with its name and "Drag to turn it". The first run showed the bind pose ("No idle motion"): the reader then tried only the `idle` action and `A000`; it now goes on through the set's motions |
| Spawn with Infinite health / Doesn't attack back in a run | NOT RUN (a person's test; the options' plumbing is covered by the unit test only) |
| A person's hand test (drag, hover, docking, windows over the picture) | NOT RUN |

## Uncertainty

- [R] The hand ports (Shadow, Dusk, Soldier brains) only refill: a single hit of their whole HP or more (One-hit kills) still defeats them. Script enemies cannot reach 0 from a hit.
- [R] A script that sets its own pool floor (1:231) back to 0 during a tick could let one hit kill it before the next refill.
- [R] Attacks made by objects the enemy's script makes (thrown objects with their own attacks, effects with attack shapes) are not all gated by "Doesn't attack back"; with its AI looking far above, those are rarely started.
- [I] The preview models face the camera at yaw 0 (the journal's camera stands the same way).
- [I] For Aerial Viking the motion shown is the first of the set that poses, not one the script names `idle`; which slot it is was not logged. Other enemies were not looked at.
- The picture is drawn over the HUD canvas, so it is hidden, not cut, when another of the menu's windows overlaps it.

## Verdict

PASS at build, unit and unattended-run level for the window and its model picture. The spawn options and the window's mouse use by a person NOT RUN.

## Next

T1302: by the owner's order the Enemies window is gone; the model preview is a panel joined to the menu on every model page, and this task's preview camera, which froze the room's camera, is fixed there.
