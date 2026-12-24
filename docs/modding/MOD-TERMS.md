<h1 align="center">Terms for code mods</h1>

<p align="center">
  <b>Open source, always free, and no game files.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <a href="README.md">Modding</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="cookbook.md">Cookbook</a> ·
  <a href="api-reference.md">API reference</a> ·
  <a href="testing.md">Testing</a> ·
  <a href="publishing.md">Publishing</a> ·
  <b>Terms</b>
</p>

<details>
<summary><b>On this page</b></summary>

- [1. Publish the source, under an open-source license](#1-publish-the-source-under-an-open-source-license)
- [2. Always free](#2-always-free)
- [3. Post it anywhere](#3-post-it-anywhere)
- [4. Never include another game's files](#4-never-include-another-games-files)
- [5. What the game checks, and what it cannot](#5-what-the-game-checks-and-what-it-cannot)
- [6. The game's own license](#6-the-games-own-license)

</details>

> [!IMPORTANT]
> **Draft for the owner to approve.** Written 2026-11-27 from the owner's request:
> "all mods made must be open source and NEVER paid for ... it can be posted
> anywhere". Nothing here is final until the owner says so.

These terms are for **code mods** of Kingdom Hearts II Re:Written: mods that carry a
WebAssembly program (`mod.wasm`) and use the game's host API. They are the rules of
making one, in plain words.

## 1. Publish the source, under an open-source license

- The full source code of your code mod must be public, so anyone can read it, build it
  and check that the `mod.wasm` you ship was made from it.
- It must be under an open-source license: one approved by the Open Source Initiative
  (for example MIT, Apache-2.0, BSD-3-Clause, MPL-2.0, GPL-3.0, LGPL-3.0, Zlib), named
  by its [SPDX id](https://spdx.org/licenses/).
- Put the license id in your `mod.json` as `"license"`, and the address of the source as
  `"source"`. The Mods screen shows both, so players can find your code.
- If your mod is built from other people's code, follow their license too. GPL code
  stays GPL.

## 2. Always free

- A code mod is never sold. No price, no paywall, no "pay what you want" gate in front
  of the download, no locked features, no paid early access, no paid version beside a
  free one, no subscription for updates.
- You may accept donations, as long as the mod and every part of it is the same for
  people who do not donate.
- Do not put advertising inside the mod.

## 3. Post it anywhere

Share your mod wherever players are: GameBanana, Game Jolt, Nexus Mods, GitHub, your
own site, a Discord server. Wherever it goes, these terms go with it: link the source
and keep it free.

## 4. Never include another game's files

- A mod contains only what you made, or what you have the right to share under an
  open license.
- It never contains files from Kingdom Hearts or from any other game: no models, no
  textures, no sounds, no executables, no disc images, no data extracted from them.
- When your mod works with another game the player owns (riding from a skateboarding
  game, say), the player supplies **their own legally obtained copy** through your
  mod's `"needs"`: the game asks them for the file as it starts, and your mod reads it there.
  Prepared data your mod makes from it stays in the mod's cache folder on the player's
  computer, and is never shared.

## 5. What the game checks, and what it cannot

The game shows a mod's `license` and `source` on the Mods screen when they are there.
It does **not** refuse a mod that leaves them out (the owner's choice), and it cannot
tell whether someone is charging money for a mod, or whether the source they link is
really the source of the `mod.wasm`. Keeping these terms is up to every modder and the
sites mods are shared on. If you see a code mod being sold, tell the site it is posted
on and point them here.

## 6. The game's own license

Kingdom Hearts II Re:Written is Apache-2.0. The code mod SDK (`modding/sdk`) and the
examples are Apache-2.0, and may be copied into your mod. Kingdom Hearts and
its files belong to their owners; the rewrite runs on the player's own installed copy.
