# T570 — Issue pass: camera modes 5 and 8, ribbon space 2, synthesis made in a run, rebound key caps

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba in the project thread ("work through more issues on the github"),
briefed by the coordinator. Issues: #53, #65, #165, #188. Gate: development of the test room; no final gate is
inferred. Prerequisites: T510 (camera rows), T511 / T356 (effect programs), T452 (synthesis), T521 (Game Settings
overlay). Build identity: local `main` after `77c98910`, package 0.1.2. Source: the selected Steam KH2FM build
(Steam build 15194255), validated each run; the install was only read. T564–T569 were left free for the world map
thread working at the same time.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111\`
(`camera-modes-5-8-spec.md` and `out\cam*`; `ribbon-user-list-spec.md` and `ribbon\out`; `me\k1..k4` for the key
caps). Plain Ghidra 12.1.4 headless on read-only project copies (c5, e2, t3), no MCP. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261111\` (`syn1`..`syn5`, `cam-po00`, `cam-tr02`).

## What the executable does

- **Camera kind 1, mode 5 (FUN_140175960 / FUN_140175a40), 100 Acre Wood's po00.** Op 0x13 carries only the kind.
  The look point rides the camera-collision floor under the player (FUN_140171210 from 100 above to 10000 below),
  150 above it, moving min(d, 200) / 200 of the way a frame; the eye is the look point + (600, -500, 0), fov π/3.
  Select toggles a fixed overview (look (51, -1492, 0), eye (256, -1777, 0), fov 1.5) behind a 24-frame
  cross-fade that blocks the next toggle. Everything is snapped (FUN_140164d70): no spring, no collision, no turn
  or zoom. Lock-on (mode 2) or a watch (mode 3) leaves it for mode 0 until the next player in the room.
- **Camera kind 3, mode 8 (FUN_140177c40 / FUN_140177c90), the Light Cycle race.** Missions 0x32–0x34 set kind 3 in
  their constructor (FUN_1403fc350; 0xc sets kind 4). Mode 8 reloads row 3, sets the yaw straight behind the
  facing every frame, R3 resets the radius, the zoom runs without the zoom-lock test, the look target is 170 above
  the player, then mode 0's eye placement, clip, spring and collision. Lock-on keeps mode 8.
- **Ribbon space 2 (FUN_1404b9c00 / FUN_1404b9260).** It reads only the instance's matrix list (flag 0x80000).
  Only the Gummi helper FUN_1401f0160 attaches one; in the field nothing does, so the update keeps the raw sample
  and the draw's sample-to-view matrix stays the identity (FUN_140142280), as for spaces above 3.
- **Keyboard prompts (`09 xx`).** FUN_1403af130 maps xx to an action id, FUN_1404e4a30 reads the key-name table at
  0x140782820 (32 ids), which FUN_1404e89d0 rebuilds from the live bindings when the keyboard becomes the last
  device (FUN_1404e6980): FUN_1404ebfe0 names each key; the cross/circle slots swap with the confirm option
  (FUN_1404e6d10). A key-name id with no cell keeps the cell before it.

## Changes

- `player::follow_camera`: `Special::{Hub, Behind}`, `enter_area_kind`, `tick_hub`, `tick_behind`, `hub_fade`;
  `area_row(3)` is row 3. Mode 9, lock-on and watches end them as the exe does.
- `area::script`: op 0x15 sets the camera kind for missions 0x32–0x34 (3) and 0xc (4).
- `test_room`: the camera enters the area's kind on room load and area change; a revive keeps it. Mode 5's
  Select cross-fade is drawn by the room's feedback pass (`afterimage`, the same FUN_140163040 fade as the event's
  0x1B): in the hub the history follows the picture, and a switch holds the picture before it and fades it out
  over 24 frames. `KH2RW_TOUR_SELECT=<tick>,...` presses Select in a tour.
- `effect::ribbon`: spaces 2 and above 3 draw through the identity; the unsupported flag 0x40000243 is gone.
- `visual::sprite_player`: `key_caps` / `set_key_caps` / `prompt_cells`; `keyboard_prompt` reads the table the
  bindings built. `input::read_devices` rebuilds it from `Controls::bindings` each frame (only when changed).
- `visual::pause_menu::shop::synthesis`: **bug fix** — opening a recipe's page from a result list hung, because
  the page change waited for the level, needed and extras panels the list keeps on screen. `synthesis_progress`
  for the host's log.
- `test_room::shop_room`: `synthesis_state` log events; with `--save-dump` the save image is written when a
  workshop closes; with `KH2RW_TOUR_STOCK` the story's recipe flag counts as set (tour aid).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS |
| New unit tests: hub floor ride, overview toggle and fade lock, lock-on exit; race yaw, zoom past the lock, R3; area kind from missions; ribbon matrices by space; key caps for defaults, rebound keys, confirm swap, unnamed keys | PASS |
| tt06 workshop 0x6b, `syn4`/`syn5`: Synthesize → Recipes → a recipe → Synthesize, repeated | PASS: recipes made, EXP counted in, Moogle levels 0→1→2 (→3 in `syn4`) with a level-up notice each; the shop closes with `synthesis_close` (level 2, EXP 142) |
| `syn5.sav` (save image the workshop wrote) | PASS: +0x4c34 = 2, +0x4a30 = 142, +0x4a10 made bits = 341 |
| po00 (`cam-po00`), program 0 | PASS for the kind: `camera_row` kind 1; captures show the fixed high view over the book |
| tr02 program 73 (`cam-tr02`) | PASS for the kind: mission 50 (TR02_MS102A) → kind 3, row 3; captures show the camera behind the bike |
| The Journal's Synthesis page after a synthesis, materials won in battle | NOT RUN (unit tests only) |
| po00 with Select at tick 200 (`cam-po00b`, `cam-po00c`) | PASS: the overview of the whole book; at tick 212 the old close view fades over it, gone by 240; a second Select at 300 returns |
| Mode 8 through a whole race | NOT RUN |
| Rebound keys shown in a prompt on screen | NOT RUN (unattended runs use the default bindings) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- The cross-fade's held picture is the scene without the HUD (the room's feedback history); the exe's grab
  (FUN_140153430) may include it [U], and its blend mode was not traced.
- Mode 5's "under control" gate is taken as `first_person_ok` (the class vt+0x78 test is [U]).
- Whether the Light Cycle code leaves mode 8 through FUN_140177c70 by a pointer is [U].
- The 14 field ribbons with space 2 were not compared with the game; with the identity they are built as if their
  instance-space points were view-space points.

## Verdict

PASS for the change: modes 5 and 8 are in from the trace and start in their rooms; ribbon space 2 matches the
exe's empty-list branch; a synthesis is made, levels the Moogle and reaches the save in a run (with a hang fixed);
keyboard prompts follow the bindings. No hand play and no side-by-side with the game.

## Next

Play a race and the hub by hand; the Journal page after a synthesis.
