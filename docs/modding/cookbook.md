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
