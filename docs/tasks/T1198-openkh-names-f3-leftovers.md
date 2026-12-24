# T1198 — OpenKH name lists in the F3 menu and the logs; F3 leftovers: unused Keyblades, Free ability in every form, CAPTURE, FRIEND

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator ("build the remaining usable OpenKH
items into KH2 Re:Written"). Gate: development aid in the test room; no gate moves and no game rule changes at their
defaults. Prerequisites: T1196 (the F3 menu, `dev_names`, `openkh_objects.tsv`). Build identity: local `main` at
`a8077319` plus this change, Rust 1.99.0 Windows MSVC. Source: OpenKH documentation at commit
`2fc6c2c4a9783a7ab0124e2a82cd71fcbae4404b` (Apache-2.0); the install was not opened by this task.

Private evidence (outside the checkout): the downloaded dictionary pages and the demo debug menu page,
`%USERPROFILE%/kh2-mods-out/openkh-dict/` (`obj.md` there is byte-identical to the T1196 copy pinned at `2b068db7`).

## Change

- `data::openkh_names`: OpenKH's dictionaries as `id<TAB>name` files beside the object list —
  `openkh_enemies.tsv` (00battle ENMP id, 213 named of the 229 ids it lists, 0..253), `openkh_commands.tsv` (03system CMD id, 729 named
  of the 751 ids it lists, 0..796; rows named "-" left out), `openkh_bonus_events.tsv` (00battle BONS id = GET BONUS event, 61 named of the
  74 ids 0..73 OpenKH lists; it leaves 13 unnamed), `openkh_icons.tsv` (03system ITEM +0x17, all 60). Lookups `object(id,
  model)` (the record's own row when its model matches, so `_RTN`/`_BTL`/`_TSURU` variants keep their own names;
  else the model's row), `enemy`, `command`, `bonus_event`, `icon`, `icons`, and `ascii` (accents dropped for the
  menu font, which has none). The 1,898 object rows match the install's 00objentry for every id but two (2555
  `F_EX000_DC`, 2561 `H_CM030`, not in OpenKH's list). `.gitignore` admits `source/data/src/openkh_*.tsv`; NOTICE and
  CREDITS.md credit the pages and the commit.
- F3, where the names show:
  - Enemies › Spawn objects (OBJENTRY): each record by its own OpenKH row (previously by model only).
  - Enemies › Summon › Unidentified (and any roster entry the Jiminy journal does not name): OpenKH's name for the
    record instead of "Unidentified enemy"; the model stays in the value column.
  - Enemies › Summoned › an enemy › Enemy tab: new "Stats sheet" row, `ENMP <id> <name>`.
  - Sora › Bonus level: the message names the event ("Bonus level 9: Defeat Shan-Yu"). New page Sora › Bonus
    levels: every BONS id with its event name and whether it is taken; Enter takes that one.
  - Sora › Items by category: new "By icon" section, one page per icon OpenKH names (only icons some item uses).
- Logs (JSON lines): `reaction_offer`, `reaction_taken`, `enemy_deck_pick` and `party_limit_start` gain
  `command_name`, `limit_start` gains `command_name`; the enemy summary gains `enmp_name`; `bonus_level` gains
  `name`; `mission_end` gains `bonus_name`. Null where OpenKH has no name.
- F3 leftovers from T1196:
  - Unused Keyblades: Enemies › Unused models › Detection Saber / Frontier of Ultima (`W_EX010_Y0`/`_Z0`) now go in
    Sora's main hand (`keyblade_model::hold`, `DriveRt::hold_keyblade`; the kit is rebuilt as an equip change
    rebuilds it, every form included); choosing it again, or any equip change, puts the equipped Keyblade back.
  - Free ability: new EDIT switch (Sora › Edit settings › Free ability, `debug_config::FREE_ABILITY`). On, High
    Jump, Quick Run, Aerial Dodge and Glide are at their top level in base Sora and every Drive form, on top of the
    slots and with no AP (`debug_config::free_ability` in `drive_room::rebuild_abilities`). The old one-shot row is
    now "Growth at top level".
  - CAPTURE (Sora › Capture): every PLAYER objentry record; a form's object starts that form with a full gauge, base
    Sora's leaves the outfit, any other is worn in Sora's place (`set_outfit`).
  - FRIEND (Sora › Friend): each party member in the room, then every FRIEND objentry record; the member takes that
    body (`party_room::wear`) and keeps its own stats, limits and AI — all of them can be Goofy.

## Checks

- `cargo test -p data --lib --locked openkh_names`: 1 passed (`dictionaries_read`: row counts, a `_BTL` and a `_RTN`
  row, a renumbered id falling back to its model, enemy/command/event/icon spot rows, the ASCII fold). The only test
  run.
- `cargo check -p main --locked`: PASS. `cargo clippy -p main -p player -p data --lib --locked --no-deps -- -D
  warnings`: PASS.
- `rustfmt --check` (edition 2024) on every file this task touched: PASS. `cargo fmt --all --check` not run: other
  threads' files are mid-edit in the shared checkout.
- The menu pages, the held Keyblades, Free ability, CAPTURE and FRIEND were NOT RUN in the game.

## Skipped, and why

- The unused staff and shields (`W_EX020_Y0`, `W_EX030_Y0`, `W_EX030_Z0`) stay spawned props: they are Donald's
  and Goofy's, and the members' weapon loading (`party_room/weapons.rs`) has another thread's uncommitted rewrite
  in the shared checkout; a held-model hook there would collide with it. No unread file format is involved.
- Free ability's hidden level 5 (OpenKH: the Dragoon Xemnas fight's LV5 High Jump, Aerial Dodge, Glide, Quick Run):
  not built. The exe's growth table (`DAT_1405c9f00`) has 0 as each family's fifth bit, so there is no ability bit
  to set; where the fight's level 5 comes from was not traced. Free ability gives level 4.
- `dbg/friend_param.bin` stays undecoded. Its 19 offsets lead to float records (200, 160, 240, 1000 ...) that look
  like per-world party AI distances, not the FRIEND swap, which needed only objentry and `party_room::wear`.

## Uncertain

- A CAPTURE of a PLAYER object with no motion set Sora can play (other worlds' Sora bodies with their own sets do
  load through Outfits; odd ones such as cutscene-only records may fail) reports through the outfit load's result.
- FRIEND on a body whose motion set lacks a member's limit or AI motions may leave the member standing.
- A held unused Keyblade takes its own attack spheres if its archive has them; if it has none Sora's swings hit
  nothing.
- OpenKH's names are community labels; some are guesses (their own pages say so for a few).

## Number

First committed as T1197 in `d378b243`; renumbered to T1198 because `a95b5fa7` (the Gummi launch voice)
also took T1197 and keeps it.

## Verdict

PASS at build, lint and unit level; the game run NOT RUN.

## Next

Open F3 in a battle room: Bonus levels (take one), Items › By icon, Spawn objects ALL (a `_RTN`/`_BTL` row), Summon
› Unidentified, Unused › Detection Saber (then a form change), Edit settings › Free ability (then Valor), Capture
(Valor's object, a world Sora), Friend (Donald → Goofy); read the log for `command_name` on a reaction command.
