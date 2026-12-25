<h1 align="center">Modding Kingdom Hearts II Re:Written: start here</h1>

<p align="center">
  <b>Three ways to change the game, and where to start with each.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <b>Modding</b> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="cookbook.md">Cookbook</a> ·
  <a href="api-reference.md">API reference</a> ·
  <a href="testing.md">Testing</a> ·
  <a href="publishing.md">Publishing</a> ·
  <a href="MOD-TERMS.md">Terms</a>
</p>

There are three ways to change the game. Pick the one that fits what you want to make.

| | Who it is for | What you make | Where to start |
| --- | --- | --- | --- |
| **1. Mythril Studio** | Anyone; no programming | New attacks, spells, items, Keyblades and enemies, in a window with a preview, exported as a `.kh2mod` | Mythril Studio (its own repository; `docs/creator-kit.md` there) |
| **2. Drag-and-drop mods** | Players, and modders who change files | Replacement models, textures, sounds, text, tables and scripts. `.kh2mod` files, OpenKH Mods Manager mods and `.kh2pcpatch` patches all go in the mods folder as they are | [mods.md](../mods.md) |
| **3. Code mods** | Experienced modders | Programs that change how the game plays: new mechanics, meters and HUD, a camera of your own, another game's riding on Sora | This folder |

All three end up as a `.kh2mod` in the `mods` folder, turned on and off on the title
screen's **MODS** screen. A code mod can carry replacement `files/` too. Any mod keeps
the new files it brings (pictures, sounds, models) in an `assets/` folder, in subfolders
by kind (`assets/images`, `assets/sounds`, ...): see [mods.md](../mods.md#assets).

Any mod can also carry `create/` recipes, small JSON files that change the game's tables
by name. Mythril Studio writes most kinds; five are small enough to write by hand
(synthesis, puzzle pieces, the Journal, Gummi parts and AI scripts): see
[recipes.md](recipes.md).

## Code mods

A code mod is a small program compiled to WebAssembly (`mod.wasm`) that the game runs in a sandbox, 60 times a second: on every screen for a mod made for host API 1.3 or later, and while the field is up for an older one. It reads the pad, Sora, the camera, the room's collision, the room's enemies and the game's events, and it can lock and move Sora, pose him, take the camera, strike enemies, draw its own HUD, show the game's models and its own meshes in the world, play its own sound and give the player settings pages in the camp menu.

With the permissions for them it can also change the save's progress, bring in enemies, decide who is in the party, put a row on the title screen, and show other players' Soras from packets sent between games on the player's own network. It cannot touch your files, the internet or other programs: it only has what the game hands it, and the Mods screen lists what each mod may do.

**Every code mod must be open source and free.** Read the [terms](MOD-TERMS.md) before
you publish one.

| Read | For |
| --- | --- |
| [tutorial.md](tutorial.md) | Your first code mod, from installing Rust to the `.kh2mod` |
| [api-reference.md](api-reference.md) | Every function, its arguments, units and limits |
| [cookbook.md](cookbook.md) | Recipes: a meter, a key toggle, a custom camera, holding Sora, reading a disc image, the party, a title row, packets on the LAN, other players, ... |
| [testing.md](testing.md) | Running, logging, reading why a mod was turned off |
| [publishing.md](publishing.md) | Packing, the terms, where to post |
| [MOD-TERMS.md](MOD-TERMS.md) | The rules: open source, always free, no game files |
| [code-mods-design.md](code-mods-design.md) | How it works inside the game, and why |
| [compatibility.md](compatibility.md) | Format and API versions, what keeps a mod loading, the stability rules, the compatibility check |
| [other-languages.md](other-languages.md) | Code mods in C and other languages: what a module has to be, the C header (`modding/c/kh2mod.h`), a C example |
| [FOR-AI.md](FOR-AI.md) | The whole manual in one file, to hand to an AI assistant |
| [mod.schema.json](mod.schema.json) | JSON Schema for `mod.json` |

The SDK, a template and four working examples are in [`modding/`](../../modding/):
`modding/sdk` (the `kh2mod` Rust crate), `modding/template/code-mod`,
`modding/examples/hud-counter`, `modding/examples/stamina` and
`modding/examples/api-tour` (a check of the game: it calls every 1.13 to 1.22 function and says
what each gave; see [testing.md](testing.md#the-api-tour)). `modding/examples/c-hello` is a
mod written in C against `modding/c/kh2mod.h` ([other-languages.md](other-languages.md)).

### Using an AI assistant

Give it [FOR-AI.md](FOR-AI.md) (or this folder) and the `modding/` folder, and say
what you want to make. FOR-AI.md holds the rules, the whole API, the SDK and the build
steps in one place, and tells the assistant what is not possible yet so it does not
invent functions.
