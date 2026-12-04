# Code mod cookbook

Short recipes with the Rust SDK. Each names the `mod.json` permissions it needs. All
assume `use kh2mod::prelude::*;` and code inside `impl Mod for YourMod`. The full API is
in [api-reference.md](api-reference.md).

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

To ship a PNG, put its bytes in your module with `include_bytes!` and decode it in
`init` with a pure-Rust decoder crate (check that it builds for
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

A sound file of your own (`"api": "1.3"`), decoded by the game:

```rust
// in init: a .ogg or .wav that is part of the mod
static JUMP: &[u8] = include_bytes!("../sounds/jump.ogg");
let (jump, _frames) = Sound::load(JUMP, None).ok_or("jump.ogg did not load")?;
// in tick
jump.play(1.0, 1.0, 0.0);
```

Load in `init`: decoding a long file takes longer than a tick has.

For generated audio, push about 800 stereo frames a tick with `sound::stream_push`, and
keep `sound::stream_queued()` between one and three ticks' worth.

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
the network fails inside the sandbox: there is none of those. C code needs a C compiler
for WebAssembly (clang) to build at all.
