# Host API v1 reference

Every function a code mod can call, as the game offers it in WebAssembly module `kh2`,
with the Rust SDK (`kh2mod`) wrapper beside it. The game's side is
`source/code_mods/src/api.rs`; the SDK's raw declarations are `modding/sdk/src/sys.rs`.

## Conventions

| Thing | Convention |
| --- | --- |
| Pointers | `i32` offsets into the mod's exported `memory`. A pointer and length outside it is a bug: the call **traps** and the mod is turned off for the session. |
| Text | UTF-8, passed as pointer + length. Text out: the function writes up to `cap` bytes and returns the full length. |
| Return codes | `0` or a count/id on success. Negative: `-1` bad argument, `-2` not available now, `-3` past a limit, `-4` not there, `-5` input/output failed. |
| Booleans | `i32` 0 or 1. |
| Positions | Field units, **Y up**. Sora is about 171 units tall (roughly 1 unit = 1 cm). |
| Facing (yaw) | Radians about +Y. Yaw 0 faces +Z; forward is `(sin yaw, 0, cos yaw)`. |
| Matrices | 16 `f32`, column-major (glam / Bevy layout): elements 12, 13, 14 are the translation. |
| HUD canvas | 1280 × 720 for the 16:9 picture, (0, 0) top-left, y down. A wider window widens it around x 640 (`hud_canvas`). |
| Colours | `u32` `0xRRGGBBAA`, straight alpha, gamma space (as authored). |
| Time | Ticks, 60 a second. No wall clock. |
| Sound | 48,000 Hz out. Streams are stereo interleaved `f32` −1..1. |
| Sticky requests | Control lock, blocked buttons, hidden HUD, camera override, bone pose: hold until the mod changes them. |
| One-tick requests | Position, facing, HP, MP, attack volumes, shown models: applied once, this tick. |
| HUD list | Replaced by each tick's draws: draw every tick. |

## What the mod exports

| Export | Signature | When |
| --- | --- | --- |
| `memory` | memory | Required (Rust makes it). |
| `kh2_tick` | `() -> ()` | Required. Every field tick, within `limits.tick_ms`. |
| `kh2_init` | `() -> i32` | Optional. Once, before the first tick, on a worker thread, within `limits.init_s`. Return 0 to run; anything else keeps the mod off. |
| `kh2_stop` | `() -> ()` | Optional. When the game closes normally, within 100 ms. |
| `kh2_api` | `() -> i32` | Optional. The host API version the module was built for, `major << 16 \| minor` (1.0 is `0x10000`). Checked as `mod.json`'s `"api"` is, before `kh2_init`. |

The SDK's `export_mod!(Type)` makes all four from `impl Mod for Type`.

This page is host API **1.12**. Functions added after 1.0 are marked with the version they
came in; one with no mark has been there since 1.0. Within a major version no function is
removed or changed: [compatibility.md](compatibility.md) has the rules and what the game
does with a mod made for another version.

While any mod is still compiling or in `kh2_init`, the title screen (and the field, if
the player starts first) shows a small "Preloading mods" panel with the mod's name from
`mod.json`; a mod whose start fails gets a short line there for a few seconds. The
screens under it stay usable.

During `kh2_init` (and off the field, `screen`) there is no field: player, camera, world and enemy functions
return nothing (`0`, `-2` or empty), the tick count is 0, and input reads as nothing held.
Binding, textures, sounds, needs, the cache and logging all work.

## Permission groups

A module may import only module `kh2` (and wasm-bindgen's placeholder modules, whose
functions trap if called). A module that imports a function of a group not listed in `mod.json` `"permissions"`
is not run; the Mods screen names the function and the group. Core functions need no
permission. A mod with `"needs"` gets `needs` automatically; a mod with `"settings"` pages
must list `settings` itself.

---

## Core (no permission)

### `api_version() -> i32`
The host API's major version: `1`. SDK: `kh2mod::api_version()`. (The minor version is
not given at run time: the game will not start a mod that imports a function it lacks.
The SDK's own version is `kh2mod::API`.)

### `log(level: i32, ptr: i32, len: i32)`
Writes a line to the game's log as `[mod <name>] <level>: <text>`. Levels: 0 debug,
1 info, 2 warning, 3 error. At most 200 lines a second (the rest of that second are left
out, with one note) and 1000 characters a line.
SDK: `log::debug/info/warn/error(&str)`, `kh2mod::info!("..", ..)`. Panics are logged at
error level by `export_mod!` before the mod stops.

### `tick_count() -> i64`
The game's field tick (60 a second); 0 during `kh2_init`. SDK: `kh2mod::tick()`.

### `field_state() -> i32`
Bits: 1 running (Sora moves this tick), 2 a menu is open (camp, shop, game over,
settings, the debug menu), 8 the area is changing. A mod is ticked in all of these; check
before acting. SDK: `Field::now().running() / .menu() / .loading()`.

### `screen() -> i32` — 1.3
What the game is showing: 1 the launcher, 2 the title screen, 3 the world map, 4 the field
(a room, Sora on foot), 5 a cutscene played on its own (the Theater, a story scene between
rooms), 6 the ending, 7 the Gummi Ship, 8 a minigame in a room (the field's functions
still answer), 9 loading, 0 not known. SDK: `Screen::now()`, `.in_field()`.

A mod whose `mod.json` says `"api": "1.3"` or later is ticked on every screen, 60 times a
second, not only in the field (a mod made for an older API is ticked in the field only, as
it was made for). Off
the field (screens other than 4 and 8) the tick count is the mod's own count of those
ticks, `field_state` is 0, and as during `kh2_init` the player, camera, world and enemy
functions answer nothing (`0`, `-2` or empty). Input, the mouse, `screen`, settings, the
cache, needs and logging work everywhere. On the **title screen and the world map** the
mod's HUD (`hud_triangles`, `hud_text`, its textures) is drawn over the screen's own, as
in the field, and its own sound plays (`sound_play` of its clips, `stream_push`) at the
settings' volumes; the HUD is hidden while the Game Settings overlay or a load is up.
Elsewhere off the field (the launcher, cutscenes, the ending, the Gummi Ship) nothing of
the mod is drawn or played. Field-only everywhere off the field: the game's own sounds by
name (`sound_game`), models and meshes, attacks, the camera, Sora, hidden HUD parts, the
held mouse, `save` and `spawn`. Textures, clips and meshes a mod makes anywhere are kept
and reach every screen that shows them. Check `screen` (or `field_state`) before acting.

### `item_name(id, out, cap) -> i32`, `item_find(name_ptr, len) -> i32`, `item_kind(id) -> i32` — 1.3
The game's item names, from the player's own install (its English text, read once when
the field first runs; `-2` before that). Abilities are items: an ability slot's number
(without bit 15, equipped) is its item number. `item_name` writes item `id`'s name
("Potion") and returns its length (`-4` an item with no name); `item_find` gives the
item number of a name, ignoring case (`-4` none; of names the table has twice, the last);
`item_kind` its category (0 consumable, 1 boost, 2–13 weapons, 14 armor, 15 accessory,
16 material, 17 key item, 0x13 ability, ...). For the `save` group's numbers.
SDK: `names::item(id)`, `names::find("Potion")`, `names::kind(id)`, `names::ABILITY`,
`names::ability(slot_value)`.

Story flags have no names in the game's data (they are numbers its scripts test), so the
API names none.

### `event_next(out: i32) -> i32`
Takes the oldest event into 32 bytes at `out`; returns 1, or 0 when none is left. Events
queue across ticks (the newest 256 are kept).

| Offset | Type | Field |
| --- | --- | --- |
| 0 | i32 | kind |
| 4 | i32 | a |
| 8 | i32 | b |
| 12 | i32 | c (kind 7: who struck; else 0) |
| 16..32 | 4 × f32 | x, y, z, w (kind 7: where, guarded; else 0) |

| Kind | Name | a | b |
| --- | --- | --- | --- |
| 1 | area changed | world | area |
| 2 | hit taken (Sora lost HP) | damage | HP left |
| 3 | hit dealt (an enemy lost HP, to anyone's hit) | damage | enemy id |
| 4 | Sora knocked out (HP reached 0) | — | — |
| 5 | enemy defeated | — | enemy id |
| 6 | field started (a = 1) or stopped (a = 0) | running | — |
| 7 | a hit landed (1.3) | damage (0 for none) | who was struck; c = who struck; x, y, z = where; w = 1 guarded, 0 not |
| 8 | the Party list chose a member while a mod manages the party (1.4) | character | — |
| 9 | a member holding Auto Change fell while a mod manages the party (1.4) | character | — |
| 10 | a `party_join` ended (1.4) | character (−1 when its record was not found) | party index, −1 when it could not load |
| 11 | a member left the party (1.4) | character | the index it had, −1 when `party_remove` found no such member |
| 12 | the mod's title row was chosen (1.5) | 1 | — |
| 13 | a talk with a made world's person ended (1.8) | the talk's number (20000 + area × 32 + the person's place in the room's `things`) | world × 256 + area |
| 14 | a row of the mod's own command in the Party row's place was chosen (1.10, `deck_party`) | the row's place in the rows the mod gave | how many rows it gave |

Who, in a kind-7 event: an enemy's id (as `enemy_get` gives it), or −1 Sora, −2 − n
party member n (−2 Donald, −3 Goofy, −4 a world's guest), −32 a code mod's own attack,
−33 another player's Sora (1.7: his Keyblade and body blows strike this game's enemies), −100 not known. Kind 7 comes for each hit as the game lands it: Sora's, the party's and
mods' hits on the room's enemies, the enemies' hits on Sora and the party, and Sora's
guards (w = 1, damage 0). A hit an attack already landed on that target (the same swing
again) is not a new event. Kinds 2 and 3 stay as they were.

Hits are seen as HP going down between ticks, so a guarded hit (no damage) is not an
event, and two hits in one tick are one event with their sum.
SDK: `events::next()`, `events::all()` → `Event::AreaChanged { world, area }`, `HitTaken
{ damage, hp_left }`, `HitDealt { damage, enemy }`, `PlayerKo`, `EnemyDefeated { enemy }`,
`Field { running }`, `Hit { damage, target, attacker, at, guarded }` (1.3; `Who::Sora`,
`Party(n)`, `Enemy(id)`, `Mod`, `Unknown`), `PartyCommand { character }`,
`PartyAutoChange { character }`, `PartyJoined { character, index }`, `PartyRemoved {
character, index }` (1.4), `TitleEntry` (1.5), `TalkEnded { talk, world, area }` (1.8),
`DeckRow { row }` (1.10), `Other { .. }`.

### `random_seed() -> i64`
A number that differs each start (there is no clock). SDK: `kh2mod::random_seed()`.

### `tick_budget(ms: i32) -> i32`
Asks for a longer time limit for the **next** tick only: up to `ms` (1..5000, and no
more than the mod's `limits.init_s`), for loading work that cannot be split across
ticks (building a level's physics when the player starts something). The game waits
for that tick, so players see a pause: keep it rare. At most once every 60 ticks.
Returns 0, `-1` for a time out of range, `-3` when asked again too soon.
SDK: `kh2mod::tick_budget(ms) -> bool`.

---

## Input (`input`)

The keyboard, mouse buttons and the first controller, as they were at the start of this
tick. "Pressed" and "released" are measured from tick to tick, so a tap between two
ticks is not missed twice or counted twice. Reading a key does not stop the game seeing
it: to keep a press from Sora, use `control_block` or `control_lock`.

### `key_down(key) -> i32`, `key_pressed(key) -> i32`, `key_released(key) -> i32`

Key codes:

| Codes | Keys |
| --- | --- |
| 1–26 | A–Z |
| 27–36 | Digit0–Digit9 |
| 37–48 | F1–F12 |
| 49–52 | Up, Down, Left, Right |
| 53–57 | Space, Enter, Escape, Tab, Backspace |
| 58–63 | ShiftLeft, ShiftRight, ControlLeft, ControlRight, AltLeft, AltRight |
| 64–69 | Insert, Delete, Home, End, PageUp, PageDown |
| 70–80 | Minus, Equal, BracketLeft, BracketRight, Semicolon, Quote, Comma, Period, Slash, Backslash, Backquote |
| 81–90 | Numpad0–Numpad9 |
| 91–93 | MouseLeft, MouseRight, MouseMiddle |

SDK: `input::key_down(Key::J)` etc.

### `pad_connected() -> i32`
A controller is connected.

### `pad_down(button) -> i32`, `pad_pressed(button) -> i32`, `pad_released(button) -> i32`
Buttons (Xbox names; South is A on Xbox, Cross on PlayStation): 0 South, 1 East, 2 West,
3 North, 4 L1, 5 R1, 6 L2, 7 R2, 8 Select, 9 Start, 10 L3, 11 R3, 12 Up, 13 Down, 14 Left,
15 Right. SDK: `input::button_down(Button::South)`.

### `pad_axis(axis) -> f32`
0 left stick x (−1 left .. 1 right), 1 left stick y (−1 down .. 1 up), 2 right x, 3 right
y, 4 L2 (0..1), 5 R2 (0..1). No dead zone is applied. SDK: `input::axis(Axis::LeftX)`.

### `bind(name_ptr, name_len, key, button) -> i32`
A named action on a key (0 = none) and/or a pad button (−1 = none); returns its handle
(0, 1, ...) or `-3` past 64. The name is for the player (and later versions' rebinding);
v1 has no rebinding screen.
SDK: `Binding::new("Ride", Some(Key::J), Some(Button::L3))`.

### `binding_down(handle) -> i32`, `binding_pressed(handle) -> i32`
Either of its inputs is held / went down this tick. SDK: `binding.down()`, `.pressed()`.

### `title_release()` — 1.5
Gives the title screen back after the mod's title row (below) was chosen. Takes effect
after this tick; for 150 ms after it the title does not read a held confirm or back
again. SDK: `kh2mod::title::release()`.

**The title row.** A mod whose `mod.json` has `"title_entry": "LABEL"` (with the `input`
permission) gets a row of its own on the sandbox title screen, right after LOAD: the
label is drawn with the title's own row letters and moves with the title's cursor,
sounds and confirm like the other rows. Only the first mod that is on and has a
`title_entry` gets one; a label the title's letters cannot spell (they are A to Y
without J, Q, U, W, X, Z) is left out with a line in the log. Choosing it plays the
title's confirm sound and sends the mod event 12; from then on the title ignores its own
input (the cursor, confirm, back, Esc and the Game Settings overlay) until the mod calls
`title_release`, or stops. The mod draws its own screen with the HUD functions meanwhile
(the title screen draws a mod's HUD, see `screen`).

### `mouse_delta(out) -> i32` — 1.1
Writes how far the mouse moved since the last tick, in window pixels (x right, y down;
2 × `f32`), and returns 1. It counts motion while the pointer is held (below) too.
SDK: `input::mouse_delta() -> (f32, f32)`.

### `mouse_capture(on: i32)` — 1.1
While on, the window holds the mouse and hides its pointer whenever the field runs (a
menu gets it back), until `mouse_capture(0)`. For a first-person view turned by the
mouse. SDK: `input::capture_mouse(on)`.

### `mouse_position(out) -> i32` — 1.3
Writes where the pointer is on the HUD canvas (2 × `f32`, the space `hud_triangles` and
`hud_text` draw in: 0, 0 to 1280, 720 over the 16:9 picture, beyond on a wider window)
and returns 1; 0 (nothing written) while the pointer is outside the window or held by
`mouse_capture`. Clicks are the key codes 91–93 (MouseLeft, MouseRight, MouseMiddle).
For a menu of the mod's own: draw it with `hud`, test the pointer against it.
SDK: `input::mouse_position() -> Option<(f32, f32)>`.

### `mouse_wheel() -> f32` — 1.3
How far the wheel turned since the last tick, in lines (up positive). SDK:
`input::mouse_wheel()`.

---

## Player (`player`)

Sora at the start of this tick, before he moves. Before the field starts, these return 0
(or `-2` where noted).

| Function | Returns | SDK |
| --- | --- | --- |
| `player_present() -> i32` | 1 once the field runs | `player::present()` |
| `player_position(out: i32) -> i32` | writes 3 f32 (his feet); 1, or 0 none | `player::position()` |
| `player_yaw() -> f32` | facing, radians | `player::yaw()` |
| `player_velocity(out) -> i32` | 3 f32: his move since the last tick, units per tick | `player::velocity()` |
| `player_grounded() -> i32` | 1 on the ground (not in a jump, fall, air attack, glide or aerial dodge), `-2` none | `player::grounded()` |
| `player_hp() / player_max_hp() -> i32` | HP | `player::hp()`, `max_hp()` |
| `player_mp() / player_max_mp() -> i32` | MP | `player::mp()`, `max_mp()` |
| `player_level() -> i32` | level | `player::level()` |
| `player_action() -> i32` | what he is doing (table below) | `player::action()` |
| `player_action_detail() -> i32` | the action's own number (an attack's record, a growth motion), −1 none | in `Action` |
| `player_action_name(out, cap) -> i32` | e.g. `Attack(3)`; length | `player::action_name()` |
| `player_root(out) -> i32` | 16 f32: his model's root in the world (position and turn), as last drawn | `player::root()` |
| `player_bone_count() -> i32` | bones of his model (P_EX100 and its Drive forms) | `player::bone_count()` |
| `player_bones(out, first, count) -> i32` | 16 f32 each: bone matrices in the root's space, as last drawn; how many written | `player::bones()` |
| `player_rest_bones(out, first, count) -> i32` | the same in the bind pose | `player::rest_bones()` |
| `player_bone_parents(out, first, count) -> i32` | an i32 each: parent bone, −1 for a root | `player::bone_parents()` |
| `player_weapon_model(out, cap) -> i32` | the model name of the Keyblade in his hand (`W_EX010` is the Kingdom Key; a Drive form's own), for `model_show`; length, `-2` none | `player::weapon_model()` |

A bone's world matrix is `root × bone`. Bones are numbered in the model's own order
(KH2 bones have no names).

Actions (`player_action`): 0 Idle, 1 Walk, 2 Run, 3 Jump, 4 Fall, 5 Land, 6 Attack,
7 AirAttack, 8 Cast, 9 AirCast, 10 Hurt, 11 StanceSwitch, 12 Guard, 13 GuardRecoil,
14 WallRecoil, 15 Item, 16 Drive, 17 DriveIn, 18 HighJump, 19 Growth (Aerial Dodge, Quick
Run, Glide, Dodge Roll; detail = motion), 20 Scripted (detail = motion). A combo's next
swing is a new attack record, so `Attack(n)` changes.

---

## Control (`control`)

### `control_lock(on: i32)`
Sticky. While on, no stick, button, command or spell reaches Sora (as when the game
holds him in a cutscene). Menus still open. SDK: `control::lock(true)`.

### `control_block(mask: i32)`
Sticky. These game buttons do nothing for Sora until changed: 1 move (the stick), 2
attack, 4 jump, 8 guard (Square), 16 commands (magic, items, shortcuts, Drive), 32 the
reaction command. `control_block(0)` frees them. SDK: `control::block(control::ATTACK)`.

### `player_hide_weapon(on: i32)`
Sticky, like `control_lock`: until `player_hide_weapon(0)` or the mod stops, the Keyblade
in Sora's hand is not drawn (nor a Drive form's second Keyblade, nor its swing trail). Only
the drawing: his swings still strike. A Limit that throws the Keyblade still shows it.
SDK: `control::hide_weapon(true)`.

### `player_set_position(x, y, z: f32) -> i32`
Puts Sora there after his move this tick (the mod has the last word). Only while the
field runs. `-1` for a value that is not finite. SDK: `control::set_position([x, y, z])`.
To hold him in place, call it every tick (and lock control).

### `player_set_yaw(yaw: f32) -> i32`
His facing after his move this tick. SDK: `control::set_yaw(y)`.

### `player_set_pose(ptr: i32, count: i32) -> i32`
Sticky. Draws Sora in this pose from the next frame until changed: `count` matrices of
16 f32 (64 bytes each), each bone in the root's space as `player_bones` gives them;
`count` 0 gives the pose back to the game. The pose must hold every bone (a different
count is ignored), up to 1024. Only on the GPU skinning path (the default); with
`KH2RW_CPU_SKIN` set it has no effect. The game's own motion keeps running underneath
(effects and hit volumes follow it). SDK: `control::set_pose(&bones)`,
`control::clear_pose()`.

### `deck_party(label: i32, label_len: i32, rows: i32, rows_len: i32) -> i32`
1.10. Sticky. The second command deck's Party row shows the mod's own command instead:
`label` (UTF-8, at most 40 bytes) on the row, with Party's icon, and the rows (UTF-8,
one per line, `\n` between them, empty lines dropped; at most 128 rows of 40 bytes) in
the list it opens, drawn and sounded as the game's own lists (a long one scrolls). With
no rows the row is greyed. Choosing a row sends event 14 with its place; the game does
nothing else with it. A letter the game's font has no picture for shows as a space.
`label_len` 0 gives the game its Party row back. When two mods ask, the first one in the
mods' order has the row. 0, `-3` a label or row too long or too many rows. SDK:
`deck::replace_party(label, &rows)`, `deck::restore_party()`.

### `player_set_hp(hp: i32)`, `player_set_mp(mp: i32)`
Sets HP / MP this tick, before Sora moves (kept to 0..max). At 0 HP the game's own
knock-out rules take it from there. SDK: `control::set_hp(n)`, `control::set_mp(n)`.

---

## Camera (`camera`)

### `camera_get(out: i32) -> i32`
16 f32: the camera's transform in the world as last drawn (it looks along its −Z, +Y is
up). 1, or 0 none. SDK: `camera::matrix()`, `camera::position()`.

### `camera_fov() -> f32`
Vertical field of view, radians. SDK: `camera::fov()`.

### `camera_set_look(eye x, y, z, target x, y, z, fov: f32) -> i32`
Sticky. Every frame the camera sits at `eye` looking at `target` (up is +Y) with this
vertical field of view (0.01..3.1 radians), until changed or released.
SDK: `camera::look_at(eye, target, fov)`.

### `camera_set_matrix(ptr: i32, fov: f32) -> i32`
Sticky. The camera's whole transform (16 f32). SDK: `camera::set_matrix(&m, fov)`.

### `camera_release()`
Gives the camera back to the game. SDK: `camera::release()`.

The override is applied after the game's own camera each frame, so the game's camera
keeps following Sora underneath and takes over cleanly on release.

---

## HUD (`hud`)

The mod's drawing lies over the 3D scene and the game's HUD, under the game's menus. Its
text lies over its shapes.

### `hud_canvas(out: i32)`
4 f32: the visible canvas, left, top, right, bottom. 0, 0, 1280, 720 at 16:9. SDK:
`hud::canvas()`.

### `texture_create(width, height, rgba_ptr, len) -> i32`
Uploads a picture (`len` = width × height × 4, rows top to bottom, straight RGBA, up to
2048 a side, 64 per mod); returns its id (1, 2, ...) or `-1`/`-3`. Linear filtering,
clamped at the edges. SDK: `hud::Texture::new(w, h, &rgba)`.

### `texture_update(id, rgba_ptr, len) -> i32`
Replaces its pixels (same size). SDK: `texture.update(&rgba)`. A texture updated every
tick costs an upload every tick; keep it small.

### `texture_delete(id) -> i32`
SDK: `texture.delete()`.

### `hud_triangles(texture, vertices_ptr, count, blend) -> i32`
Draws `count` vertices (a multiple of 3) as triangles with texture `texture` (0 = plain
white). Each vertex is 20 bytes: x, y (canvas), u, v (0..1 across the texture), f32 each,
then the colour `u32` 0xRRGGBBAA (multiplied with the texture). `blend` 0 covers (alpha),
1 adds light. Up to 20,000 vertices a tick. Draws keep their order.
SDK: `hud::triangles(Some(t), &vertices, false)`, `hud::rect(x, y, w, h, color)`,
`hud::image(t, x, y, w, h, tint)`, `hud::image_part(t, x, y, w, h, uv, tint)`.

### `hud_text(x, y, size, rgba, align, face, ptr, len) -> i32`
Text with its top at `y`, `size` canvas units tall (1..400). `align` 0 starts at x,
0.5 centres on x, 1 ends at x. Faces: 0 body, 1 heading, 2 plain, 3 bold, 4 mono (the
system's fonts, as the game's own settings screens use). Up to 200 texts a tick, 500
characters each. On a window wider than 16:9, text outside the 16:9 picture is not
drawn. SDK: `hud::text(x, y, size, color, "...")`, `hud::text_with(.., align, face, ..)`.

### `hud_hide_game(on: i32)`
Sticky. Hides the game's own HUD (gauges, command menu, lock-on, mission widgets); the
debug menu still shows. The same as `hud_hide(7)` (on) or `hud_hide(0)` (off).
SDK: `hud::hide_game(true)`.

### `hud_hide(mask: i32)`
Sticky. Hides these parts of the game's HUD until changed; `hud_hide(0)` shows them all.
It and `hud_hide_game` set the same state: the last call wins.

| Bit | Part |
| --- | --- |
| 1 | the command menu (Attack, Magic, Items, Drive) and its submenus |
| 2 | gauges: Sora's HP, MP and Drive, the party's faces and gauges, the target enemy's HP |
| 4 | the rest: radar, lock-on reticle, EXP/munny/item popups, information bar, level-up and chest panels, a party limit's and a mission's gauges, counters, timers and banners, the Light Cycle's arrows, tutorial windows, balloons and message windows, place name and exit guide, the debug status line |

Only the drawing: a hidden command menu still takes its buttons. To keep them from Sora,
use `control_block(16)` or `control_lock`. The debug menu (F3) always shows.
SDK: `hud::hide(hud::COMMAND_MENU)`, `hud::GAUGES`, `hud::OTHER`, `hud::ALL`.

---

## Sound (`sound`)

### `sound_create(channels, rate, samples_ptr, frames, loop_start, loop_end) -> i32`
Uploads 16-bit PCM (1 or 2 channels interleaved, 8,000–96,000 Hz); returns its id. A loop
from `loop_start` to `loop_end` (frames, end exclusive) when `loop_start >= 0`. Up to 256
clips and 64 M samples per mod. SDK: `sound::Sound::new(channels, rate, &samples, loop)`.

### `sound_load(file_ptr, len, loop_start, loop_end, info_out) -> i32` — 1.3
The same as `sound_create` for a sound file the mod hands over, which the game decodes: a
`.wav` (RIFF WAVE of 8, 16, 24 or 32-bit integer PCM, or 32-bit float) or an `.ogg` (Ogg
Vorbis, decoded as the game's own music is), mono or stereo, 8,000–96,000 Hz, up to ten
minutes and 64 MiB. Writes 3 × `i32` at `info_out`: channels, rate, frames. The loop is in
frames, as `sound_create`'s. Returns the clip's id, `-1` for a file the game cannot read
(the log says why), `-3` past the clip limits. Decoding runs inside the call and counts
against the mod's time: a few milliseconds for each second of Vorbis, so load sounds in
`kh2_init`, or ask for a long tick with `tick_budget` first. The file can be part of the
module (`include_bytes!`), the mod's cache, or a `need`.
SDK: `sound::Sound::load(&bytes, loop) -> Option<(Sound, frames)>`.

### `sound_play(id, gain, pitch, pan: f32) -> i32`
Starts it; returns the voice. `gain` 1 as recorded (0..4), `pitch` 1 as recorded
(0.125..8, also the speed), `pan` −1 left .. 1 right. Plays on the effects volume; the
game's voice limit drops the oldest voice. SDK: `sound.play(gain, pitch, pan)`.

### `sound_stop(voice)`
SDK: `voice.stop()`.

### `stream_push(ptr, frames) -> i32`
Adds stereo frames (2 f32 each, −1..1, 48 kHz) to the mod's stream; returns how many fit.
The buffer holds one second; push about 800 frames a tick (48,000 / 60) to keep it
playing. The streams of every code mod are mixed over the game's sound on the effects
volume, while no cutscene holds the game's stream. SDK: `sound::stream_push(&frames)`.

### `stream_queued() -> i32`
Frames waiting. SDK: `sound::stream_queued()`.

### `sound_game(name_ptr, name_len, gain, pitch, pan: f32) -> i32` — 1.3
Plays one of the game's own sounds by name; returns its voice (for `sound_stop`), `-4`
for a name the game does not have, `-1` a value not finite. `gain`, `pitch` and `pan`
as `sound_play`. The names (the system sounds the field and its menus play):

| Name | Sound |
| --- | --- |
| `cursor` | a menu cursor moves |
| `decide` | a choice is made |
| `menu_open`, `menu_close` | a field submenu opens / closes |
| `cannot` | something cannot be done |
| `lock_on`, `lock_off` | the manual lock-on engages / is released |
| `low_hp` | the low-HP alarm |
| `window` | a treasure / information window opens |
| `camp_open` | the camp menu opens |
| `deck_swap` | the command deck changes |
| `chest_open` | a chest opens |
| `tutorial_page` | a tutorial page turns |
| `save_point` | the save point's hum (it loops: stop its voice) |
| `info_bar` | the information bar appears |
| `item_used` | an item is used |
| `timer_beep` | 1.9: a countdown's beep |
| `minigame_end` | 1.9: a game ends with no winner (a draw) |
| `game_over` | 1.9: a game is lost |
| `cup_won` | 1.9: a cup is won |
| `cup_start`, `cup_round` | 1.9: a cup match starts / a new round starts (the cups' bank, read once a duel is on: silent before) |

Names are only ever added; a later version may add more. SDK:
`sound::play_game("decide", 1., 1., 0.) -> Option<Voice>`.

### `sound_game_name(index, out, cap) -> i32` — 1.3
The name at `index` (0, 1, ...) of that list, written to `out` (at most `cap` bytes);
its full length, or `-4` past the end. SDK: `sound::game_names()`.

Other sounds of the game (a Keyblade's hits, a world's sounds) are not offered.

---

## World (`world`)

### `sound_game_id(id, gain, pitch, pan) -> i32` — 1.12
Plays one of the game's sounds by its id, bank × 1000 + sound, from the sound banks the
field has loaded (the system bank se000 is bank 0, se999 bank 999; the field's other banks
are numbered as it loads them). `gain`, `pitch` and `pan` as `sound_play`. Returns its voice
(`sound_stop` stops it); a sound the banks lack plays nothing. `-1` an id past 999 999 or a
number that is not finite.

### `sound_voice(kind, line, gain, pitch, pan) -> i32` — 1.12
Plays one of Sora's own battle voice lines, as his motions call them: 00battle's `vtbl` row
of kind `kind` for him (8 is his Drive and summon call, 3 his item use, 4 to 7 his attack and
recovery shouts, 29 and 30 his hurt cries) and `line` 0 to 4, the row's sounds in order, from
the voice bank the field has loaded for the world. A mod that plays a line in several games
picks the same `line` in each so all hear the same one. Returns its voice; `-4` where the
row has no such line, `-2` while no field has loaded his voices, `-1` a bad kind or line.

SDK: `sound::play_id(id, gain, pitch, pan) -> Option<Voice>`,
`sound::voice(kind, line, gain, pitch, pan) -> Option<Voice>` (1.12).

### `area_id() -> i32`
`world << 8 | area`, or `-2` before the field. SDK: `world::area() -> Option<(u8, u8)>`.

### `area_name(out, cap) -> i32`
The area's short name, e.g. `tt07` (world letters and two digits). SDK:
`world::area_name()`.

### `world_find(name_ptr, len) -> i32` — 1.8
The number this run gives a made world (its `create/worlds/<id>.json` id, as `travel`
takes it), `-4` none of that id. Made worlds are numbered as the game reads the mods, so
the number can change between runs: look it up rather than keep it. SDK:
`world::find(id) -> Option<u8>`.

### `collision_count() -> i32`
Triangles in the area's collision (walls and floors; in field coordinates). Ready from
the area's first tick.

### `collision_triangles(out, first, count) -> i32`
9 f32 each (three corners). How many written. SDK: `world::triangles()`.

### `raycast(from x, y, z, to x, y, z, out) -> i32`
The first collision triangle on the segment; 1 and 7 f32 at `out` (hit point x, y, z;
normal x, y, z facing back along the ray; t 0..1 along the segment), or 0.
SDK: `world::raycast(from, to) -> Option<Hit>`. Cost: the triangles in the 2 m cells the
segment's box covers; keep rays short where you can.

---

## Enemies (`enemies`)

Read-only. To damage them, see Attack (`attack`); to bring more in, Spawn (`spawn`, 1.3).

### `enemy_count() -> i32`

### `enemy_get(index, out) -> i32`
32 bytes: id u32 (the same while the enemy lives in this area), alive i32, hp i32, max
HP i32 (−1 when the game keeps none for it), position 3 × f32, yaw f32. 1, or 0 for an
index past the end.

### `enemy_name(index, out, cap) -> i32`
Its object's name in the game's table. SDK: `enemies::all() -> Vec<Enemy>`.

---

## Needs (`needs`)

Files the player chose for the mod's `"needs"` when the game asked as it started (or in the launcher's Settings), or that the game found by itself from the need's `"find"` (a Steam app's install, see [code-mods-design.md](code-mods-design.md)), read-only. A mod with a title row is asked for a missing one when the row is chosen, so read it again then. The mod
never learns the path. Name a need by its id; for a folder need, a file inside it as
`"<id>/<path>"` (plain parts only).

### `need_size(id_ptr, id_len) -> i64`
Its size, `-4` until the player chooses it, `-1` for an unknown id.

### `need_read(id_ptr, id_len, offset: i64, out, out_len) -> i32`
Reads up to `out_len` bytes (64 MiB at most a call) from `offset`; how many were read.
SDK: `needs::size(id)`, `needs::read(id, offset, &mut buf)`, `needs::File::open(id)`
(`std::io::Read + Seek`).

---

## Cache (`cache`)

The mod's own folder, `<data folder>/mod-cache/<mod>`, kept between sessions, within
`limits.cache_mb` (default 512 MiB). Names are relative paths of letters, digits, `-`,
`_` and `.`, up to 16 parts and 240 characters, no part starting with `.`.

| Function | Does |
| --- | --- |
| `cache_size(name_ptr, len) -> i64` | its size, or `-4` |
| `cache_read(name_ptr, len, offset: i64, out, out_len) -> i32` | bytes read (64 MiB a call at most) |
| `cache_write(name_ptr, len, data, data_len, append) -> i32` | writes (append 0) or adds to (1) the file; folders are made; `-3` past the cap |
| `cache_delete(name_ptr, len) -> i32` | a file, or a folder and all in it |
| `cache_used() -> i64`, `cache_limit() -> i64` | bytes |

SDK: `cache::read(name)`, `read_at`, `write(name, &bytes)`, `append`, `delete`, `size`,
`used`, `limit`.

**Made files** (1.8). A code mod can make game files the way a plain mod ships them:
whatever it writes under `made/create/` and `made/files/` in its cache is read as if it
were in the mod's own `create/` and `files/` folders (a file the mod itself has wins). The
game reads mods as it starts, so files made during `kh2_init` are seen from the next start;
a made world (`made/create/worlds/<id>.json`) is on the world map from then on. This is how
a mod builds content from the player's own install (`needs`) without shipping any of it.

---

## Attack (`attack`)

Attack volumes of the mod's own that strike the room's enemies as Sora's attacks do:
his strength and abilities, the ATKP row's damage, element and reaction, the hit spark,
the hit sounds, and a `HIT_DEALT` event (`ENEMY_DEFEATED` when it finishes one). The
hit comes from Sora's own body (not the Keyblade). Hits land only while the field runs;
in a menu, a load or a cutscene the volumes are ignored.

### `attack_sphere(key: i32, atkp: i32, x, y, z, radius, height: f32) -> i32`
Puts one volume in the field for **this tick only**: a sphere of `radius` at `x, y, z`
(field units, the space of `player_position` and `enemy_get`), or with `height` > 0 an
upright cylinder of that radius and height around the point, as the game's body attack
shapes. `atkp` is the ATKP row (1..65535); **0 is the default, row 126** (the
Keyblade's first ground combo hit: moderate damage, a normal flinch). Rows the game
lacks strike nothing. Use rows of Sora's side; an enemy's row behaves as that row says.

`key` is the mod's own number for the attack. The same key on consecutive ticks is one
attack, which strikes each enemy **once**, as one Keyblade swing does; call it every
tick the attack is out. Leave the key out for a tick (or use another key) and the
attack is over: the next one can strike the same enemy again. Several volumes with one
key in a tick are one attack (each enemy is struck once by any of them).

0, or `-1` (a row past 65535, a centre not finite, a radius not in 0 < r ≤ 5000, a
height not in 0..5000), `-3` past 16 volumes this tick.

SDK: `attack::sphere(key, atkp, centre, radius)`, `attack::cylinder(key, atkp, centre,
radius, height)`, `attack::DEFAULT` (0).

---

## Models (`models`)

The game's own models, `obj/<name>.mdlx` of the player's installed game (no model
files from the mod), drawn in the field in their bind pose. Names are 1 to 32 of
`A-Z a-z 0-9 _`, without `.mdlx`; e.g. `F_TT010`, Twilight Town's skateboard.

### `model_show(name_ptr, name_len, matrix_ptr) -> i32`
Draws the model **this tick** with the 16-`f32` column-major transform at `matrix_ptr`
(world space, the space of `player_position`; rotation, translation and scale).
A tick that does not call it hides it. The first call for a name reads the model on a
worker thread; it shows up a few frames later. Twice the same name is two copies.
0, `-1` (a bad name, a matrix not finite), `-3` past 4 models this tick. A name the
game does not have draws nothing (the log says so).

### `model_bounds(name_ptr, name_len, out) -> i32`
The model's bounds in its own space (as drawn with the identity transform): writes
min x, y, z, max x, y, z (6 × `f32`) and returns 1. 0 while it is being read (asking
starts the read; ask again a later tick), `-4` when the game has no such model,
`-1` a bad name.

### `model_play(name_ptr, name_len, matrix_ptr, motion, time: f32, flags) -> i32` — 1.3
Draws the model this tick as `model_show` does, posed in one of its own motions:
`motion` is the slot in the model's `obj/<name>.mset` (0 is usually its idle), `time` how
far in, in ticks (60 a second). `flags` 1 loops it (past its end it goes round from the
motion's own loop frame; without 1 it holds its last frame), 2 lights it by the area's
light under it, as the game's characters are lit. The model's own root move is taken
out: it stays where the matrix puts it. The first use of a motion reads it on a worker
thread; until then (and for a motion the model does not have, which the log names) the
model stands in its bind pose. Posing needs the GPU skinning path (the default; with
`KH2RW_CPU_SKIN` set, or for a model whose corners follow more than one bone, it stays
in its bind pose). It counts toward the 4 models a tick. 0, `-1` (a bad name, a matrix or
time not finite, a slot past 1023, other flags), `-3` past 4 models.

### `model_motion_length(name_ptr, name_len, motion) -> i32` — 1.3
How many ticks motion `motion` of the model lasts. 0 while it is being read (asking starts
the read: ask again a later tick), `-4` when the model has no such motion, `-1` a bad
name or slot.

### `model_pose(name_ptr, name_len, matrix_ptr, bones_ptr, count, flags) -> i32` — 1.6
Draws the model this tick as `model_show` does, in a pose the mod gives: `count` bone
matrices (16 × `f32` each, column-major) in the model's root space, the space
`player_bones` gives Sora's in. Another player's Sora, sent over the LAN (`net`), stands as
he does on his own screen. Skinned on the GPU; drawn in its bind pose when `count` is not
the model's bone count or GPU skinning is off. `flags` 2 lights it as `model_play` does. It
counts toward the 4 models a tick. 0, `-1` (a bad name, `count` not 1..512, a matrix not
finite, other flags), `-3` past 4 models.

### `model_motion_ticks(name_ptr, name_len, motion_ptr, motion_len) -> i32` — 1.12
How many ticks a motion of the model lasts, the motion named by text (1 to 48 bytes): a slot
of `obj/<name>.mset` in decimal (`"550"`), or one of the model's event motions as the event
scripts name them, a folder and a file (`"ex/EEX00010E"`: the game's
`anm/us/ex/<name in lower case>/EEX00010E.anb`; letters, digits and `_` on each side of one
`/`). 0 while it is being read (asking starts the read), `-4` when the model has no such
motion, `-1` a bad model or motion name.

### `model_motion_bones(name_ptr, name_len, motion_ptr, motion_len, time, flags, out_ptr, cap) -> i32` — 1.12
The model's bones in that motion `time` ticks in: each a column-major matrix (16 × `f32`)
in the model's root space with its root's own move taken out, the space `player_bones`
gives Sora's, so they go straight to `player_set_pose` (Sora plays one of the game's own
motions, in any Drive form: they share his skeleton) or `other_pose` (another player's
Sora). `flags` 1 loops it (past its end it goes round from its loop frame; else it holds
its last frame). Writes up to `cap` bones at `out_ptr` and returns how many the model has
(more than `cap`: call again with room for them all); 0 while the motion is being read,
`-4` when the model has no such motion, `-1` a bad name, time or flag. Motions are read
whole once (up to 3600 ticks each, 64 in a session) and kept.

SDK: `model::motion_ticks(name, motion) -> Result<Option<u32>>` and
`model::motion_bones(name, motion, time, flags) -> Result<Option<Vec<Mat4>>>` (1.12).

SDK: `model::show(name, &matrix)`, `model::bounds(name) -> Result<Option<(min, max)>>`,
`model::place(position, yaw, scale) -> Mat4`, `model::play(name, &matrix, motion, time,
model::LOOP | model::LIT)` (1.3), `model::motion_length(name, motion) -> Result<Option<u32>>`
(1.3), `model::pose(name, &matrix, &bones, model::LIT)` (1.6).

### `mesh_create(vertices, vertex_count, indices, index_count, width, height, rgba) -> i32` — 1.2
A mesh of the mod's own: `vertex_count` vertices of 36 bytes each (position x, y, z,
normal x, y, z, texture u, v as 8 × `f32`, then the colour as a `u32` 0xRRGGBBAA),
`index_count` indices (`u32`, three a triangle), and the picture it wears (`width` ×
`height` × 4 bytes of straight RGBA, rows top to bottom; `width` and `height` 0 for none).
Returns its id (above 0). Each vertex's colour is multiplied with the picture; the game
adds no shading of its own, so a mod's shading goes into the colours, and `mesh_show`
flag 2 (1.3) adds the area's light as the game's characters take it. A picture's alpha under a
half cuts the mesh out. Both faces are drawn.

`-1` for counts out of range (3 to 65,536 vertices; 3 to 262,144 indices in threes; an
index past the vertices; a picture over 2048 a side; a value not finite); `-3` past 32
meshes or 400,000 vertices in all.

### `mesh_update(id, vertices, vertex_count) -> i32` — 1.2
Replaces the mesh's vertices (the same 36-byte layout, and as many as it was made with):
for a mesh the mod moves itself each tick, as one it skins. 0, `-4` an id that is not
there, `-1` another count or a value not finite.

### `mesh_delete(id) -> i32` — 1.2
0, or `-4` for an id that is not there.

### `mesh_show(id, matrix_ptr, flags) -> i32` — 1.2
Draws the mesh this tick with a column-major 4 × 4 transform (16 × `f32`) in world space,
as `model_show`; call it every tick it should be seen. `flags` 1 draws it in front of the
room, unfogged: a first-person weapon held against a wall is not cut by it. `flags` 2
(1.3, alone or with 1) lights it as the game lights its characters: its colours are
multiplied with the area's light under the mesh (a warm-lit room warms it, a dark corner
darkens it), easing as the mesh moves. Without 2 it is drawn with its own colours only. 0, `-4` an id
that is not there, `-1` a matrix not finite or other flags, `-3` past 32 draws this tick.

SDK: `mesh::Mesh::new(&vertices, &indices, Some((width, height, &rgba)))`,
`mesh.show(&matrix, mesh::FRONT)`, `mesh.update(&vertices)`, `mesh.delete()`.

---

## Settings (`settings`) — 1.1

The mod's own settings pages, declared in `mod.json` `"settings"` (below). Each page is
a row of the camp menu's **Abilities** character list, after the party and the forms
(only while the mod is starting or running); choosing it opens the page's options in
the Config screen's look. Up / Down picks an option, Left / Right changes it (a choice
wraps, a number stops at its ends), Decide flips a toggle (and steps a choice or number
as Right does), Cancel goes back to the list. The page's `help` shows at the bottom.

The game keeps the values per mod in its data folder, `mod-settings/<mod>.json`, and
writes the file at each change. A kept value for an option the mod no longer has, or one
out of the option's range, is dropped: the option has its default. A value changed in
the menu is what the mod reads on its next tick; read the values each tick rather than
once in `init`.

An option is named `"<page>.<option>"` (`"skate.ride_key"`). Its value is an `i32`: a
toggle 0 or 1, a choice the index of the chosen one (from 0, in `mod.json`'s order), a
number its value, a key (1.3) the key code of the Input section (1–93, mouse buttons
included) or 100 + a pad button (100 South .. 115 Right), 0 for none.

A key option (1.3) shows its key's name ("J", "Space", "Pad South"). Decide on it shows
"Press a key" and the next key, mouse button or pad button pressed becomes its value
(the camp takes no other press meanwhile); Escape leaves the old one. Left and Right do
nothing to it.

### `settings_get(id_ptr, id_len) -> i32`
The option's value; `-1` when the mod has no such option (or the name cannot be one).
Numbers are never below 0, so `-1` is always "not there".

### `settings_text(id_ptr, id_len, out, cap) -> i32`
For a choice: copies the chosen one's `"value"` text (its `"title"` when it has no
`"value"`) into `out`, at most `cap` bytes, and returns its full length in bytes (0 for an
empty value). `-1` when the option is not a choice or not there.

SDK: `settings::get(id) -> Option<i32>`, `settings::on(id) -> bool` (a toggle that is
on; false when not there), `settings::text(id) -> Option<String>` (up to 256 bytes),
`settings::key_down(id)` / `settings::key_pressed(id)` (the key option's key or button is
held / went down this tick; these also need the `input` permission).

```rust
let key = match kh2mod::settings::get("skate.ride_key") { Some(1) => Key::K, _ => Key::J };
let board = kh2mod::settings::text("skate.board").filter(|m| !m.is_empty());
```

### `mod.json` `"settings"`

```json
"permissions": ["input", "settings"],
"settings": [
  {
    "id": "skate",
    "title": "Skating",
    "help": "Skate 3 riding. Changes apply at once.",
    "options": [
      { "id": "enabled", "title": "Skating", "kind": "toggle", "default": 1 },
      { "id": "board", "title": "Board", "kind": "choice", "default": 0,
        "choices": [ { "title": "Drawn Keyblade", "value": "" },
                     { "title": "Kingdom Key", "value": "W_EX010" } ] },
      { "id": "ride_key", "title": "Ride key", "kind": "choice", "default": 0,
        "choices": ["J", "K", "G"] },
      { "id": "volume", "title": "Skate sounds", "kind": "number",
        "min": 0, "max": 10, "step": 1, "default": 10 }
    ]
  }
]
```

| Key | Meaning |
| --- | --- |
| page `id` | 1 to 24 of `a-z 0-9 _`; unique in the mod. |
| page `title` | The Abilities row and the page's tab (the id when empty). Up to 40 characters. |
| page `help` | Optional; shown at the bottom of the page. Up to 200 characters. |
| page `options` | 0 to 32 options. |
| option `id` | 1 to 24 of `a-z 0-9 _`; unique on its page. |
| option `title` | Shown on the left (the id when empty). Up to 40 characters. |
| option `kind` | `"toggle"`, `"choice"`, `"number"` or `"key"` (1.3). |
| option `default` | The value at first (and for a dropped kept value), brought into range: toggle 0 / 1 (or `true` / `false`), choice index, number, key as its value or its name (`"J"`, `"Space"`, `"Left Shift"`, `"Mouse Left"`, `"Pad South"`, `"None"`; spaces and case do not matter). When left out: 0, or a number's `min`. |
| `choices` | For a choice: 1 to 32, each text (its title) or `{"title", "value"}` (`value` is what `settings_text` gives, up to 64 characters). |
| `min`, `max`, `step` | For a number: whole numbers with 0 <= `min` <= `max`, `step` 1 or more (default 1). |

At most 8 pages. The menu draws the game's font: letters, digits, space and
`! " % ' * + - . / : ? ,`; other characters show as spaces. Anything written wrong
(a bad id, a kind not listed, a choice with no choices, a number with `min` below 0, too
many pages, options or choices, pages without the `settings` permission) keeps the mod
from running, with the reason on the Mods screen.

---

## Spawn (`spawn`) — 1.3

The game's own enemies, brought into the room by the mod. A kind is the enemy's model
name (as in the game's `obj/` folder); the list holds the fighters the
game can make, one per model.

### `enemy_kind_count() -> i32`, `enemy_kind_name(index, out, cap) -> i32`
How many kinds; the name of kind `index` (its length, `-4` past the end).

### `enemy_spawn(name_ptr, name_len, x, y, z, yaw: f32) -> i32`
Brings one in at the point (field units, the space of `player_position`) facing `yaw`.
It is made as an area's own spawn points' enemies are: it appears a few frames later and
gets its AI then (in a room of a world; the test room's arena gives it none), shows in
`enemy_count` / `enemy_get`, strikes and is struck, and drops what that enemy drops. 0;
`-4` a kind the game cannot make; `-2` while the field does not run (a menu, a load,
off the field); `-3` past 4 a tick; `-1` a bad name or a value not finite. The mods
together keep at most 24 of their enemies alive in the room, and the room at most 64
enemies; past that a spawn is left out (the log has each one made, `mod_spawn`). A
changed area takes them away with the room's own.

### `enemy_spawn_dummy(name_ptr, name_len, x, y, z, yaw: f32) -> i32` — 1.8
As `enemy_spawn`, but a practice dummy: it takes every hit and shows the damage, its HP
never runs out, and its attacks hurt no one. The same returns and limits.

SDK: `spawn::kinds() -> Vec<String>`, `spawn::enemy(kind, at, yaw)`,
`spawn::dummy(kind, at, yaw)` (1.8).

---

## Party (`party`) — 1.4

The members beside Sora and who stands in the field. The reads are the field's (`-2` off
it); a change is asked for now and done on the field's next ticks, in the order asked, as
far as the party can take it (a join waits for a member loading, a member sent out waits
for a change fading). A mod that asks for none of them changes nothing: the game's own
party rules run. [Rewrite design: the original has two members in the field, a world's
guest taking Donald's or Goofy's place, and no mods.]

### `party_manage(on: i32)`
With 1 the mod decides who stands in the field: the game stops putting members in and out
of the field by the world's party row, keeps every member it has (up to three), and its
Party list and Auto Change swap no one but send events 8 and 9 for the mod to act on. The
Party list then lists every member, one out of the field too. With 0 the game takes over
again at once: a third member leaves (its record kept in the save) and the row decides
who stands. Holds until changed; several mods: any one asking keeps it on.

### `party_count() -> i32`, `party_member(index: i32, out: i32) -> i32`
How many members beside Sora (0 to 3), in the party's order (the HP gauges' order: the
third gauge sits above Goofy's). `party_member` writes member `index` into 44 bytes at
`out` and returns 1 (`-1` past the end):

| Offset | Type | Field |
| --- | --- | --- |
| 0 | i32 | character (2 Donald, 3 Goofy, a guest's own id) |
| 4 | i32 | object of its body (0 when not known) |
| 8 | i32 | HP |
| 12 | i32 | max HP |
| 16 | i32 | MP |
| 20 | i32 | max MP |
| 24 | i32 | flags: 1 out of the field (sent out, or left out by the row), 2 held out for now (a Drive form, a summon, a limit, an event), 4 busy (a change asked of it has not ended: a load, a fade), 8 down |
| 28..40 | 3 × f32 | position |
| 40 | f32 | facing (yaw) |

### `party_row(out: i32) -> i32`
The world's party row into four i32 at `out`: Sora's slot, the two in the field and the
reserve, each a member type (1 Donald, 2 Goofy, 3 the world's guest, 0x12 none) with bit
7 set when the story locks it. Returns 1 when the save holds the row, 0 when the world
has none yet (the room's own party stands).

### `party_place(kind: i32) -> i32`
The place's party object for member type `kind` (the area's party list: Mulan's object
for type 3 in the Land of Dragons), or 0 when it has none.

### `party_place_friends(out: i32, cap: i32) -> i32`
The place's own party objects (the area's friends list, who stands in a room with no row)
as i32 into `out`, up to `cap`; returns how many there are.

### `party_object_character(object: i32) -> i32`
The character of one of the place's party objects (`-1` an object the place does not
have, or one that is no party member).

### `party_join(object: i32) -> i32`
The place's party object `object` joins as a member of its own: it loads for a moment,
then stands 200 to 300 units from Sora with its own AI, battle voices and HP gauge.
Event 10 says when it stood (or could not load). 0; `-1` an object the place does not
have; `-3` past three members (those asked for this tick count); `-2` while the field does
not run.

### `party_remove(character: i32) -> i32`
The member leaves the party; its record (HP, MP, equipment) stays in the save. Event 11
says when. The last member stays unless the mod manages the party (`party_manage`). 0; `-1` no such member; `-2` while the field does not run.

### `party_out(character: i32, out: i32) -> i32`
With 1 the member fades out of the field (as a party change's leaver does) and stays out;
with 0 it comes back 200 to 300 units from Sora (one that was down stands with a quarter
of its HP). 0; `-1` no such member; `-2` while the field does not run.

### `party_call(character: i32) -> i32`
Sora calls the member by name: his call motion and the line, as in a party change. 0;
`-1` no such member; `-2` while the field does not run.

The changes together: at most 16 a tick (`-3` past that).

SDK: `party::manage(on)`, `party::members() -> Option<Vec<Member>>`, `party::row()`,
`party::place(kind)`, `party::place_friends()`, `party::object_character(object)`,
`party::join(object)`, `party::remove(character)`, `party::out(character, out)`,
`party::call(character)`, `party::kind_of(character)`, `party::MAX`, `party::kind`.

---

## Net (`net`) — 1.6

UDP packets to and from other games on the player's own network. Only addresses of a
local network are reached or heard: the private ranges (10/8, 172.16/12, 192.168/16),
link-local, loopback, 255.255.255.255 and a private network's own broadcast (`x.y.z.255`).
A packet to anywhere else is refused (`-1`) before it is sent, and packets from elsewhere
are dropped: a mod cannot reach a server on the internet. The Mods screen says a mod with
this permission uses the network, and Windows may ask the player to let the game through
its firewall the first time.

An address is 6 bytes: the four octets, then the port (`u16`, little-endian).

| Function | Does |
| --- | --- |
| `net_open(port) -> i32` | a socket on `port` of every interface (0: any free port; 1..1023 refused), broadcast allowed, never blocking; its handle, `-3` past 4 sockets, `-5` the port is taken |
| `net_close(handle)` | closes it (also when the mod stops) |
| `net_port(handle) -> i32` | the port it is on, `-1` no such socket |
| `net_send(handle, to_ptr, data_ptr, len) -> i32` | sends `len` bytes (at most 8192) to the address at `to_ptr`; bytes sent, `-1` (not a local address, too long, past 64 sends in this tick of the mod's, no such socket), `-5` the system refused |
| `net_recv(handle, out, cap, from_ptr) -> i32` | the next packet that came: its bytes in `out` (cut to `cap`), the sender's address at `from_ptr`; its length, 0 none waiting |
| `net_local_ip(out) -> i32` | writes this PC's address on its network (4 bytes); 0, `-4` none |

The functions answer on every screen, so a lobby on the title keeps its players.

SDK: `net::Socket::open(port)`, `.send(addr, &bytes)`, `.recv(&mut buf) -> Option<(len,
Addr)>`, `.port()`, `.close()`, `net::Addr { ip, port }`, `Addr::broadcast(port)`,
`Addr::parse(text, port)`, `net::local_ip()`, `net::PACKET`.

---

## Session (`session`) — 1.6

What a mod that plays with others asks of the game as a whole.

| Function | Does |
| --- | --- |
| `title_continue() -> i32` | while the mod's title row holds the title (`TITLE_ENTRY`), the sandbox title leaves as its Continue does, to the world map; the title is given back at once. 0, `-2` not on the title |
| `travel(world, area, entrance) -> i32` | goes to field area `area` of world `world` at `entrance` (the numbers `area_id` gives): a room of the same world as a warp, another world as a door to it (the field starts there), from the world map as a landing. Taken when the field or map can go (no menu, no area change, no landing menu); the last ask wins. 0, `-1` a bad number |
| `travel_world_map() -> i32` | from a field to the world map, as a world point's World Map; 0 |
| `debug_menu_allow(on)` | whether F3 opens the debug menu; an open one shuts when it is locked. Back to allowed when the mods stop |

| `area_entrance() -> i32` | the field's place, read together: world × 65536 + area × 256 + the entrance it came in by (the third number `travel` takes); `-2` off the field — 1.7 |

SDK: `session::title_continue()`, `session::travel(world, area, entrance)`,
`session::travel_world_map()`, `session::allow_debug_menu(on)`, `session::entrance()`, `session::place()` (world, area, entrance).

---

## Players (`players`) — 1.7

Other players' Soras in the room and their Gummi ships on the world map, from what their
games send. The game gives this Sora's state as bytes; the mod sends them to the other
games (with `net`, say), whose mods hand them to `other_show`. Each game then shows that
player as another Sora of the room: his own motions, Keyblade and Drive forms, his body
in the way of this Sora's, a few ticks behind his game and gliding between the states it
sent. Each game moves only its own Sora: what another one does is only shown. Outside a duel he is no
lock-on target. Slots are 1 to 3 (0 is this game's own Sora). The bytes are the game's
own and change shape between game versions: send them as they are, to the same version.

| Function | Does |
| --- | --- |
| `player_state(out, cap) -> i32` | this Sora's state this tick in `out`; its length (at most 512), `-2` off the field, `-3` `cap` too small |
| `other_show(slot, tick, ptr, len) -> i32` | another player's state (`player_state`'s bytes from his game), stamped with his game's tick (keep them rising): his Sora comes into the room if not there. 0, `-1` a bad slot or length (bytes that do not read are dropped) |
| `other_hide(slot) -> i32` | his Sora leaves the room; 0 |
| `other_pose(slot, ptr, count, flags) -> i32` | 1.10, sticky: his Sora is drawn in this pose (as `player_set_pose` takes one: `count` matrices of 16 f32, each bone in his root's space, for the body the other players wear on Sora's skeleton) instead of his motion, blended in and out over 8 frames; flags bit 0 puts his Keyblade away. `count` 0 gives him his motion back. A pose that does not hold every bone of the body shown is not drawn. 0, `-1` a bad slot or a number that is not finite, `-3` more than 1024 bones |
| `other_at(slot, out) -> i32` | where the field shows his Sora, or the world map his ship: 7 floats (x, y, z, yaw, the height over his head, then x and y on the HUD canvas); 1 with a canvas point, 0 off the screen, `-4` not shown |
| `other_gauge(slot, out) -> i32` | where the field's party gauge showing him stands (other players fill the party gauges after the members, with Sora's face): 3 floats (x and y of the ring's centre on the HUD canvas, its radius); `-4` while no gauge shows him |
| `ship_state(out) -> i32` | this game's Gummi ship on the world map: 4 floats (x, y, z, yaw); 0, `-2` off the map |
| `other_ship(slot, tick, ptr) -> i32` | another player's ship (4 floats as `ship_state` gives them): a copy of the ship flies there on this map; 0, `-1` a bad slot or a number that is not finite |
| `other_ship_hide(slot) -> i32` | his ship leaves the map; 0 |
| `enemies_state(out, cap) -> i32` | this room's fighting enemies this tick (where each stands, its motion and frame) and their blows on the other players' Soras lately, in `out`; its length (at most 4096), `-2` off the field or while this game shows another's, `-3` `cap` too small |
| `enemies_show(me, tick, ptr, len) -> i32` | another game's enemies (`enemies_state`'s bytes from its game), stamped with its tick: this game places none of its own and shows those where that game has them, in the same room (none in another). `me` is the slot that game shows this game's Sora in: its enemies' blows on him come with them, and this Sora takes each once, with this game's own defence, abilities and HP. 0, `-1` a bad slot or length |
| `enemies_hide() -> i32` | this game runs its own enemies again; 0 |
| `players_seat(seat) -> i32` | this game's seat in the party (0 the host, up to 3), or `-1` out of one: each seat's player shows his own body, Sora's at seat 0, Riku's, Kairi's and Roxas's at 1 to 3, moved by Sora's motions; his Sora's moves and attacks stay Sora's. The other players' bodies follow from their slots. 0, `-1` a bad seat |
| `players_face(seat, out, cap) -> i32` | 1.7: seat `seat`'s HUD face as the field draws it, for the mod's own screens: width and height (u16 each), its layout (0: in Sora's face sheet's places, his three faces; 1: one picture of the whole face), a zero, then straight RGBA. Set once the field has read the party's faces (in a party), and kept over a mod's restart. The byte count, `-2` none for that seat, `-3` `cap` too small, `-1` a bad seat |

With other players' Soras in the room, the game whose enemies the others show sends each
of its enemies after the nearest standing Sora, its own or another player's, and looks for
a nearer one now and then; their blows on another player's Sora show their spark there and
go out in `enemies_state` (as KH Connected's Divided Hearts sends each half's enemies after
its own Sora; the original has one). Hits on the enemies count from every Sora.

When the mods stop every other Sora and ship goes, and this game runs its own enemies again.

SDK: `players::state()`, `players::show(slot, tick, &bytes)`, `players::hide(slot)`,
`players::at(slot) -> Option<Shown>` (`position`, `yaw`, `top`, `screen`), `players::gauge(slot)`,
`players::ship()`, `players::show_ship(slot, tick, position, yaw)`,
`players::hide_ship(slot)`, `players::STATE_BYTES`, `players::enemies()`,
`players::show_enemies(me, tick, &bytes)`, `players::hide_enemies()`, `players::ENEMY_BYTES`,
`players::set_seat(Some(seat))`, `players::pose(slot, &bones, hide_weapon)`,
`players::clear_pose(slot)` (1.10).

### Duels — 1.9

This game's Sora can fight the other players' Soras the mod names (as KH Connected's
duels do). Each game judges its own Sora's blows (his Keyblade's and body's attack
windows, his spells, and since 1.11 every other attack of his side that strikes the room's
enemies: a created move's, a code mod's `attack_sphere`, his party's, a summon's and a limit's
volumes, Strike Raid's thrown Keyblade among them) against the others' bodies as it shows them, with their guards,
their Reflect, the record that lets one attack hit a Sora only so often, and their
flinches: a flinch (a light hit's hurt motion) has no invulnerable frames, a knock-down,
its getting up and a dodge keep theirs. A Sora takes one blow a tick. A Magnet makes him
flinch and pulls him toward it. What lands goes out as bytes for the struck player's game,
which takes it on its own Sora by his own defence, abilities and HP, with the duel's rule
on top: attacks × `damage`, hits on Magic × `magic` instead, and no hit more than
`hit_cap` % of his max HP. The struck game plays the hit's sound and spark and his
reaction; a knock-out is not a game over. While a duel is on the room does not pause, no
door leads out, the Drive gauge works as in battle, the others' Soras can be locked on and
the debug menu's Invincible is turned off.

| Function | Does |
| --- | --- |
| `duel_set(slots, damage, magic, hit_cap, flags) -> i32` | starts a duel against the slots in `slots` (bit 1 slot 1 ... bit 3 slot 3; 0 ends it), with `damage` and `magic` in hundredths (50 to 1000; KH Connected's are 300 and 150), `hit_cap` 1 to 100 (100: no cap; KH Connected's 40), `flags` bit 0 *defender wins* (a blow the striker's game saw land misses if the struck Sora cannot be hit by the time it arrives). Starting one clears the tallies. 0, `-1` a bad number |
| `duel_hits(slot, out, cap) -> i32` | the blows this Sora landed on slot `slot`'s lately (each is in the bytes for 12 ticks, in case one message is lost: the struck game takes each once), for the mod to send to that player's game. The byte count (at most 2048), `-4` none, `-3` `cap` too small, `-1` a bad slot |
| `duel_take(slot, ptr, len) -> i32` | slot `slot`'s blows on this Sora (`duel_hits`'s bytes from that player's game, about this game); they land on the next tick. 0, `-1` a bad slot or length |
| `duel_tally(slot, out) -> i32` | 3 u32 in `out`: blows this Sora landed on slot `slot`'s, slot `slot`'s blows taken here and the HP they took, since the duel began. 1 while a duel is on, 0 not, `-1` a bad slot |
| `duel_refill() -> i32` | this Sora back to full for a new round on the next tick: HP, MP, the Drive gauge, out of any form, up from a knock-out. 0 |
| `duel_speed(hundredths) -> i32` | 1.11. The field's speed while the duel is on, in hundredths of its own (10 to 100; 0 or 100 its own again): the field (motions, effects, physics) steps that much less often, the mod and the network run on (KH Connected's knock-out slow motion is 33 for a second). The duel's end gives it back. 0, `-1` a bad number |
| `duel_effect(id, x, y, z) -> i32` | 1.11. One of the field's system effects (0 to 63; 0 the flash an item gives its user, 16 the level-up sparkle) at a world place, while a duel is on (at most 16 a tick). 0, `-4` no duel, `-1` a bad number |

The bytes are the game's own: send them as they are, to the same version. A mod keeps
the match itself: its rounds, its clock and who won (from HP, `players_state`'s or the
other games'). The game event `Hit` comes for each blow this Sora takes, its attacker
`-33`.

SDK: `duel::start(slots, Rules { damage, magic, hit_cap, defender_wins })`, `duel::stop()`,
`duel::hits(slot)`, `duel::take(slot, &bytes)`, `duel::tally(slot) -> (Tally, bool)`,
`duel::refill()`, `duel::speed(k)` (1.11, `k` of the field's own speed), `duel::effect(id, at)`
(1.11), `duel::HIT_BYTES`. Since 1.11 each `duel_set` that starts or restarts a duel (a
rematch) counts the tallies from 0; 1.9 kept the counts of a duel already on.

---

## Save (`save`) — 1.3

The game's progress: munny, the item stock, Sora's ability slots, the Drive gauge and
story flags. **A save the player makes afterwards keeps what a mod changed**, so the Mods
screen shows a mod with this permission with a warning in its colour. Reads answer in the
field (`-2` off it, or in a room without that state, such as the test room's arena for
munny). Changes are taken only while the field runs (`-2` in a menu, a load, a cutscene or
off the field), applied after the mod's tick in the order asked, and written to the log
(`mod_save`).

| Function | Does |
| --- | --- |
| `munny() -> i32` | munny, `-2` none |
| `munny_set(n) -> i32` | sets it (kept to 0..999,999) |
| `item_count(id) -> i32` | how many of item `id` (the game's item number) the stock holds |
| `item_set(id, count) -> i32` | sets that (0..99; 0 takes the item out); the room's stock and the camp's |
| `ability_slots(out, cap) -> i32` | writes Sora's 80 ability slots (`u16` each: the ability number, bit 15 equipped, 0 empty); how many written |
| `ability_slot_set(index, value) -> i32` | writes slot `index` (0..79); his abilities are rebuilt from the slots as when the camp menu closes |
| `drive_gauge(out) -> i32` | writes 3 × `i32`: the part of a bar filled, full bars, bars; returns 1 |
| `drive_gauge_set(level, max) -> i32` | full bars and bars (`level` ≤ `max` ≤ 9; `-1` else) |
| `story_flag(flag) -> i32` | 1 set, 0 not, `-2` without an area |
| `story_flag_set(flag, on) -> i32` | sets a story flag (its script runs, as when the game sets it) or clears it (nothing runs) |

Changing story flags can put a world in a state the game never reaches on its own: change
only flags whose meaning you know. Numbers are the game's own; items and abilities have
names through `item_find` / `item_name` (1.3), story flags have none.

SDK: `save::munny()`, `save::set_munny(n)`, `save::item_count(id)`, `save::set_item(id,
n)`, `save::ability_slots()`, `save::set_ability_slot(i, v)`, `save::EQUIPPED`,
`save::drive_gauge()`, `save::set_drive_gauge(level, max)`, `save::story_flag(f)`,
`save::set_story_flag(f, on)`.

---

## Limits

| Limit | Default | Most (`"limits"` in mod.json) | Past it |
| --- | --- | --- | --- |
| Memory | 256 MiB | 2048 MiB (`memory_mb`) | memory.grow traps: the mod is off |
| Time per tick | 16 ms | 50 ms (`tick_ms`) | the tick is cut: the mod is off |
| Time of `kh2_init` | 60 s | 300 s (`init_s`) | the mod is off |
| One long tick (`tick_budget`) | — | 5 s, every 60 ticks at most | the mod is off |
| Cache | 512 MiB | 8192 MiB (`cache_mb`) | `cache_write` returns `-3` |
| Module | 64 MiB | — | not run |

The time is wall-clock time measured to about a millisecond; a slow PC gives a mod less
work per tick. The Mods screen shows each mod's mean tick time.

## Not in v1

Each of these would come with a later API version:

- Blending two motions of a shown game model or posing its bones one by one
  (`model_play` plays one motion; a mod's own mesh can be moved vertex by vertex with
  `mesh_update`); shadows under a mod's meshes and models.
- Model files from the mod itself: a mod builds its meshes in code, or decodes a file it
  carries or `needs`, and hands `mesh_create` the triangles.
- Objects other than enemies brought into the room; the game's own motions on Sora and
  its effects by id.
- Sound formats other than .wav and .ogg: a mod decodes those in its own code and hands
  `sound_create` or `stream_push` the samples.
- Party members' actions and AI (the `party` group, 1.4, reads them and decides who
  stands in the field); Drive forms, magic and
  commands by id.
- Menus and the camp of the mod's own (beyond its settings pages, `settings`); save
  files themselves (the progress in them is `save`).
- A rebinding screen (a key option on a settings page, 1.3, sets one key).
- Models, meshes and control off the field, and drawing or sound in cutscenes, the
  ending, the Gummi Ship and the launcher (the title screen and the world map draw a
  mod's HUD and play its sound).
- Running other programs on the player's PC.
- Networking and talking between mods: a mod reaches no network and no other mod, by
  design.
