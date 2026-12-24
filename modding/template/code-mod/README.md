<h1 align="center">My Code Mod</h1>

<p align="center">
  <b>A code mod made from the template.</b>
</p>

<p align="center">
  <a href="../../../README.md">README</a> ·
  <a href="../../../docs/mods.md">Mods</a> ·
  <a href="../../../docs/modding/README.md">Modding</a> ·
  <a href="../../../docs/modding/tutorial.md">Tutorial</a> ·
  <a href="../../../docs/modding/cookbook.md">Cookbook</a> ·
  <a href="../../../docs/modding/api-reference.md">API reference</a> ·
  <a href="../../../docs/modding/testing.md">Testing</a> ·
  <a href="../../../docs/modding/publishing.md">Publishing</a> ·
  <a href="../../../docs/modding/MOD-TERMS.md">Terms</a>
</p>

> [!IMPORTANT]
> **Terms.** Code mods for Kingdom Hearts II Re:Written are open source and free:
> publish this mod's source under an open-source license, never sell it or put it
> behind a paywall, and never put another game's files in it. Post it anywhere.
> Full terms: [docs/modding/MOD-TERMS.md](../../../docs/modding/MOD-TERMS.md).

A code mod made from the template in `modding/template/code-mod`. Hold F7 (or Select)
in the field to see Sora's HP.

## Build

From the `modding` folder:

```powershell
.\pack.ps1 mods\my-mod
```

Pictures and sounds of your own go in `assets\images` and `assets\sounds`; `pack.ps1`
puts the whole `assets` folder in the `.kh2mod`, and the code loads them by their path
below `assets` (`hud::Texture::from_asset("images/icon.png")`, host API 1.13).

The `.kh2mod` is written to `mods\my-mod\out\`. Steps from scratch:
[docs/modding/tutorial.md](../../../docs/modding/tutorial.md).

## mod.json

- `"permissions"` lists the host API groups the code uses (here `input`, `player`,
  `hud`). Add a group when you use one of its functions; the game will not run a mod
  that uses a group it does not list.
- `"api": 1` is right while the mod uses only what host API 1.0 had, as the template
  does. When you use something newer, write the minor version it came in as text, for
  example `"api": "1.12"` (the API reference marks each function's version;
  `kh2mod::API` is the newest the SDK knows). From `"1.3"` the mod is ticked on every
  screen, not only the field. A mod that names too low a version still runs where its
  functions exist, but an older game then refuses it without saying the mod is newer
  than the game.

## License

Say yours here, and keep a `LICENSE` file beside this README.
