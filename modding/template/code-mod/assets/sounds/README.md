# Sounds go here

Put the mod's own sounds in this folder: `.wav` or `.ogg`, mono or stereo.

```rust
// in init (mod.json: "api": "1.13", permission "sound")
let (jump, _frames) = sound::Sound::from_asset("sounds/jump.ogg", None)?;
```

The path starts below `assets`. Other kinds of file go beside this folder: `assets/models`, `assets/fonts`, `assets/data`. The game does not count this note as an asset; you can delete it.
