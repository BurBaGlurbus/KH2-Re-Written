<h1 align="center">Pictures go here</h1>

<p align="center">
  <b>Pictures your mod loads by path.</b>
</p>

Put the mod's own pictures in this folder: `.png` (8 bits a channel) or `.dds`, up to 2048 pixels a side.

```rust
// in init (mod.json: "api": "1.13", permission "hud")
let (icon, [w, h]) = hud::Texture::from_asset("images/icon.png")?;
```

The path starts below `assets`. `pack.ps1` puts the whole `assets` folder in the `.kh2mod`.

> [!NOTE]
> The game does not count this note as an asset; you can delete it.
