# T749 — KH2 Mod Studio: new things from scratch, and the written kinds watched in play

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. burba's ask (16:09Z, project thread) was "Make every part of KH2 creatable from scratch, not
just editable"; after T748 the coordinator's next round asked to close the gaps T748 listed, in dependency order,
stopping honestly where blocked: new items and Keyblades, a made ability on a Keyblade, spells with their own
pieces, new enemies in the test room, further control of forms, Drives, limits and summons, and the kinds only
written to files watched in a test room. Gate: none advanced; rewrite design. Prerequisites: T748. Build identity:
branch `wt/creator-tool` from `efa55f88`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM (Steam build
15194255), read only.

Private evidence, outside Git: the session's scratch folder (`game-items`, `game-magic`, `game-six`, `game-combo`,
`game-drive`: the proof mods; `mods-*`: Studio scripts' projects; `shots`) and `%USERPROFILE%\kh2-mods-out\`
(`items-gear`, `magic-own`, `combo-growth`, `six-limit`, `base-limit`, `six-summon`, `drive-cost`: captures,
`.jsonl` logs and `.err` of the test-room runs).

## Changes

- New items (`data::creations::ItemCreation`, numbered with the mod's other creations): an item recipe with
  `"new": true` adds a copy of the game's item it starts from with the next free item id (after new abilities), a
  count place in the save that no row of the installed table names, its own numbers row (equipment) and name and
  description messages. The rewrite keeps the stock by item id (`BTreeMap<u16, u8>`) and saves each count at the
  place the item's row names (`game_save::write_stock`, item +0x12); the installed table leaves 34 of the 0x140
  places unnamed, taken from the last down, so a save made before the mod loads with none of the new item.
- `"ability_made"` on an item recipe gives a new or existing item the ability an attack recipe of the same mod
  makes, resolved when the creations are numbered.
- Spells: `looks_like` (the magc record's effect file), `moves_like` (its six cast motion and blend fields),
  `sounds_like` (its three voice bytes), each from any of the game's spells; `tiers`, one magc record and command
  per tier with its own MP cost and power (attack rows scaled per tier by their sub-number). The test room casts a
  created spell's tier by how far its base spell has grown (`magic_room::current`).
- New enemies: an enemy recipe with `"new": true` and `"base"` adds an `enmp` row of its own (a new `Id`, appended
  by the list's keyed rule). In a test of a mod's creations (`KH2RW_EQUIP_CREATED`), an enemy whose script binds the
  base row fights with the new one (`mods::enemy_stand_in`, in `room_enemy`, `enemy_combat` and the sheet source).
- Table recipes take `"also"`: changes to other tables made with them. A Drive recipe carries its form's command
  (the form item's), whose cost is the Drive gauge the form takes.
- The test room stocks nine of each new item in a test of a mod's creations; the quick gear tour equips a mod's
  new Keyblades first.
- Studio: Items and Keyblades start as new items (Made as switches to a change); the Ability picker lists the
  project's own abilities; Icon is now the inline mark (item +0x17) and Treasure box +0x16 (the Studio had them the
  wrong way round); spells' Effects and Animation steps pick another spell's effect file, cast animation and voice,
  Stats has Grow in tiers; enemies start as new rows (Made as, Based on); Drives show the Drive cost.
- `game/enemy/src/script.rs`: an object's code and work bases wrap as the release build already does; a debug
  build of the party limit tour stopped there with an overflow, with or without mods.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt`; `cargo clippy -p main -p creator -p data -p enemy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p data --lib new_item_gets` (new: a synthetic item table; a new item copied from a Keyblade takes the next id, the last free count place (a key item's bit place is not counted), its own numbers row with the recipe's Strength and the ability, the model field changed) | PASS |
| `cargo test -p creator --lib table_recipe` | PASS |
| `--gear-tour-quick` with a mod of a new Keyblade (Strength 42, the mod's Sky Breaker), a new potion and the attack: "Mods on: New items test"; `menu_equipment` with weapon 604, strength 44, weapon_ability 602 (the made ability's item); Sora swinging it | PASS |
| `--magic-tour` with a Fire-like spell borrowing Thunder's cast animation and voice and Blizzard's effect file, in three tiers: casts of magic type 6 with command 799 (tier 3), motion 62 (Thunder's), MP 100 to 70 (tier 3 cost 30); the capture shows Thunder's raised-Keyblade pose and a blue effect | PASS |
| `--growth-tour` with a new Shadow-based enemy (HP 400%) and a text change: the enemy's `hp` 80 where the game's Shadow has 10; the command menu reads "Strike" | PASS |
| `--party-limit-tour` with Comet's cost 7: `party_limit_start` command 282 cost 7, the others 255 (after the overflow fix; before it the tour stopped with or without mods) | PASS |
| `--limit-form-tour` with Limit Form's Drive cost 1: `drive` form 3 cost 1 (the game's is 4) | PASS |
| `--summon-tour` with a summon team attack's cost changed: FPS Mode (529) ran; its cost is not logged | NOT RUN (as a check of the cost) |
| A new potion used; a Drive's level EXP or abilities in play; names of limits and summons; maps and sounds with real files | NOT RUN |
| Play pressed from the Studio by a person | NOT RUN |

## Uncertainty

- Whether the original executable writes the save's unnamed count places has not been checked; the rewrite does not.
- An effect file made for another spell program shows whatever that program asks it for by number.
- A new enemy fights only where a test of the mod puts it: the game's scripts bind their own rows.
- Two mods' new enemies may pick the same row (the Studio picks the first after the installed table and the
  project's own); the later mod's wins.

## Verdict

PASS for what is listed as PASS; the rest NOT RUN, as listed.

## Next

The motion writer, then model import (Keyblade models, characters), then moves (form attacks on two weapons, enemy
attack patterns), then limit and summon damage maps; a potion used in a tour; a person's pass over the Studio.
