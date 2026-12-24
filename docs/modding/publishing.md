<h1 align="center">Publishing a code mod</h1>

<p align="center">
  <b>Packing a mod, the terms, and where to post it.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <a href="README.md">Modding</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="cookbook.md">Cookbook</a> ·
  <a href="api-reference.md">API reference</a> ·
  <a href="testing.md">Testing</a> ·
  <b>Publishing</b> ·
  <a href="MOD-TERMS.md">Terms</a>
</p>

## The terms, first

Every code mod for this game is **open source and free**. In short (the full text is
[MOD-TERMS.md](MOD-TERMS.md)):

1. Publish the mod's full source under an open-source license (MIT, Apache-2.0,
   GPL-3.0, ...), and name it in `mod.json` `"license"` with the source's address in
   `"source"`.
2. Never sell it: no price, no paywall, no paid early access, no paid extras. Donations
   are fine if they change nothing in the mod.
3. Post it anywhere: GameBanana, Game Jolt, Nexus Mods, GitHub, your own site.
4. Never include another game's files, Kingdom Hearts' included. A mod that needs
   another game reads the player's own copy through `"needs"`.

The game shows `license` and `source` on the Mods screen. It does not refuse a mod
without them, and it cannot see whether anyone charges for a mod: keeping the terms is
up to modders and the sites they post on.

## Checklist before you post

- [ ] `mod.json`: `name`, `author`, `version`, `description`, `license`, `source`, only
      the `permissions` the mod uses, and `"api"`: the minor version of the newest host
      function the mod uses, as text (`"1.12"`), or `1` when it uses only what 1.0 had.
      The compatibility check
      (`cargo run -p main --example mod_compat_check --locked -- <your mod>`, from the
      game's repository) names any function newer than the `"api"` you wrote.
- [ ] A `logo.png` (square, 256 × 256 is plenty).
- [ ] The source is public at the `source` address, with a `LICENSE` file and a README
      that says how to build it (the kit's `pack.ps1`).
- [ ] No files from any game in the mod, its repository or its downloads.
- [ ] It runs from a clean start: turn every other mod off, delete its cache folder
      (`<data folder>/mod-cache/<mod>`), start the game, play an area or two.
- [ ] The log has no warnings from it.
- [ ] Its tick time on the Mods screen is well under its limit.

## Pack it

```powershell
.\pack.ps1 mods\my-mod
```

gives `mods\my-mod\out\my-mod.kh2mod`: a ZIP of `mod.json`, `mod.wasm`, `logo.png`
and the `assets\`, `files\` and `create\` folders the mod has. That one file is what
players download. They drop it into their mods
folder; nothing to unpack. (A mod kept as a folder in the game's mods folder can also be
packed with **Insert** on the Mods screen.)

## Post it

On each site, give:

- the `.kh2mod` file,
- a link to the source,
- the license,
- what it does, its keys, and the permissions it asks for, in words players understand
  (the Mods screen shows them the same way),
- if it has `needs`: which file the player must supply, that it must be their own
  legally obtained copy, and that the mod never shares it,
- the host API version it needs (its `mod.json` `"api"`, e.g. "host API 1.12"), so
  players with an older game know to update. The game says its own version in the same
  words when it refuses a mod.

Site notes: Nexus Mods and GameBanana both let a mod be marked free and link its
source; put the terms' link in the description. On GitHub, attach the `.kh2mod` to a
release.

## Updating

Change `version` in `mod.json`, pack again and post the new `.kh2mod`. Players replace
the old file. A mod's cache folder stays between versions; if your prepared data
changes format, write a version file into the cache and prepare again when it differs.
