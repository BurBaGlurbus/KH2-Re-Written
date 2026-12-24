<h1 align="center">kh2mod: the code mod SDK for Kingdom Hearts II Re:Written</h1>

<p align="center">
  <b>Safe Rust bindings for host API v1.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../../docs/mods.md">Mods</a> ·
  <a href="../../docs/modding/README.md">Modding</a> ·
  <a href="../../docs/modding/tutorial.md">Tutorial</a> ·
  <a href="../../docs/modding/cookbook.md">Cookbook</a> ·
  <a href="../../docs/modding/api-reference.md">API reference</a> ·
  <a href="../../docs/modding/testing.md">Testing</a> ·
  <a href="../../docs/modding/publishing.md">Publishing</a> ·
  <a href="../../docs/modding/MOD-TERMS.md">Terms</a>
</p>

> [!IMPORTANT]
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
| (root), `log`, `events` | none | `api_version`, `tick`, `random_seed`, `tick_budget`, `Field`, `Screen` (1.3), logging, the game's events (every mod gets every event) |
| `names` | none | the game's item and ability names (host API 1.3) |
| `assets` | none | the mod's own files under `assets/` (pictures, sounds, data), read only (host API 1.13) |
| `input` | `input` | keys, mouse buttons, motion, pointer and wheel, holding the mouse, the pad, `Binding` |
| `title` | `input` | giving the title back after the mod's title row (`mod.json` `"title_entry"`, host API 1.5) |
| `player` | `player` | Sora's position, facing, speed, HP, MP, level, action, bones |
| `control` | `control` | lock control, block buttons, hide the weapon, set position, facing, pose, HP, MP |
| `deck` | `control` | the mod's own command in the second command deck's Party row (host API 1.10) |
| `camera` | `camera` | read and override the camera |
| `hud` | `hud` | textures, triangles, rectangles, images, text, hiding the game's HUD; a text's size, a texture of a .png or .dds file or asset (1.13) |
| `sound` | `sound` | PCM clips, .ogg and .wav files (1.3), a streamed output, the game's own sounds by name (1.3) and id, Sora's voice lines (1.12); a clip of an asset, a clip played at a place (1.13) |
| `world` | `world` | the area, its collision triangles, ray casts, a world's number by name (1.8) |
| `enemies` | `enemies` | the room's enemies (read-only) |
| `needs` | `needs` | files the player chose (read-only, also as `std::io::Read + Seek`) |
| `cache` | `cache` | the mod's private cache folder |
| `attack` | `attack` | attack volumes that strike the room's enemies as Sora's do |
| `model` | `models` | the game's own models drawn in the field, their bounds, motions (1.3), poses (1.6) and a motion's bones (1.12) |
| `mesh` | `models` | meshes of the mod's own, drawn in the field (host API 1.2) |
| `settings` | `settings` | the mod's settings pages in the camp menu (host API 1.1) |
| `save` | `save` | munny, items, ability slots, the Drive gauge, story flags (host API 1.3; the Mods screen warns) |
| `spawn` | `spawn` | the game's own enemies brought into the room, also as practice dummies (host API 1.3, 1.8) |
| `party` | `party` | the party beside Sora: who stands in the field, joins, removals, events (host API 1.4) |
| `net` | `net` | UDP packets to and from games on the player's own network (LAN, IPv4), and a VPN this PC is on (1.21), only (host API 1.6; the Mods screen says so) |
| `session` | `session` | the title's Continue, travel to an area or the world map, the debug menu's lock, the entrance the field came in by (host API 1.6, 1.7) |
| `players` | `players` | other players' Soras in the room and their Gummi ships on the world map, from what their games send (host API 1.7) |
| `online` | `online` | the player's Steam: whether it is on, and the name there (host API 1.22) |
| `duel` | `players` | this game's Sora against the other players' (host API 1.9, 1.11) |
| `sys` | — | the raw `extern "C"` imports (the ABI) |

`"api"` in `mod.json` is the host API version the mod needs: the minor version of the
newest function it uses, as text (`"1.12"`), or `1` for a mod that uses only what 1.0
had. `kh2mod::API` is the newest this SDK knows. From `"1.3"` the mod is ticked on
every screen, not only the field
([docs/modding/compatibility.md](../../docs/modding/compatibility.md)).

Start with [docs/modding/tutorial.md](../../docs/modding/tutorial.md); every function is
in [docs/modding/api-reference.md](../../docs/modding/api-reference.md).

License: Apache-2.0. Copy it into your own mod's repository as you need.
