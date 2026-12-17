# kh2mod: the code mod SDK for Kingdom Hearts II Re:Written

> **Terms for every code mod.** Publish your mod's source under an open-source license,
> and keep it free: never sold, never paywalled, never paid early access. Post it
> anywhere (GameBanana, Game Jolt, Nexus Mods, GitHub, ...). Never include another
> game's files: a mod that needs one reads the player's own copy through `"needs"`.
> Full terms: [docs/modding/MOD-TERMS.md](../../docs/modding/MOD-TERMS.md).

Safe Rust bindings for host API v1: a code mod is a `cdylib` built for
`wasm32-unknown-unknown` that implements `kh2mod::Mod` and names itself with
`export_mod!`.

```rust
use kh2mod::prelude::*;

struct Hello;

impl Mod for Hello {
    fn init() -> Result<Self, String> {
        Ok(Hello)
    }
    fn tick(&mut self) {
        hud::text(40., 40., 24., Color::WHITE, "Hello from a code mod");
    }
}

export_mod!(Hello);
```

| Module | Permission | What |
| --- | --- | --- |
| (root), `log`, `events` | none | `api_version`, `tick`, `random_seed`, `Field`, logging, the game's events |
| `input` | `input` | keys, mouse buttons and motion, holding the mouse, the pad, `Binding` |
| `player` | `player` | Sora's position, facing, speed, HP, MP, level, action, bones |
| `control` | `control` | lock control, block buttons, set position, facing, pose, HP, MP |
| `camera` | `camera` | read and override the camera |
| `hud` | `hud` | textures, triangles, rectangles, images, text, hiding the game's HUD |
| `sound` | `sound` | PCM clips and a streamed output |
| `world` | `world` | the area, its collision triangles, ray casts |
| `enemies` | `enemies` | the room's enemies (read-only) |
| `needs` | `needs` | files the player chose (read-only, also as `std::io::Read + Seek`) |
| `cache` | `cache` | the mod's private cache folder |
| `attack` | `attack` | attack volumes that strike the room's enemies as Sora's do |
| `model` | `models` | the game's own models drawn in the field, their bounds |
| `mesh` | `models` | meshes of the mod's own, drawn in the field (host API 1.2) |
| `settings` | `settings` | the mod's settings pages in the camp menu (host API 1.1) |
| `party` | `party` | the party beside Sora: who stands in the field, joins, removals, events (host API 1.4) |
| `sys` | — | the raw `extern "C"` imports (the ABI) |

Start with [docs/modding/tutorial.md](../../docs/modding/tutorial.md); every function is
in [docs/modding/api-reference.md](../../docs/modding/api-reference.md).

License: Apache-2.0. Copy it into your own mod's repository as you need.
