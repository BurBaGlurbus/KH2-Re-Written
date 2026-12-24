# T1302 — Debug menu: the model preview panel joined to the window, on every model page; the room camera stuck after the menu

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1302 |
| **Gate** | none (a development aid, not part of the original game; no gameplay gate moves) |
| **Owner** | Claude (project thread, owner's asks 2026-12-14 23:54 and 23:58) |
| **Prerequisites** | T1301 (the Enemies window, its model preview and the spawn options), T1286 (windows of its own), T1184 (`CameraOnly` leaves the model targets' cameras out) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at the run (source manifest 02, arena config 07); rewrite on local `main` |

Private evidence (outside the checkout): the runs `run-t1302-23` .. `run-t1302-26`, each with its captures, run log and console output, in the pass's run folder `debug-menu-20261214`.

## The asks

The owner, on T1301: going to the Enemies tab should not make another window; the 3D model should slide in from the right, joined to the debug window, so you see what it looks like; and this for any kind of model in the game you view or spawn. And: "sometimes after getting out of the debug menu it puts the camera at a fixed position".

## What was built

- **No Enemies window.** The Enemies tab is in the menu again (T1301's own-window default, its first size, the menu's two pointer rows and the "Show the enemies in this menu" action are gone). The spawn options Infinite health and Doesn't attack back are unchanged.
- **The model panel** (`window::Layout::panel`, `draw::PreviewView`, `ModelPanel`). On any page whose row under the mouse, else under the cursor, has a model, a panel slides out from behind the window's right side (0.22 s, ease-out; drawn before the window and cut at its edge, so it comes out from under it) and stays joined to it as the window moves or resizes. When the screen has no room on the right it comes out on the left. It is a plain panel in the window's colours: a square picture, the row's name, a note line ("Loading...", "Drag to turn it", "No motion: its first pose", "No model for it in the install", "Its model could not be shown"). It slides back when the cursor leaves the model rows, the page changes, the window is minimized or the menu closes, showing its last model as it goes. A window of its own (Change Body, Models > objects) has its own panel; only the window with the keys or the mouse shows one.
- **One preview for every kind of model** (`preview::Subject`): the enemy list's entry, an objentry record (by index or object id), or a model by name (its record's if it has one, else the bare model). The picture is drawn as T1301's was (own camera, render layer 28, idle motion, slow turn, drag to turn, six kept, read off the main thread after the cursor rests 0.12 s), cut to the panel's part out of the window.
- **Pages hooked** (`model_subject`):
  - Enemies: every spawn row (`Spawn`).
  - Enemies > Spawned: each spawned actor (`SelectActor`, its list entry).
  - Models > each object type, and every object (`SpawnObject`, objentry records).
  - Models > Unused Models (`Unused`: the record's model if it has one, else the bare model; Keyblades among them).
  - Player > Change Body: Default Sora (`P_EX100`), each outfit (`Outfit`, by object id), the other player objects (`Capture`).
  - Party > a member's body: the member's outfits, every party body (`Friend`).
  - Items: each Keyblade (`Item` → the model of base Sora's WENT set, `keyblade_model::Keyblades`, read once).
- **Not hooked, and why:** Boss Fights (each row is a warp to an area and its programs; the list names no model). Crown (a part of Sora's head model chosen by a flag, not a model of its own). Drive Forms (grants and levels, not a body to wear: the forms' bodies are not picked there). Other items (no model: only Keyblades have one in the item table's WENT path; Donald's and Goofy's weapons are another member's set, not looked at). Event jumps, rooms, story flags, missions, tools (no model).

## The stuck camera

- **Cause:** T1301's preview camera was a `Camera3d` that `CameraOnly` did not leave out. The room camera (`room_camera`) writes the view through `camera.single_mut()` over `CameraOnly`; with two cameras matching, that fails, so the view stood still where it was. The preview camera stood while the Enemies preview showed and for 2 s after its window closed (the reads were freed then). It is the failure T1184 fixed for the shop's model camera.
- **Fix:** `CameraOnly` also leaves out `PreviewCamera`, and the preview camera is despawned as soon as no panel shows (the read models are still dropped 2 s later). It renders only into its own picture, on render layer 28, and is active only while its model is ready.
- **Not ruled out:** other causes of a fixed camera after the menu (the free camera tool hands its pose back through `free_camera.take_pose`, not changed here). The free camera was not run.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main --locked` and the release build (`tools\Build-Launcher.ps1`) | PASS |
| `rustfmt --edition 2024` on this task's files | PASS |
| `cargo clippy -p main --all-targets --locked --no-deps -- -D warnings` | see below |
| Tests: `window_layout_and_moves_stay_on_screen` (the panel's places), `preview_camera_leaves_the_room_camera_alone` (new: `CameraOnly` with a preview camera standing), `spawn_options_reach_the_spawn` | PASS (3 passed). The full suite NOT RUN (by the project's rule) |
| Unattended runs, `KH2RW_DEBUG_MENU_PAGE=100:23..26`, arena config 07, captures at 200 and 300 | PASS: the panel stands joined to the menu's right side with the model, its name and note, on Enemies (Aerial Viking, moving), Player > Change Body (Valor Form, moving), Models > Unused Models (Naminé's charm, F_CM510, bind pose: it has no motions) and Items searched "oathkeeper" (Oathkeeper, W_EX010_10, bind pose). The sliding itself is not seen in a still capture (the runs settle the motion) |
| The room camera turning after the menu closes, in a run | NOT RUN (the unit test covers the query) |
| A person's hand test (sliding, drag, docking, windows over the panel) | NOT RUN |

## Uncertainty

- [I] Player bodies (`Capture`, `Friend`, outfits) and Keyblades are read by the enemy reader (`enemy_catalog::load_entry_kind`); a model it cannot read shows "Its model could not be shown".
- [I] For a model with no idle action or `A000`, the motion shown is the first of the set that poses (T1301).
- The panel is drawn over the HUD canvas like the window; another of the menu's windows over the picture hides the picture, not the panel.

## Verdict

PASS at build, unit and unattended-run level for the panel on the four kinds of page; the camera fix at unit level. The camera after the menu in a run, the sliding by eye and a person's hand test NOT RUN.

## Next

T1303 (none planned).
