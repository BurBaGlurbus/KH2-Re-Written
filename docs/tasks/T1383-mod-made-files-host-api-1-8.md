# T1383 — Code mods make files at run time (host API 1.8), for the Mirage Arena hub

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1383 |
| **Gate** | none moved ([rewrite design]: code mod plumbing; the arena itself is another game's area, built by the KH2 Multiplayer mod in its own repository, never in this one) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-17: the multiplayer mod gets Birth by Sleep's Mirage Arena in the middle of the world map as its hub, with a person to talk to that opens a match menu, practice waves of Heartless and a dummy to train on) |
| **Prerequisites** | T1064 (code mods), T1370 (title row), T1372 (session travel), T1374 (host API 1.7), the made-world system (`creator`, `data::worlds`) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `38f48e21` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): the arena's probe output, the made world's files and timings, the compatibility check's output and the run's logs and captures.

## What changed

1. **Made files.** A code mod writes files under `made/create/` and `made/files/` in its cache; as the game reads the mods (`mods.rs` `read_mod`, before the recipes are migrated and the worlds registered), those stand as the mod's own `create/` and `files/` (a file the mod holds itself wins; the mod's file cap still counts). So a mod can build a world, a room's map or a recipe from the player's own install (`needs`) and ship none of it. The game reads them from its next start. `mods::code::made_dir`.
2. **`world_find(name)`** (World group): the number this run gives a made world (or a world's file code), `-4` none. Made worlds are numbered as the mods are read, so a mod looks it up. SDK `world::find`.
3. **Event 13, a talk ended** (`field_npcs.rs`): a = the person's talk number (a made room's person who says the recipe's own words is 20000 + area × 32 + its place), b = world << 8 | area. SDK `Event::TalkEnded`. The mod opens its menu on it.
4. **`enemy_spawn_dummy`** (Spawn group): as `enemy_spawn`, with the debug spawn's rules Infinite health and Doesn't attack back (`EnemyGallery::queue_spawn_ruled`, `SpawnRules { endless_hp, harmless }`).
5. **Faster map writing** (`data::map_write::indexed`): the median cut that turns a made room's pictures into palettes kept each box's channel ranges instead of reading every colour again for each cut. The same output; one arena room's build went from 7.25 s to 1.61 s.
6. **Mod spawns get their AI again** (`mod_hooks.rs`): `MOD_SPAWN_SERIAL` was 0xe000, the range T1381 gave the party's drawn enemies (`shared_enemies::SERIAL`), so `shared_enemies::is_drawn` took every mod's enemy for a drawn one and `area_enemies` never armed it: since T1381 a mod's `enemy_spawn` brought in an enemy that stood unseen and never fought. Mod spawns now take 0xb000.
7. **A room left during a talk** (`field_npcs.rs`): the talk's end looked its person up by index in the new room's list (`current.npcs[i]`) and panicked when that room had fewer people; now `get`.
8. **A made person's talk camera** ([rewrite design]): a made room's person (talk number from `creator::area::SAYS_TALK`) whose model's target shape is under 20 units (the Moogle's is about 2: the game talks to it through its shop, not this camera) is framed from 150 units out and 100 up; the camera had stood inside the floor.
9. **Chain test paths** (`save_files::chain_args`, [Test aid]): `{n}` in `KH2RW_CHAIN_ARGS_<PROGRAM>` is how many runs of that program came before in the process, so a room a mod's travel hands over to gets a capture folder and log of its own (the second room had been refused: its log existed).
10. **A mod's textures in the field** (`mod_hooks::present`): the field's presentation now takes every texture the mods hold that it has not got (from `OutsideMods`, which knows them all). A texture a mod made at its start, off the field or on a long tick reached only that store, so its HUD triangles were left out in the field (the multiplayer mod's menu drew only its dimming).
11. `HOST_API` 1.8, `api::ADDED`, the SDK (`API_MINOR` 8), `api-reference.md`, `compatibility.md`, `FOR-AI.md` (regenerated).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS for these files (another thread's `summon.rs` differs) |
| `cargo test --locked -p code_mods -p data` (the SDK drift test included) | PASS (29, 24) |
| `cargo build --locked --release -p main` | PASS |
| `cargo clippy -p main -p code_mods --all-targets --locked --no-deps -D warnings` | PASS for these files (the known findings in `boss.rs`, `reaction_command.rs`, `world_map/made.rs`, `data/worlds.rs` remain) |
| `mod_compat_check` on the made files as a plain mod (70 files, 14 changes) as a folder, `.kh2mod` and `.mspproj` | PASS |
| The mod's arena tests: its recipes read as the game reads them; the world's music from `03system.bin` | PASS (mod repository) |
| First start with the mod (`a1`): the mod made the arena (plaza 10688 triangles, 38 of 39 pictures HD; stage 6340, 19 of 19; ring 10336, 20 of 24) and the title said so | PASS (log, capture) |
| Whole game, sandbox (`a5`): landed in Twilight Town, the mod's travel took Sora to the arena's plaza (world 19 this run), the Moogle's talk ran its two windows and event 13 opened the mod's menu; its Practice row took Sora to the stage | PASS (logs, captures); then the game panicked: the run's talk presses had started a second talk under the menu and the room changed during it (item 7), and the menu's Choose was also the game's Talk (the mod now blocks the game's buttons while its menu is open) |
| `a6`: waves came, but their Heartless never moved, fought or showed | FAIL: item 6 |
| `a7`: wave 1 (three Shadows) and wave 2 armed (`enemy_battle_enabled` ×8), fought and beaten on the stage (damage numbers, a level up), wave 2 came only after wave 1 fell; the mod's travel to the Training Ring and its dummy (`mod_spawn` `dummy: true`) | PASS (logs, captures) |
| `a8`: the Moogle's talk camera stood under the floor (sky only) | FAIL: item 8 |
| `a9`: the Moogle framed from in front; the mod's menu opened (its rows took input) but only its dimming drew | PASS (camera), FAIL (menu): item 10 |
| `a12`: the mod logged 590 quads at full alpha submitted and accepted on its menu's 60th tick, none drawn | diagnosis for item 10 |
| `a13`: the arena page drawn over the plaza (Match, Rules, Start, Call, Practice, Training, help line) | PASS (capture) |

## Uncertainty and open items

- No player-against-player hits exist in KH2RW: the mod's matches gather the players on the stage but do not keep score. That needs a change to how other players' blows land (T1376 lets them hit enemies only).
- A made world's number can change between runs when mods change; mods must use `world_find`.
- The made files are read only as the game starts: the first start after the mod is turned on makes the world; it shows from the next.

## Verdict

PASS at build, unit, compatibility-check and one-game field level. Two games in the arena (Start, Call), and two PCs, NOT RUN.

## Next

Player-against-player hits for the arena's matches (with the party thread, which owns `other_players`).
