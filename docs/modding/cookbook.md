<h1 align="center">Code mod cookbook</h1>

<p align="center">
  <b>Short, working recipes to copy into your own mod.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <a href="README.md">Modding</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <b>Cookbook</b> ·
  <a href="api-reference.md">API reference</a> ·
  <a href="testing.md">Testing</a> ·
  <a href="publishing.md">Publishing</a> ·
  <a href="MOD-TERMS.md">Terms</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [A key that toggles something (`input`)](#a-key-that-toggles-something-input)
- [Know the screen (no permission)](#know-the-screen-no-permission)
- [Do nothing in menus and loads](#do-nothing-in-menus-and-loads)
- [A meter on the HUD (`hud`)](#a-meter-on-the-hud-hud)
- [Count events (no permission)](#count-events-no-permission)
- [Each hit, with who and where (no permission)](#each-hit-with-who-and-where-no-permission)
- [Stop Sora attacking (`player`, `control`)](#stop-sora-attacking-player-control)
- [Notice when an attack starts (`player`)](#notice-when-an-attack-starts-player)
- [Hold Sora still, or move him yourself (`control`)](#hold-sora-still-or-move-him-yourself-control)
- [Your own camera (`camera`, `player`)](#your-own-camera-camera-player)
- [Pose Sora (`player`, `control`)](#pose-sora-player-control)
- [Look at the floor below a point (`world`)](#look-at-the-floor-below-a-point-world)
- [A picture on the HUD (`hud`)](#a-picture-on-the-hud-hud)
- [A sound (`sound`)](#a-sound-sound)
- [A data file of your own (no permission, `"api": "1.13"`)](#a-data-file-of-your-own-no-permission-api-113)
- [Your own music (`sound`, `"api": "1.14"`)](#your-own-music-sound-api-114)
- [Your own font (`hud`, `"api": "1.14"`)](#your-own-font-hud-api-114)
- [The game's own font, icons and a scrolling list (`hud`, `"api": "1.14"`)](#the-games-own-font-icons-and-a-scrolling-list-hud-api-114)
- [Read a file the player owns (`needs`, `cache`)](#read-a-file-the-player-owns-needs-cache)
- [Strike enemies around Sora (`attack`, `player`)](#strike-enemies-around-sora-attack-player)
- [Show one of the game's models (`models`, `player`)](#show-one-of-the-games-models-models-player)
- [A model of your own (`models`, `"api": "1.14"`)](#a-model-of-your-own-models-api-114)
- [A mesh of your own (`models`)](#a-mesh-of-your-own-models)
- [A setting the player changes (`settings`)](#a-setting-the-player-changes-settings)
- [Turn the camera with the mouse (`input`, `camera`, `player`)](#turn-the-camera-with-the-mouse-input-camera-player)
- [A button the player clicks (`input`, `hud`)](#a-button-the-player-clicks-input-hud)
- [Bring in enemies (`spawn`, `player`)](#bring-in-enemies-spawn-player)
- [Give the player something (`save`)](#give-the-player-something-save)
- [Spells, Drive forms and the party's numbers (`save`, `party`, `"api": "1.14"`)](#spells-drive-forms-and-the-partys-numbers-save-party-api-114)
- [The room's people, chests and prizes (`world`, `spawn`, `"api": "1.14"`)](#the-rooms-people-chests-and-prizes-world-spawn-api-114)
- [A sound that follows something (`sound`, `enemies`, `"api": "1.14"`)](#a-sound-that-follows-something-sound-enemies-api-114)
- [Touch (`input`, `"api": "1.14"`)](#touch-input-api-114)
- [A place to talk at, with a question (`control`, `"api": "1.15"`)](#a-place-to-talk-at-with-a-question-control-api-115)
- [A cutscene from code (`session`, `"api": "1.15"`)](#a-cutscene-from-code-session-api-115)
- [Strike Sora as an enemy does (`attack`, `"api": "1.15"`)](#strike-sora-as-an-enemy-does-attack-api-115)
- [A spell of the mod's own in the Magic list (`control`, `attack`, `"api": "1.16"`)](#a-spell-of-the-mods-own-in-the-magic-list-control-attack-api-116)
- [Have Sora act (`control`, `"api": "1.16"`)](#have-sora-act-control-api-116)
- [A power-up for ten seconds (`control`, `attack`, `"api": "1.16"`)](#a-power-up-for-ten-seconds-control-attack-api-116)
- [A reward for a cleared mission (`world`, `save`, `"api": "1.17"`)](#a-reward-for-a-cleared-mission-world-save-api-117)
- [A shop that sells the mod's item (`world`, `save`, `control`, `"api": "1.17"`)](#a-shop-that-sells-the-mods-item-world-save-control-api-117)
- [A wall, a locked door and a dark room (`room`, `world`, `"api": "1.18"`)](#a-wall-a-locked-door-and-a-dark-room-room-world-api-118)
- [A person or a chest of the mod's own (`models`, `control`, `save`, `room`, `"api": "1.18"`)](#a-person-or-a-chest-of-the-mods-own-models-control-save-room-api-118)
- [Direct an enemy (`enemies`, `spawn`, `attack`, `"api": "1.18"`)](#direct-an-enemy-enemies-spawn-attack-api-118)
- [A spell's fire where you want it (`models`, `"api": "1.19"`)](#a-spells-fire-where-you-want-it-models-api-119)
- [A video, a fade and a shake (`hud`, `camera`, `"api": "1.19"`)](#a-video-a-fade-and-a-shake-hud-camera-api-119)
- [Text in the player's language (no permission, `"api": "1.19"`)](#text-in-the-players-language-no-permission-api-119)
- [Long music from a file (`sound`, `"api": "1.19"`)](#long-music-from-a-file-sound-api-119)
- [The player pressed Jump, on any device (`input`, `"api": "1.20"`)](#the-player-pressed-jump-on-any-device-input-api-120)
- [A page of your own in the camp menu (`hud`, `input`, `"api": "1.20"`)](#a-page-of-your-own-in-the-camp-menu-hud-input-api-120)
- [The hour on the player's clock (no permission, `"api": "1.20"`)](#the-hour-on-the-players-clock-no-permission-api-120)
- [Another player as another character (`players`, `models`, `"api": "1.20"`)](#another-player-as-another-character-players-models-api-120)
- [Who stands beside Sora (`party`)](#who-stands-beside-sora-party)
- [A row of your own on the title screen (`input`, `hud`, `session`)](#a-row-of-your-own-on-the-title-screen-input-hud-session)
- [Your own command in the deck's Party row (`control`)](#your-own-command-in-the-decks-party-row-control)
- [Go to another room, world or the world map (`world`, `session`, `input`, `hud`)](#go-to-another-room-world-or-the-world-map-world-session-input-hud)
- [Packets between games on one network (`net`)](#packets-between-games-on-one-network-net)
- [Another player's Sora in the room (`players`, `net`, `world`, `hud`)](#another-players-sora-in-the-room-players-net-world-hud)
- [A duel between two players (`players`, `net`, `player`)](#a-duel-between-two-players-players-net-player)
- [A loading step (no permission)](#a-loading-step-no-permission)
- [Keep things fast](#keep-things-fast)
- [Use other crates](#use-other-crates)

</details>

Short recipes with the Rust SDK. Each names the `mod.json` permissions it needs. All
assume `use kh2mod::prelude::*;` and code inside `impl Mod for YourMod`. The full API is
in [api-reference.md](api-reference.md).

A recipe that says it needs `"api": "1.N"` uses something added in that version: write
that number (or a later one) as `"api"` in `mod.json`. A recipe that says nothing works
with `"api": 1`. With `"api": "1.3"` or later the mod is ticked on every screen, so
guard what belongs to the field as "Do nothing in menus and loads" shows.

## A key that toggles something (`input`)

```rust
// in init
let toggle = Binding::new("Toggle", Some(Key::F6), Some(Button::Select)).ok_or("no binding")?;
// in tick
if self.toggle.pressed() {
    self.on = !self.on;
}
```

`pressed()` is true on the one tick the key went down. Mouse buttons are keys too
(`Key::MouseLeft`).

## Know the screen (no permission)

```rust
// needs "api": "1.3": such mods are ticked on every screen
match Screen::now() {
    Screen::Title => { /* count the time on the title, read input */ }
    s if s.in_field() => self.field_tick(),
    _ => {}
}
```

On the title screen and the world map the mod's HUD is drawn and its own sound plays:

```rust
if Screen::now() == Screen::Title {
    hud::text(40., 680., 20., Color::WHITE, "My Mod 1.0 is on");
}
```

Elsewhere off the field (cutscenes, the Gummi Ship) nothing of it is drawn.

## Do nothing in menus and loads

```rust
let field = Field::now();
if !field.running() {
    return; // a menu is open, or the area is changing
}
```

Mods are ticked while menus are open, so a HUD can hide itself there
(`field.menu()`).

## A meter on the HUD (`hud`)

```rust
let [_, _, right, bottom] = hud::canvas();
let (x, y, w, h) = (right - 300., bottom - 60., 260., 14.);
hud::rect(x - 3., y - 3., w + 6., h + 6., Color(0, 0, 0, 170));    // frame
hud::rect(x, y, w * self.value / self.max, h, Color::rgb(90, 200, 110));
hud::text_with(x - 10., y - 6., 20., Color::WHITE, 1., hud::Face::Bold, "STAMINA");
```

Anchor to `hud::canvas()` so the meter stays in the corner on ultrawide windows.
Full example: `modding/examples/stamina`.

## Count events (no permission)

```rust
for e in events::all() {
    match e {
        Event::EnemyDefeated { .. } => self.defeated += 1,
        Event::HitDealt { damage, .. } => self.damage += damage as i64,
        Event::HitTaken { damage, .. } => self.taken += damage as i64,
        Event::AreaChanged { world, area } => kh2mod::info!("area {world}:{area}"),
        _ => {}
    }
}
```

Full example: `modding/examples/hud-counter`.

## Each hit, with who and where (no permission)

```rust
// needs "api": "1.3"
for e in events::all() {
    if let Event::Hit { damage, target, attacker, at, guarded } = e {
        match (attacker, target) {
            (Who::Sora, Who::Enemy(_)) => self.combo_damage += damage,
            (Who::Enemy(_), Who::Sora) if guarded => self.blocks += 1,
            (_, Who::Party(n)) => self.party_hits[n as usize % 3] += 1,
            _ => {}
        }
        self.last_hit_at = at;
    }
}
```

`Event::HitDealt` and `Event::HitTaken` still come too (one per tick, from HP going
down); `Event::Hit` is one per hit as the game lands it, guards included.

## Stop Sora attacking (`player`, `control`)

```rust
use kh2mod::control;
let tired = self.stamina < 20.;
control::block(if tired { control::ATTACK } else { 0 });
```

Blocks hold until changed, so set the mask every tick from your own state. Combine bits:
`control::ATTACK | control::JUMP`.

## Notice when an attack starts (`player`)

```rust
let action = player::action();
if action.is_attack() && action != self.last {
    // a new swing (each combo step is a new attack record)
}
self.last = action;
```

## Hold Sora still, or move him yourself (`control`)

```rust
use kh2mod::control;
control::lock(true);                        // pad no longer reaches him
let mut p = player::position();
p[1] += 2.0;                                // rise 2 units a tick
control::set_position(p);                   // applied after his move this tick
control::set_yaw(player::yaw() + 0.05);     // turn
// later
control::lock(false);
```

## Your own camera (`camera`, `player`)

```rust
use kh2mod::camera;
let p = player::position();
let yaw = player::yaw();
let back = [p[0] - yaw.sin() * 400., p[1] + 220., p[2] - yaw.cos() * 400.];
camera::look_at(back, [p[0], p[1] + 100., p[2]], 0.9);
// to give it back:
camera::release();
```

The override holds every frame until released. `camera::fov()` and `camera::matrix()`
read the game's camera before you take it.

## Pose Sora (`player`, `control`)

```rust
use kh2mod::control;
let mut bones = player::bones();            // root space, as last drawn
let rest = player::rest_bones();            // bind pose
// ... change bones[i] (column-major 4x4) ...
control::set_pose(&bones);                  // drawn from the next frame
// back to the game's motion:
control::clear_pose();
```

A pose must hold every bone. `player::bone_parents()` gives the hierarchy, so a mod can
rebuild bone matrices from its own local rotations.

## Look at the floor below a point (`world`)

```rust
use kh2mod::world;
let p = player::position();
if let Some(hit) = world::raycast([p[0], p[1] + 50., p[2]], [p[0], p[1] - 1000., p[2]]) {
    let floor_y = hit.point[1];
}
```

`world::triangles()` gives every collision triangle of the area for a physics engine of
your own (rebuild it on `Event::AreaChanged`).

## A picture on the HUD (`hud`)

```rust
// in init: a 2x2 checker, RGBA
let rgba = [255,255,255,255, 0,0,0,255, 0,0,0,255, 255,255,255,255];
let tex = hud::Texture::new(2, 2, &rgba).ok_or("no texture")?;
// in tick
hud::image(self.tex, 100., 100., 64., 64., Color::WHITE);
```

A PNG of your own (`"api": "1.13"`): put it in the mod's `assets/images/` folder and the
game decodes it.

```
mods/my-mod/
  mod.json
  src/lib.rs
  assets/
    images/icon.png
    sounds/jump.ogg
    data/levels.json
```

```rust
// in init: the path starts below assets/
let (icon, [w, h]) = hud::Texture::from_asset("images/icon.png")
    .map_err(|e| format!("images/icon.png: {e}"))?;
// in tick
hud::image(self.icon, 100., 100., w as f32, h as f32, Color::WHITE);
```

`pack.ps1` and `pack.sh` put the `assets` folder into the `.kh2mod`. Load in `init`:
decoding takes longer than a tick has for a large picture. A PNG must be 8 bits a channel;
a `.dds` works too. Up to 2048 a side.

For a game older than 1.13, put the bytes in your module with `include_bytes!` and decode
them in `init` with a pure-Rust decoder crate (check that it builds for
`wasm32-unknown-unknown`).

## A sound (`sound`)

```rust
use kh2mod::sound::Sound;
// in init: one second of a 440 Hz tone, mono 48 kHz
let samples: Vec<i16> = (0..48_000)
    .map(|i| ((i as f32 * 440. * std::f32::consts::TAU / 48_000.).sin() * 8000.) as i16)
    .collect();
let beep = Sound::new(1, 48_000, &samples, None).ok_or("no sound")?;
// in tick
if self.toggle.pressed() {
    beep.play(1.0, 1.0, 0.0);
}
```

The game's own menu and field sounds play by name (`"api": "1.3"`):

```rust
if self.toggle.pressed() {
    sound::play_game("decide", 1.0, 1.0, 0.0);
}
```

`sound::game_names()` lists the names (`cursor`, `cannot`, `chest_open`, ...).

A sound file of your own, decoded by the game. From `assets/sounds/` (`"api": "1.13"`):

```rust
// in init: assets/sounds/jump.ogg (a .ogg or a .wav)
let (jump, _frames) = Sound::from_asset("sounds/jump.ogg", None)
    .map_err(|e| format!("sounds/jump.ogg: {e}"))?;
// in tick
jump.play(1.0, 1.0, 0.0);
```

Or compiled into the module (`"api": "1.3"`):

```rust
static JUMP: &[u8] = include_bytes!("../assets/sounds/jump.ogg");
let (jump, _frames) = Sound::load(JUMP, None).ok_or("jump.ogg did not load")?;
```

Load in `init`: decoding a long file takes longer than a tick has.

## A data file of your own (no permission, `"api": "1.13"`)

Any other file the mod brings goes under `assets/` too, and is read back whole:

```rust
// in init: assets/data/levels.json
let text = assets::text("data/levels.json").map_err(|e| format!("levels.json: {e}"))?;
// every file the mod has, by its path below assets/
for path in assets::list() {
    log::info(&path);
}
```

Only the mod's own `assets/` folder can be read this way, and nothing can be written
there. For something the mod writes and keeps, use the cache.

For generated audio, push about 800 stereo frames a tick with `sound::stream_push`, and
keep `sound::stream_queued()` between one and three ticks' worth.

## Your own music (`sound`, `"api": "1.14"`)

```rust
use kh2mod::sound::{Sound, music};
// in init: assets/sounds/theme.ogg, 30 s at 44,100 Hz, going round from second 2 to its end
let (theme, _) = Sound::from_asset("sounds/theme.ogg", Some((88_200, 1_323_000)))
    .map_err(|e| format!("theme.ogg: {e}"))?;

// when the mod's part of the game starts: the field's music out, the mod's in
let _ = music::hold_game(true, 30);
let _ = music::play(theme, 1.0, 30);

// when it ends: the mod's out, the field's back from where it waited
let _ = music::stop(30);
let _ = music::hold_game(false, 60);
```

The loop's two numbers are frames; its end must not be past the clip's last frame (the
length `from_asset` returns), or the clip plays once and stops.

`music::play_game(track, gain, fade)` plays one of the game's own tracks instead (the
number in its `bgm/music<NNN>` file name), read from the player's install. The game gives
the field's music back by itself when the mod is turned off. A long track is kept decoded
in memory (it counts against the mod's 32 MiB of samples): keep music mono or at 22,050 Hz
when it is long.

## Your own font (`hud`, `"api": "1.14"`)

```rust
use kh2mod::hud::Font;
// in init: assets/fonts/title.ttf
let title = Font::from_asset("fonts/title.ttf").map_err(|e| format!("title.ttf: {e}"))?;

// each tick: centred at the top, sized to fit 600 units
let text = "ROUND ONE";
let mut size = 64.;
if let Some(s) = title.text_size(size, text) {
    size *= (600. / s.width).min(1.);
}
title.text(640., 40., size, Color::WHITE, 0.5, text);
```

Ship only fonts whose licence lets you (many free fonts do; the fonts on your PC mostly
do not).

## The game's own font, icons and a scrolling list (`hud`, `"api": "1.14"`)

The game's font and icons are read from the player's game, so they work only in a field
(`Err(Unavailable)` elsewhere), and your mod ships none of them.

```rust
use kh2mod::hud::{self, Button};

// A button prompt: the picture of Triangle for the pad in use, then a line.
let _ = hud::icon(hud::button_icon(Button::Triangle), 40., 600., 28., Color::WHITE);
let _ = hud::game_text(74., 602., 18., Color::WHITE, 0., "Open the shop");

// A list taller than its box: draw every row, let the clip cut them.
let (x, y, w, h) = (900., 200., 300., 240.);
hud::rect(x, y, w, h, Color(0, 0, 0, 170));
let _ = hud::clip(x, y, w, h);
for (i, item) in self.stock.iter().enumerate() {
    let row = y + 4. + i as f32 * 26. - self.scroll;
    if let Some(icon) = names::icon(*item) {
        let _ = hud::icon(icon, x + 6., row, 24., Color::WHITE);
    }
    let name = names::item(*item).unwrap_or_default();
    let _ = hud::game_text(x + 36., row, 18., Color::WHITE, 0., &name);
}
hud::clip_clear();
```

`hud::game_text_size(18., "...")` gives a line's width for centring it or fitting it to a
box.

## Read a file the player owns (`needs`, `cache`)

`mod.json`:

```json
"needs": [{ "id": "disc", "title": "Your game disc image", "kind": "file",
            "why": "Its animations are read from your own copy." }]
```

```rust
use kh2mod::{cache, needs};
use std::io::{Read, Seek, SeekFrom};

fn init() -> Result<Self, String> {
    if cache::size("prepared/table.bin").is_none() {
        let mut disc = needs::File::open("disc").map_err(|e| format!("Choose your disc image in the launcher's Settings ({e})"))?;
        disc.seek(SeekFrom::Start(0x10000)).map_err(|e| e.to_string())?;
        let mut table = vec![0; 4096];
        disc.read_exact(&mut table).map_err(|e| e.to_string())?;
        cache::write("prepared/table.bin", &table).map_err(|e| e.to_string())?;
    }
    let table = cache::read("prepared/table.bin").map_err(|e| e.to_string())?;
    // ...
}
```

Prepare once in `init` (up to `limits.init_s`) and keep the result in the cache. Never
ship data from the disc in your mod (the [terms](MOD-TERMS.md)).

## Strike enemies around Sora (`attack`, `player`)

```rust
use kh2mod::attack;
// every tick the shock wave is out; key 1 strikes each enemy once
if self.wave_ticks > 0 {
    let p = player::position();
    let r = 100. + (30 - self.wave_ticks) as f32 * 10.;
    let _ = attack::sphere(1, attack::DEFAULT, [p[0], p[1] + 80., p[2]], r);
    self.wave_ticks -= 1;
}
```

Leave key 1 out for a tick (or use key 2) and the next wave can strike the same enemies
again. The damage, element and flinch are the ATKP row's; `attack::DEFAULT` is the
Keyblade's first combo hit.

## Show one of the game's models (`models`, `player`)

```rust
use kh2mod::model;
// a skateboard under Sora's feet, turned with him
let p = player::position();
let board = model::place([p[0], p[1] + 5., p[2]], player::yaw(), 1.0);
let _ = model::show("F_TT010", &board); // every tick it should be seen
```

To animate it, play one of its own motions (`"api": "1.3"`):

```rust
// a character model of the game's obj/ folder (self.name), its motion 0 looping,
// lit like the room's characters
let t = self.ticks as f32;
let _ = model::play(&self.name, &board, 0, t, model::LOOP | model::LIT);
self.ticks += 1;
```

`model::motion_length(name, motion)` gives a motion's length in ticks once it is read.

The first `show` reads the model, so it appears a few frames later.
`model::bounds(name)` gives its size once read (to sit it on the floor, or to scale
it). `player::weapon_model()` names the Keyblade in his hand, to draw a copy of it
elsewhere (with `control::hide_weapon(true)` to hide the one in his hand).

## A model of your own (`models`, `"api": "1.14"`)

```rust
use kh2mod::model;
// in init: assets/models/statue.glb, exported from Blender as one .glb
let statue = model::Asset::load("models/statue.glb").map_err(|e| format!("statue.glb: {e}"))?;

// each tick it should be seen: three metres in front of where Sora started
let _ = statue.show(&model::place(self.spot, 0., 1.0), 0);
```

A `.glb` is drawn as it is, a metre a metre; scale it with the last number of `place`. It
does not animate: move it with the matrix, or bring a model in the game's own format
(`.mdlx`, with a `.mset` beside it for motions) and use `statue.play(&m, 0, t, model::LOOP)`.
`statue.bounds()` gives its size once it is read.

To put a picture of the mod's on a model it shows (one of its own, or one of the game's):

```rust
let (paint, _) = hud::Texture::from_asset("images/board_paint.png").map_err(|e| format!("{e}"))?;
// the skateboard this mod draws, its first texture replaced
let _ = model::texture("F_TT010", 0, Some(paint));
// later: its own texture back
let _ = model::texture("F_TT010", 0, None);
```

Only the copies this mod draws change. The picture is drawn with the model's own texture
coordinates, so lay it out like the texture it replaces.

## A mesh of your own (`models`)

```rust
use kh2mod::mesh::{self, Mesh, Vertex};
// in init: one red triangle, 100 units across
let v = |x: f32, y: f32| Vertex {
    position: [x, y, 0.], normal: [0., 0., 1.], uv: [0., 0.], color: Color(255, 60, 60, 255),
};
let tri = Mesh::new(&[v(-50., 0.), v(50., 0.), v(0., 100.)], &[0, 1, 2], None)
    .map_err(|e| format!("mesh: {e:?}"))?;
// in tick: above Sora's head
let p = player::position();
let _ = tri.show(&model::place([p[0], p[1] + 200., p[2]], player::yaw(), 1.0), 0);
```

The game adds no shading: put it in the vertex colours. `mesh::LIT` in `show`'s flags
(`"api": "1.3"`) also takes the room's light, as Sora does: `tri.show(&m, mesh::LIT)`. A
picture (`Some((width, height, &rgba))`) is multiplied with them. To move its corners
every tick (a mesh you skin yourself), `tri.update(&vertices)` with as many as it was
made with. `mesh::FRONT` draws it in front of the room, for a first-person weapon.
Needs `"api": "1.2"`.

## A setting the player changes (`settings`)

`mod.json` (and `"settings"` in `"permissions"`, `"api": "1.1"` or later):

```json
"settings": [{ "id": "main", "title": "My Mod", "options": [
  { "id": "enabled", "title": "Turned on", "kind": "toggle", "default": 1 },
  { "id": "size", "title": "Size", "kind": "number", "min": 1, "max": 10, "default": 5 }
]}]
```

```rust
// in tick: read them every tick, a change in the menu shows on the next one
if !settings::on("main.enabled") {
    return;
}
let size = settings::get("main.size").unwrap_or(5);
```

The page is a row of the camp menu's Abilities screen.

A key the player picks (`"api": "1.3"`, and `"input"` in `"permissions"`):

```json
{ "id": "ride", "title": "Ride key", "kind": "key", "default": "J" }
```

```rust
if settings::key_pressed("main.ride") {
    self.riding = !self.riding;
}
```

On the page, Decide on "Ride key" and press any key, mouse button or pad button.

## Turn the camera with the mouse (`input`, `camera`, `player`)

```rust
// needs "api": "1.1"
input::capture_mouse(true);               // hides and holds the pointer while the field runs
let (dx, dy) = input::mouse_delta();      // pixels since the last tick
self.yaw -= dx * 0.004;
self.pitch = (self.pitch - dy * 0.004).clamp(-1.2, 1.2);
let p = player::position();
let eye = [p[0], p[1] + 150., p[2]];
let look = [
    eye[0] + self.yaw.sin() * self.pitch.cos(),
    eye[1] + self.pitch.sin(),
    eye[2] + self.yaw.cos() * self.pitch.cos(),
];
camera::look_at(eye, look, 1.1);
```

`input::capture_mouse(false)` and `camera::release()` give both back.

## A button the player clicks (`input`, `hud`)

```rust
// needs "api": "1.3"
let (x, y, w, h) = (560., 600., 160., 48.);
let over = input::mouse_position()
    .is_some_and(|(px, py)| px >= x && px < x + w && py >= y && py < y + h);
hud::rect(x, y, w, h, if over { Color(90, 140, 255, 220) } else { Color(40, 40, 60, 200) });
hud::text_with(x + w / 2., y + 12., 24., Color::WHITE, 0.5, hud::Face::Body, "Start");
if over && input::key_pressed(Key::MouseLeft) {
    self.started = true;
}
```

The pointer is in the HUD's own canvas units, so the same numbers draw the button and
test it.

## Bring in enemies (`spawn`, `player`)

`mod.json`: `"permissions": ["spawn", "player"]`, `"api": "1.3"`.

```rust
// a wave of three around Sora when the player presses the mod's key
if self.wave.pressed() {
    let p = player::position();
    let kind = spawn::kinds().into_iter().next().unwrap_or_default();
    for k in 0..3 {
        let a = k as f32 * std::f32::consts::TAU / 3.;
        let at = [p[0] + a.sin() * 400., p[1], p[2] + a.cos() * 400.];
        let _ = spawn::enemy(&kind, at, a + std::f32::consts::PI);
    }
}
```

`spawn::kinds()` lists the model names the game can bring in; keep a kind by its name, not by its
place in the list.

## Give the player something (`save`)

`mod.json`: `"permissions": ["save", ...]`, `"api": "1.3"` (the Mods screen warns about
this permission: a save keeps what the mod changed).

```rust
// a reward for a challenge the mod runs
if self.won && !self.paid {
    if let Some(m) = save::munny() {
        self.paid = save::set_munny(m + 500).is_ok();
    }
    if let Some(potion) = names::find("Potion") {
        let n = save::item_count(potion).unwrap_or(0);
        let _ = save::set_item(potion, n.saturating_add(1).min(99));
    }
}
```

`names::find` gives the game's number for an item or ability name, from the player's own
install; `names::ability(slot)` names an ability slot:

```rust
for slot in save::ability_slots().unwrap_or_default() {
    if let Some(name) = names::ability(slot) {
        let on = slot & save::EQUIPPED != 0;
        kh2mod::info!("{name}: {}", if on { "equipped" } else { "off" });
    }
}
```

A change is taken only while the field runs; in a menu it returns `Err`, so try again a
later tick.

## Spells, Drive forms and the party's numbers (`save`, `party`, `"api": "1.14"`)

```rust
use kh2mod::save::{self, Magic};
use kh2mod::party;

// Teach Fire if Sora has none, and raise Cure one level (3 is the top).
if save::magic_level(Magic::Fire) == Some(0) {
    let _ = save::set_magic_level(Magic::Fire, 1);
}
if let Some(cure) = save::magic_level(Magic::Cure) {
    let _ = save::set_magic_level(Magic::Cure, (cure + 1).min(3));
}

// Valor Form is form 1: its own level, and whether Sora has it.
if let Some(valor) = save::form(1) {
    kh2mod::info!("Valor level {}, owned {}", valor.level, valor.owned);
}

// Heal every member that stands to half its HP at least.
for (i, m) in party::members().unwrap_or_default().into_iter().enumerate() {
    if !m.down && m.hp < m.max_hp / 2 {
        let _ = party::set_hp(m.character, m.max_hp / 2);
    }
    if let Some(s) = party::stats(i) {
        kh2mod::info!("member {}: Strength {}, Defense {}", m.character, s.strength, s.defense);
    }
}
```

A Drive form's level and the summons' level (`save::summon_level()`) are read only. A
member that is down stays down: `party::out(character, false)` brings one back.

## The room's people, chests and prizes (`world`, `spawn`, `"api": "1.14"`)

```rust
use kh2mod::world::{self, ChestState, PrizeKind};
use kh2mod::spawn;

// How many chests of this room are still closed, for a mod's own HUD line.
let closed = world::chests()
    .unwrap_or_default()
    .iter()
    .filter(|c| c.state == ChestState::Closed)
    .count();

// The nearest person Sora can talk to.
let nearest = world::npcs().unwrap_or_default().into_iter().filter(|n| n.talks).min_by(|a, b| {
    let d = |n: &world::Npc| (n.position[0] - at[0]).powi(2) + (n.position[2] - at[2]).powi(2);
    d(a).total_cmp(&d(b))
});

// A reward: three big HP orbs above a place.
for _ in 0..3 {
    let _ = spawn::drop_prize(PrizeKind::BigHp, [at[0], at[1] + 60., at[2]]);
}
```

`Event::TalkStarted { talk, .. }` says when Sora begins a talk; `talk` is the same number
`Npc::talk` holds. In the test room's arena (no area of the game) the three lists are
`None`.

## A sound that follows something (`sound`, `enemies`, `"api": "1.14"`)

```rust
use kh2mod::sound::Follow;

// A hum on an enemy for as long as it lives.
if let Some(voice) = self.hum.play_at(0.8, 1.0, enemy.position) {
    let _ = voice.follow(0.8, Follow::Enemy(enemy.id));
    self.hums.push((enemy.id, voice));
}
// ... on Event::EnemyDefeated { enemy: defeated }: stop that voice
self.hums.retain(|(id, voice)| {
    if *id == defeated {
        voice.stop();
    }
    *id != defeated
});

// A sound on a model the mod itself moves: place it each tick.
let _ = self.engine_voice.move_to(1.0, self.car_position);
```

A clip is as long as its samples: for a sound that lasts, give `sound_create` a clip that
loops well and start it again when it ends, or use the stream.

## Touch (`input`, `"api": "1.14"`)

```rust
use kh2mod::input::{self, TouchPhase};

for t in input::touches() {
    // A button the mod draws at (40, 600), 120 by 80, in the HUD's coordinates.
    let inside = (40.0..160.0).contains(&t.x) && (600.0..680.0).contains(&t.y);
    if inside && t.phase == TouchPhase::Began {
        self.pressed = true;
    }
}
```

The game's own touch controls get the same fingers: keep a mod's buttons clear of them.

## A place to talk at, with a question (`control`, `"api": "1.15"`)

A prompt on Triangle at a place, the game's talk window with two rows when it is taken,
and the answer kept with the save:

```rust
use kh2mod::events::{Answer, Event};
use kh2mod::{prompt, save_data, talk};

const DOOR: u32 = 1;

// Once the room is up (and again after Event::AreaChanged: prompts go with the room).
// The point is at chest height, 80 units over the floor the door stands on.
prompt::set(DOOR, "Knock", [120., 80., -340.], 150.)?;

for e in kh2mod::events::all() {
    match e {
        Event::PromptTaken { key: DOOR } => {
            // One window a mod at a time: keep the number to know the answer.
            self.asked = talk::choice("Nobody answers.\nTry the handle?", &["Yes", "No"]).ok();
        }
        Event::TalkClosed { window, answer } if Some(window) == self.asked => {
            if answer == Answer::Row(0) {
                save_data::write(&[1])?; // this playthrough has opened the door
            }
        }
        // The bytes follow the save: read them again when one is loaded.
        Event::SaveLoaded | Event::NewGame => self.opened = save_data::read() == [1],
        _ => {}
    }
}
```

`talk::show(text)` is the same window with no rows (the answer is `Answer::Read`); a form
feed (`\x0c`) in the text starts a new page. `hud::info_bar("...")` scrolls a line across
the top of the field and `hud::obtained(0, "Obtained the Old Key")` adds a line where the
game names what a chest gave.

## A cutscene from code (`session`, `"api": "1.15"`)

```rust
use kh2mod::events::{Event, SceneState};
use kh2mod::{cutscene, world};

// One of the game's own scenes, by its room and its event name there...
if let Some((world, area)) = world::area() {
    self.scene = cutscene::play(world, area, "206").ok();
}
// ...or one the mod made: create/cutscenes/intro.json.
self.scene = cutscene::play_made("intro").ok();

for e in kh2mod::events::all() {
    if let Event::Cutscene { state, ask, .. } = e {
        if ask.is_some() && ask == self.scene {
            match state {
                SceneState::Began => {}   // the room is left; the mod still ticks
                SceneState::Ended => {}   // the room is back, Sora where he stood
                SceneState::Refused => {} // the game has no such scene (see the log)
            }
        }
    }
}
```

The room starts again after the scene, as after one of the story's own: place the mod's
prompts again. A name the room has not got is refused, and the game's log then lists the
names it has.

## Strike Sora as an enemy does (`attack`, `"api": "1.15"`)

```rust
use kh2mod::attack;

// A trap: while it is sprung, a sphere at its place, every tick. One key is one
// attack, which strikes Sora (and each party member) once; a tick without it ends it.
if self.sprung {
    attack::enemy_sphere(1, attack::ENEMY_DEFAULT, self.trap_at, 90., 0)?;
}
```

The game lands it as an enemy's hit: Sora can guard it, his reaction is the row's, and
`Event::Hit { target: Who::Sora, attacker: Who::Mod, .. }` says it landed.

## A spell of the mod's own in the Magic list (`control`, `attack`, `"api": "1.16"`)

```rust
use kh2mod::{act, attack, deck};

// once the field runs (rows hold until changed)
deck::magic_rows(&["Quake"])?;

// in tick
for e in events::all() {
    if let Event::DeckListRow { list: deck::List::Magic, row: 0 } = e {
        // The player decided the row: the mod carries it out. A short stop, then
        // a ring around Sora that strikes for a third of a second.
        act::hit_stop(8)?;
        self.quake = 20;
    }
}
if self.quake > 0 && let Some(p) = player::get() {
    self.quake -= 1;
    attack::cylinder(7, attack::DEFAULT, p.position, 350., 120.)?;
}
```

A mod's row costs no MP by itself: take it with `player::set_mp` if the spell should.

## Have Sora act (`control`, `"api": "1.16"`)

```rust
use kh2mod::act::{self, Magic};

// An ask lasts one tick and the game decides: keep asking until the event comes.
if self.heal_wanted {
    match act::cast_on(Magic::Cure, 0) {
        Ok(()) => {}                           // asked; Event::MagicCast says it happened
        Err(Error::Missing) => self.heal_wanted = false, // Cure is not learnt
        Err(_) => {}                           // a menu, a talk: try again later
    }
}
for e in events::all() {
    if let Event::MagicCast { magic: 3, .. } = e {
        self.heal_wanted = false;
    }
}

// A summon or a party limit the game lists as usable now.
if let Some(c) = act::deck_commands().into_iter().find(|c| c.usable) {
    act::deck_command(c.command)?;
}
```

## A power-up for ten seconds (`control`, `attack`, `"api": "1.16"`)

```rust
use kh2mod::{act, act::Tune, attack, attack::Side, names};

// on pickup
self.power = 600;
act::tune(Tune::Speed, 150)?;                 // half again as fast
attack::damage_scale(Side::Sora, 50)?;        // hits on him do half
attack::damage_scale(Side::Enemies, 200)?;    // his do double
if let Some(glide) = names::find("Glide LV1") {
    act::grant_ability(glide)?;               // held, never written to the save
    self.glide = Some(glide);
}

// in tick, while the field runs
if self.power > 0 {
    self.power -= 1;
    if self.power == 0 {
        act::tune(Tune::Speed, 100)?;
        attack::damage_scale(Side::Sora, 100)?;
        attack::damage_scale(Side::Enemies, 100)?;
        if let Some(glide) = self.glide.take() {
            act::drop_ability(glide);
        }
    }
}
```

All of it ends by itself when the mod is turned off; none of it reaches a save.

## A reward for a cleared mission (`world`, `save`, `"api": "1.17"`)

```rust
use kh2mod::events::{Event, MissionEvent};
use kh2mod::{events, save, world};

for e in events::all() {
    match e {
        // The room's mission ended well: EXP as an enemy gives it, and a
        // level for Valor Form if the game's cap lets it rise.
        Event::Mission { state: MissionEvent::Cleared, .. } => {
            save::add_exp(500)?;
            if let Some(valor) = save::form(1).filter(|f| f.owned) {
                let _ = save::set_form_level(1, valor.level + 1);
            }
        }
        Event::MunnyChanged { change, .. } if change > 0 => self.earned += change,
        Event::ItemObtained { item, .. } => self.found.push(item),
        _ => {}
    }
}
// While it runs: the timer in seconds and the first count.
if let Some(m) = world::mission() {
    let seconds = m.timer.map(|(frames, _)| frames / 60);
    let left = m.counts[0];
}
```

## A shop that sells the mod's item (`world`, `save`, `control`, `"api": "1.17"`)

```rust
use kh2mod::{control, names, save, world};

// Once the shops are read (a room of a world, after its first second).
if !self.stocked
    && let (Some(&shop), Some(elixir)) = (world::shops().first(), names::find("Elixir"))
{
    save::shop_add(shop, elixir)?;        // sold while the mod is on
    self.shop = Some(shop);
    self.stocked = true;
}
// On the mod's own Triangle prompt: the shop's screen, wherever Sora stands.
if let Some(shop) = self.shop {
    control::shop_open(shop)?;
}
```

`save::set_world_state(world, 2)` opens a world on the world map in the same way a
change to the save does; see the reference for what it leaves alone.

## A wall, a locked door and a dark room (`room`, `world`, `"api": "1.18"`)

A platform that carries Sora, a door that stays shut until the mod says so, and the room
gone cold while it is. All of it is of this visit: ask again when the room changes.

```rust
use kh2mod::events::Event;
use kh2mod::{hud, model, room, world};

const LIFT: u32 = 1;

for e in kh2mod::events::all() {
    match e {
        // A new room has none of the last room's changes.
        Event::AreaChanged { .. } => self.locked = None,
        // Sora stands at the door the mod keeps shut (once a second).
        Event::ExitShut { .. } => hud::info_bar("The door will not move."),
        _ => {}
    }
}
// Shut the first open exit, and tint the room while it is shut.
if self.locked.is_none()
    && let Some(i) = world::exits().and_then(|e| e.iter().position(|e| e.open))
{
    room::block_exit(i, true)?;
    room::tint([96, 96, 150])?;
    self.locked = Some(i);
}
if self.key_found && let Some(i) = self.locked.take() {
    room::block_exit(i, false)?;
    room::tint([128; 3])?;
}
// A lift: a box 2 m square that rises and falls, and something to see where it is.
let y = 100. + 80. * (self.ticks as f32 / 120.).sin();
let at = [self.lift[0], y, self.lift[2]];
room::solid_box(LIFT, at, [100., 10., 100.], 0.)?;   // every tick it moves
let _ = model::show("F_TT010", &model::place(at, 0., 4.));
```

A box is not drawn and `world::raycast` does not see it; the room's own walls and floor
stay as they are. `room::set_fog(world::Fog { colour: [20, 30, 60], ..own })` with `own`
from `world::room_fog()` changes the fog of a room that has one.

## A person or a chest of the mod's own (`models`, `control`, `save`, `room`, `"api": "1.18"`)

The game's own people and chests can be hidden (`room::hide_npc`, `room::hide_chest`) but
not placed: the room's script, the story's flags and the save each hold a part of them.
A mod's own is made of parts it already has, and its "opened" bit lives in the mod's save
data:

```rust
use kh2mod::events::Event;
use kh2mod::{model, names, prompt, save, save_data, hud};

const CHEST: u32 = 1;

// Each tick in the room it stands in: the game's small chest, and a prompt on it
// until it has been opened.
let at = [120., 0., -340.];
let _ = model::show("F_EX030", &model::place(at, 0., 1.));
if !self.opened && !self.prompted {
    prompt::set(CHEST, "Open", [at[0], at[1] + 40., at[2]], 120.)?;
    self.prompted = true;
}
for e in kh2mod::events::all() {
    match e {
        Event::PromptTaken { key: CHEST } => {
            if let Some(potion) = names::find("Potion") {
                let have = save::item_count(potion).unwrap_or(0);
                save::set_item(potion, have.saturating_add(1))?;
                hud::obtained(potion, "Obtained a Potion!");
            }
            prompt::clear(CHEST);
            save_data::write(&[1])?;          // kept with the player's save
            self.opened = true;
        }
        Event::SaveLoaded | Event::NewGame => self.opened = save_data::read() == [1],
        Event::AreaChanged { .. } => self.prompted = false,
        _ => {}
    }
}
// Make room for it: the game's own chest that stood there, hidden for the visit.
let _ = room::hide_chest(0, true);
```

The model's name is whichever of the game's `obj/` models suits (the names are in the
install's object table; `world::chests()` gives the object numbers of a room's own
chests). A person is the same with a character's model played on a motion
(`model::play`), a prompt labelled "Talk" and `talk::show`.

## Direct an enemy (`enemies`, `spawn`, `attack`, `"api": "1.18"`)

```rust
use kh2mod::{attack, enemies, spawn};

for (i, e) in enemies::all().iter().enumerate() {
    if !e.alive {
        continue;
    }
    let acts = enemies::acts(e.id);           // empty for an enemy with no script
    // Hold every enemy for two seconds, and keep them from harm meanwhile.
    if self.stop_time {
        spawn::freeze(e.id, 120)?;
        attack::enemy_invulnerable(e.id, 120)?;
    }
    // Send the first one after Donald instead of Sora.
    if i == 0 {
        let _ = spawn::target(e.id, Some(0));
    }
    // Make an idle Soldier kick.
    if acts.iter().any(|a| a == "atk_kick") && enemies::state(i).is_some_and(|s| !s.frozen) {
        let _ = spawn::act_named(e.id, "atk_kick");
    }
}
```

Act names are each enemy kind's own: log `enemies::acts(id)` once to see them. The
script carries on from the act a mod starts, so an attack asked far from its target may
end at once.

## A spell's fire where you want it (`models`, `"api": "1.19"`)

```rust
use kh2mod::effect::{self, On};

// Once (in the field): name the game's file. It is read in the background.
self.fire = effect::File::game("magic/FIRE_1.mag").ok();

// Later, in tick:
if let Some(file) = self.fire
    && let Ok(Some(elements)) = file.elements()   // None while it is read
    && self.cast
{
    // At a place, turned to Sora's facing...
    let ball = file.start(elements[0], [at[0], at[1] + 80., at[2]], yaw)?;
    ball.scale([2., 2., 2.])?;
    ball.color(Color(120, 160, 255, 255))?;        // a blue fire
    self.ball = Some(ball);
    // ...or on a character, following them.
    let _ = file.start_on(elements[0], On::Sora, None);
}
// Fade it out after a second and a half.
if let Some(ball) = self.ball && self.age == 90 {
    ball.fade_out(20)?;
}
```

A file's elements have numbers and no names: start them one at a time in a test room to
learn which is which (`modding/examples/api-tour` logs a file's list). An effect draws
and hits nothing; add `attack::sphere` where it should hurt. Names keep the game's
capitals. An effect on a character ends by the game's own rules, often with the
character's next motion.

## A video, a fade and a shake (`hud`, `camera`, `"api": "1.19"`)

```rust
use kh2mod::video::{State, Video};

// assets/videos/intro.mp4 (H.264 + AAC). Two can be open at once.
self.intro = Video::open("videos/intro.mp4", 1.0).ok();
hud::screens(hud::ON_CUTSCENE)?;                 // draw during cutscenes too

// in tick
if let Some(v) = self.intro {
    match v.state() {
        State::Playing { .. } => {
            let [l, t, r, b] = hud::canvas();
            hud::layer(hud::Layer::Top)?;        // over the menus
            hud::image(v.texture(), l, t, r - l, b - t, Color::WHITE);
            hud::layer(hud::Layer::Over)?;
        }
        State::Ended { .. } | State::Failed => { // Failed: not Windows, or a bad file
            v.close();
            self.intro = None;
            hud::flash(Color(255, 255, 255, 255), 20)?;
            let _ = camera::shake(12., 30);
        }
        State::Opening => {}
    }
}
// To black in half a second, and back.
hud::fade(Color(0, 0, 0, 255), 30)?;
hud::fade(Color(0, 0, 0, 0), 30)?;
```

`hud::Layer::Under` draws over the scene and under the game's HUD: a health bar over an
enemy's head that the command menu covers. `hud::part_rect(hud::Part::Gauge)` says where
Sora's gauge is at this window shape, to put a meter of your own beside it.

## Text in the player's language (no permission, `"api": "1.19"`)

```text
# assets/text/us.txt            # assets/text/fr.txt
title = Boss Rush               title = Ruée de boss
round = Round {n} of {total}    round = Manche {n} sur {total}
```

```rust
use kh2mod::text::{self, Text};

// At init, and again when text::language() changes.
self.texts = Text::load();
let line = self.texts.with("round", &[("n", "2"), ("total", "5")]);
hud::text(x, y, 24., Color::WHITE, &line);
```

A key the player's language lacks shows in English (`us.txt`); the codes are the
game's own (`us`, `fr`, `gr`, `it`, `sp`, `jp`).

## Long music from a file (`sound`, `"api": "1.19"`)

```rust
// assets/music/theme.ogg (Ogg Vorbis). Decoded as it plays: no 32 MiB limit.
sound::music::stream("music/theme.ogg", 1.0, 60, true)?;
sound::music::hold_game(true, 60)?;              // the field's own music waits
```

## The player pressed Jump, on any device (`input`, `"api": "1.20"`)

```rust
use kh2mod::input::action;

// in tick: the game's own actions, through the player's own bindings
let a = input::actions();
if a.pressed(action::JUMP) {
    self.jumps += 1;
}
let (walk, _camera) = input::action_sticks(); // -1..1, forward is +y
```

A key of the mod's own that the player can change is still a binding; the game lists it
on the mod's Controls page, and the prompt can name what the player chose:

```rust
// in init
let ride = Binding::new("Ride", Some(Key::J), Some(Button::L3)).ok_or("no binding left")?;
// in tick
if ride.pressed() { /* ... */ }
let [first, _second] = ride.inputs(); // Bound::Key(n), Bound::Pad(n) or Bound::None
```

## A page of your own in the camp menu (`hud`, `input`, `"api": "1.20"`)

```rust
// in init: the row and its help line (12 and 48 characters at most)
hud::camp::entry("Arena", "Choose the next round.").map_err(|e| format!("{e:?}"))?;

// in tick
if hud::camp::page_open() {
    let a = input::actions();
    if a.pressed(action::DOWN) { self.row = (self.row + 1) % 3; }
    if a.pressed(action::UP) { self.row = (self.row + 2) % 3; }
    let _ = hud::layer(hud::Layer::Top);         // over the camp menu
    hud::rect(340., 180., 600., 360., Color(12, 20, 60, 235));
    for (i, name) in ["Easy", "Normal", "Hard"].iter().enumerate() {
        let colour = if i == self.row { Color::WHITE } else { Color(160, 160, 160, 255) };
        hud::text(380., 220. + 40. * i as f32, 24., colour, name);
    }
    if a.pressed(action::CONFIRM) { self.round = self.row; }
    if a.pressed(action::CANCEL) || a.pressed(action::CONFIRM) {
        let _ = hud::camp::close();              // the camp menu takes over again
    }
}
```

## The hour on the player's clock (no permission, `"api": "1.20"`)

```rust
let now = clock::now();
let t = now.local().unwrap_or(now.utc());        // local time where the game knows it
let greeting = if t.hour < 12 { "Good morning" } else { "Good evening" };
```

## Another player as another character (`players`, `models`, `"api": "1.20"`)

```rust
// The game stops drawing his Sora; he is still there (his place, his hits).
players::body(1, false)?;
// in tick: draw the character you want where he stands, in a motion you pick
if let Some(shown) = players::at(1) {
    let (s, c) = shown.yaw.sin_cos();
    let [x, y, z] = shown.position;
    // Column-major: turned by his yaw, standing at his place.
    let matrix = [c, 0., -s, 0., 0., 1., 0., 0., s, 0., c, 0., x, y, z, 1.];
    let _ = model::play("P_EX020", &matrix, 0, self.ticks as f32, model::LOOP);
}
```

## Who stands beside Sora (`party`)

Needs `"api": "1.4"` or later. With `party::manage(true)` the game stops changing the
party by itself and asks the mod instead.

```rust
// in tick
if !Field::now().running() {
    return;
}
party::manage(true); // the mod decides who stands in the field; holds until changed
for e in events::all() {
    match e {
        Event::AreaChanged { .. } => self.asked = false,
        // The player chose a member in the deck's Party list. The game
        // swaps no one now: send that member out, or bring him back.
        Event::PartyCommand { character } => {
            let out = party::members()
                .and_then(|all| all.into_iter().find(|m| m.character == character))
                .is_some_and(|m| m.out);
            let _ = party::out(character, !out);
        }
        Event::PartyJoined { character, .. } => {
            kh2mod::info!("character {character} joined");
        }
        _ => {}
    }
}
// The place's guest (Mulan in the Land of Dragons) as a third member.
if !self.asked
    && let Some(members) = party::members()
    && let Some(guest) = party::place(party::kind::GUEST)
    && let Some(who) = party::object_character(guest)
    && !members.iter().any(|m| m.character == who)
{
    self.asked = party::join(guest).is_ok();
}
```

Changes are asked for now and done on the field's next ticks; `Event::PartyJoined` and
`Event::PartyRemoved` say when. At most three members stand beside Sora (`party::MAX`).
`party::manage(false)` gives the party back to the game at once (a third member leaves).

## A row of your own on the title screen (`input`, `hud`, `session`)

`mod.json` names the row; the label is spelled with the title's own letters (at most 14
of A to Y without F and J, and spaces):

```json
"api": "1.6",
"title_entry": "MY MOD",
"permissions": ["input", "hud", "session"]
```

```rust
// in tick
let mut chosen = false;
for e in events::all() {
    if let Event::TitleEntry = e {
        chosen = true; // from now on the title takes no input: it is the mod's
    }
}
if chosen {
    self.open = true;
}
if self.open {
    hud::rect(380., 250., 520., 150., Color(0, 0, 0, 200));
    hud::text(410., 280., 28., Color::WHITE, "My Mod");
    hud::text(410., 330., 20., Color::WHITE, "Enter: play    Backspace: back");
    if chosen {
        // The press that chose the row is not one for this menu.
    } else if input::key_pressed(Key::Enter) {
        // As the title's own Continue: on to the world map. The title is
        // given back by itself.
        self.open = session::title_continue().is_err();
    } else if input::key_pressed(Key::Backspace) {
        kh2mod::title::release();
        self.open = false;
    }
}
```

The row is on the title the launcher starts, after LOAD. Choosing it sends
`Event::TitleEntry` to this mod only; until `title::release()` (or `title_continue`) the
title ignores its own input, and the mod draws its own screen there. Only the first mod
in the Mods screen's order with a `title_entry` gets a row. A mod with `"api"` below
`"1.3"` is not ticked on the title at all, so it would never see the event.

## Your own command in the deck's Party row (`control`)

Needs `"api": "1.10"`. The second command deck's Party row shows the mod's label and
opens the mod's list, drawn and sounded as the game's own:

```rust
// in tick
if !self.deck_set {
    self.deck_set = kh2mod::deck::replace_party("Cheer", &["Wave", "Jump", "Bow"]).is_ok();
}
for e in events::all() {
    if let Event::DeckRow { row } = e {
        kh2mod::info!("the player chose row {row}"); // 0 Wave, 1 Jump, 2 Bow
    }
}
```

The game does nothing with the chosen row but tell the mod. `kh2mod::deck::restore_party()`
gives the game its Party row back; so does the mod stopping. A label or row is at most
40 bytes, a list at most 128 rows. When two mods ask, the first in the Mods screen's
order has the row.

## Go to another room, world or the world map (`world`, `session`, `input`, `hud`)

Needs `"api": "1.8"` (`world::find`; `session::travel` alone is 1.6).

```rust
// in init
let go = Binding::new("Go to town", Some(Key::F6), None).ok_or("no binding")?;
let back = Binding::new("World map", Some(Key::F7), None).ok_or("no binding")?;
// in tick
if self.go.pressed()
    && let Some(tt) = world::find("tt")
{
    // Twilight Town's area 7 (tt07), by entrance 0.
    if let Err(e) = session::travel(tt, 7, 0) {
        log::warn(&format!("cannot go there: {e:?}"));
    }
}
if self.back.pressed() {
    let _ = session::travel_world_map();
}
if let Some((world, area, entrance)) = session::place() {
    let here = format!("world {world}, area {area}, came in by {entrance}");
    hud::text(40., 40., 18., Color::WHITE, &here);
}
```

`world::find` takes a world's two-letter file code (`"tt"`, `"hb"`, `"he"`) or a made
world's own name. A made world's number can change from one start to the next, so look
it up each time. `travel` takes every world that exists: the game's own and every made
one. It is taken when the game can go (no menu up, no area change under way), and the
last ask of any mod wins. A room of the same world is reached as a warp, another world
as through a door, and from the world map as a landing.

## Packets between games on one network (`net`)

Needs `"api": "1.6"`. A mod has UDP only, and only to and from addresses of the player's
own network (LAN), or of a VPN this PC is on (1.21): a packet to anywhere else is refused,
so there is no server on the internet to reach. The Mods screen tells the player the mod uses the network.

```rust
// in init
let socket = net::Socket::open(PORT).map_err(|e| format!("no socket ({e:?})"))?;
let me = kh2mod::random_seed() as u32; // tells this game's packets from the others'
// in tick: once a second, tell every game on the network this one is here
if kh2mod::tick().is_multiple_of(60) {
    let mut hello = b"HI".to_vec();
    hello.extend_from_slice(&self.me.to_le_bytes());
    let _ = self.socket.send(net::Addr::broadcast(PORT), &hello);
}
// and read what came (it never waits)
let mut buf = vec![0u8; net::PACKET];
while let Some((len, from)) = self.socket.recv(&mut buf) {
    let packet = &buf[..len];
    if packet.len() == 6 && &packet[..2] == b"HI" {
        if packet[2..] != self.me.to_le_bytes() {
            self.peer = Some(from); // another game: send to it from now on
        }
        continue;
    }
    self.packet(packet); // the two recipes below
}
```

`PORT` is any number from 1024 up that the mod picks (`const PORT: u16 = 47800;`);
`self.packet` is the mod's own function for the other packets. A broadcast can come back
to the game that sent it, which is what `me` is for. A packet is at most 8192 bytes
(`net::PACKET`), a mod sends at most 64 a tick and holds at most 4 sockets. UDP promises
nothing: a packet can be lost or come twice or out of order, so send what matters again.
`net::Addr::parse("192.168.1.20", PORT)` makes an address the player typed. The sockets
work on every screen (with `"api": "1.3"` or later the mod is ticked there), so a lobby
can sit on the title.

## Another player's Sora in the room (`players`, `net`, `world`, `hud`)

Needs `"api": "1.7"`. The game gives this Sora's state as bytes; the mod sends them to
the other game, whose mod hands them to `players::show`. With the socket, `peer` and
receive loop of the recipe above:

```rust
// in tick: mine, to the other game, as the game gives it
let now = kh2mod::tick();
if let Some(peer) = self.peer
    && let Some(state) = players::state()
    && let Some((world, area)) = world::area()
{
    let mut packet = b"ST".to_vec();
    packet.extend_from_slice(&(now as u32).to_le_bytes());
    packet.extend_from_slice(&[world, area]);
    packet.extend_from_slice(&state);
    let _ = self.socket.send(peer, &packet);
}
```

```rust
// in the receive loop: theirs, into slot 1 while both are in one room
if packet.len() > 8 && &packet[..2] == b"ST" {
    let tick = u32::from_le_bytes([packet[2], packet[3], packet[4], packet[5]]);
    let same_room = world::area() == Some((packet[6], packet[7]));
    if same_room && players::show(1, tick, &packet[8..]).is_ok() {
        self.heard = now;
    }
}
```

```rust
// after the receive loop: nothing from him for a second, so he left the room
if now - self.heard > 60 {
    players::hide(1);
}
// A name over his head.
if let Some(him) = players::at(1)
    && let Some((x, y)) = him.screen
{
    hud::text_with(x, y - 24., 18., Color::WHITE, 0.5, hud::Face::Bold, "Player 2");
}
```

Slots are 1 to 3; each game shows the others and moves only its own Sora. Stamp each
state with the sender's tick and keep the stamps rising. The bytes are the game's own
and change between game versions: send them as they are, between games of one version.
A Sora shown stays, standing still, until `players::hide`. `players::set_seat` says
which seat of the party this game has (each seat has its own look),
`players::show_ship` shows the others' Gummi ships on the world map, and
`players::enemies` / `show_enemies` let one game run the room's enemies for all.

What a mod asks of `players`, the duel and `session` is the whole game's, shared by
every mod: the last call wins. They are cleared when the mod that last changed them
stops. Do not run two mods that show other players at once.

## A duel between two players (`players`, `net`, `player`)

Needs `"api": "1.9"`. With the other player's Sora shown in slot 1 on both games:

```rust
// in tick, on both games
let Some(peer) = self.peer else { return };
let here = players::at(1).is_some();
if here && !self.fighting {
    // KH Connected's rules: attacks x3, magic x1.5, no hit over 40 % of max HP.
    self.fighting = duel::start(&[1], duel::Rules::default()).is_ok();
} else if !here && self.fighting {
    duel::stop(); // doors and pauses work again
    self.fighting = false;
}
if !self.fighting {
    return;
}
// My blows on him go to his game, which takes them on its own Sora.
if let Some(hits) = duel::hits(1) {
    let mut packet = b"HT".to_vec();
    packet.extend_from_slice(&hits);
    let _ = self.socket.send(peer, &packet);
}
// The mod keeps the match. Here a knock-out starts the next round.
if player::hp() == 0 {
    let (tally, _) = duel::tally(1);
    kh2mod::info!("down: {} blows taken, {} landed", tally.taken, tally.landed);
    duel::refill(); // full HP, MP and Drive gauge, and up again
}
```

```rust
// in the receive loop: his blows on this Sora, from his game
if packet.len() > 2 && &packet[..2] == b"HT" {
    let _ = duel::take(1, &packet[2..]);
}
```

Each game judges its own Sora's blows on the others as it shows them, and sends what
landed; the struck game takes them by its own Sora's defence and HP, with the duel's
rules on top. The same blows are in `duel::hits` for a few ticks, so a lost packet does
no harm (the other game takes each once). While a duel is on the room does not pause,
no door leads out, and a knock-out is not a game over: the Sora lies down until
`duel::refill`. The mod keeps the match itself: its rounds, its clock and who won.
`duel::speed(0.33)` slows the field for a knock-out and `duel::effect(id, at)` plays one
of the field's system effects (both 1.11).

## A loading step (no permission)

Work that cannot be split across ticks (building a level when the player starts
something) can have one long tick:

```rust
// tick N: the player asked to start
if self.start_pressed {
    kh2mod::tick_budget(2000); // the next tick may take up to 2 s
    self.loading = true;
    hud::text(560., 340., 28., Color::WHITE, "Loading...");
    return;
}
// tick N + 1
if self.loading {
    self.world = Some(build_the_heavy_thing());
    self.loading = false;
}
```

The game waits for that tick, so the player sees a short pause.

## Keep things fast

- A tick has 16 ms by default (`limits.tick_ms`, up to 50). Heavy work goes in `init`.
- `player::bones()` and `world::triangles()` copy a lot: call them only when needed.
- Build in release (`pack.ps1` does); debug builds of a big mod can be ten times slower.
- The Mods screen shows your mod's mean tick time.

## Use other crates

Any pure-Rust crate that builds for `wasm32-unknown-unknown` and does not need the
operating system works (a vector maths crate, a JSON reader for settings kept in the
cache, a picture decoder). Code that opens files, starts threads, reads the clock or
opens a socket of its own fails inside the sandbox: there is none of those (the only
network is the `net` module's). C code needs a C compiler
for WebAssembly (clang) to build at all.
