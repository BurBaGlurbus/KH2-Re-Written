# T705 — Owner bugs: the Drive gauge at 0, Customize shortcuts that would not take, spell tiers in the debug menu

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, briefed by the coordinator from burba's three reports. Gate: playable room and camp (P19
work); no gameplay gate moves. Prerequisites: T108/T113 (Drive forms), T314 (the L1 shortcut menu), T136 (spells),
T323–T329 (saves and the world map hand-over), T381 (the sandbox), T704 (Drive entry points). Build identity: local
`main` after `71cf6ae5`, package 0.1.2. Source: the selected Steam KH2FM build, validated by each run; the install
was only read.

Private evidence (outside the checkout): the earlier specs `research\playable-room-20261008\drive-01\drive-spec.md`
(§1.4 level-up, §1.6 refill), `camp-07\customize-spec.md` (§1.2 shortcuts, FUN_1403c41c0) and `magic-01\magic-spec.md`
(§1.2 FUN_1403f2290); the 00battle `bons` and `plrp` tables dumped with `file_dump` to a scratch folder. Runs and
screenshots in `%USERPROFILE%\kh2-t705-out\` (`camp.sh`, `magic.sh`, `drive.sh`, `place.py`; runs `s1`, `s2`, `m1`,
`d1`, `d2`, `v1`, `v2`). No new Ghidra work.

## 1. The Drive gauge stayed at 0

**Cause.** The sandbox (title Continue → world map → field) hands the field an image the world map's camp wrote.
`write_camp_save` fills Sora's record (HP 20, MP 100) when the image has none, but not the gauge bytes, so the record
says "a game is behind this image" with Drive `[0, 0, 0]`. `apply_game` then takes the image's gauge over the room's
full one, the room's capture writes the zeros back, and every room after starts at 0 bars with no maximum. The same
image's stock (the world map camp's) holds no form item, so `apply_game` also took every form away.

**What the executable does.** A new game's record has no Drive bars (00battle `plrp` key 0); only bonus levels raise
the maximum (FUN_1403edf90: `max = min(max + row.drive, 9)`). Sora's `bons` rows add 12 bars in all (bonus levels 21,
31, 35, 52 (+6), 67, 70, 71), so at the story's end his maximum is 9. The level is kept in the save (+0x1038..) and
carried from room to room; save points heal HP and MP only (FUN_140418f30), no refill.

**The missing flag test from T704** (FUN_140401d60 case 4, the handle at +0xc with bit 5) can only grey the Drive
command, never enable it; it is not what kept the command grey. The gauge (cost ≤ level) and the empty form list
were. It stays open as T704 left it.

**Change.**
- `level_growth::story_drive_max`: the maximum once every Sora bonus row is taken (9 on this build's table).
- `game_save::apply_game`, sandbox only: a loaded gauge below that maximum gets it and is refilled (FUN_1403c2020)
  [test-room choice, as a fresh room starts full]; a gauge already at the maximum keeps its bars from the save.
  The room's form grant stays when the image's stock holds no form item (the sandbox is the story's end, where all
  five forms are owned). Story mode and test rooms keep the image's gauge as it is.
- A `loaded_drive` log event (gauge, saved bytes, owned forms) after a load.

## 2. Customize: the shortcut slots would not take a spell

**Cause.** The camp's item table gave spell items (type 0x12) command 0 and no command name. So the four slots
showed "–––" even when they held Fire / Blizzard / Thunder / Cure (no item matched the command), and picking a spell
in the popup stored command 0: nothing seemed to be selected. Every spell row in the popup also showed the
"Don't MP Charge" glyph.

**What the executable does.** FUN_1403c41c0 gives a type-0x12 item the command of its spell's current tier
(FUN_1403c5900), named by that command. After the magic slots are rebuilt, FUN_1403f2290 rewrites every shortcut
slot whose command is a spell's (Execute 2) to that spell's current tier. A popup spell row shows the ⊘ glyph only
when the spell is set to "Don't MP Charge" (FUN_14034be10).

**Change.**
- `MagicRt::spell_commands` (FUN_1403c41c0 for the element items) and `MagicRt::current_shortcuts`
  (FUN_1403f2290). The field camp's item table takes each owned spell's current command and name
  (`CampSide::spells`), and Customize opens on the field's shortcuts at their current tiers.
- The shortcut slots are rewritten when the room starts, after a load, when the camp closes and when the debug menu
  changes a spell's level.
- The popup's spell rows show the MP Charge state.

## 3. The debug menu's spell tiers

The tier was already generic: the cast takes FUN_1403c5dc0's record for the element item's count, and the Items page
already changed that count, but nothing said so. F3 → Sora → **Magic** now lists the six spells by their current
tier's own name (Thunder, Thundara, Thundaga, ...) with "Tier n / 3" or "Not owned"; Left/Right change it through
`set_spell_tier`, which sets the element item's count in the field's and the camp's stock and the magic slot, and
rewrites the shortcuts. `KH2RW_SPELL_TIERS=f,b,t,c,m,r` [test aid] sets the same at an unattended run's start.

## Checks

| Check | Result |
| --- | --- |
| Unit tests: `story_drive_max` (sums Sora's rows, caps at 9), `sandbox_drive` (no bars → 9 full; at max keeps its bars; outside the sandbox untouched) | PASS |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS: 1817 passed, 0 failed |
| `cargo build --locked`, smoke `cargo run -p main --locked -- --frames 180` | PASS |
| `tools\Build-Launcher.ps1 -Skate3` (release, `skate3` feature) | PASS: `target\release\KH2RW Launcher.exe` |
| Each of the three commits' trees, `cargo check -p main --all-targets` on a private export | PASS |
| Owner's own hand-over image (`saves\handoff.sav`, Drive `[0, 0, 0]`, HP 20), copied and loaded with `--sandbox` | PASS: `loaded_drive` level 9 / max 9, forms 1–5 owned (before the form fix: none owned) |
| Same image moved to bb05 (Dark Thorn, `--boss-fight`), `KH2RW_TOUR_DRIVE=1`, no refill aid | PASS: the tour walked the deck to Drive and took Valor (9 → 6 bars, 4 form bars) |
| Camp tour (`KH2RW_TOUR_KEYS`): Customize → Sora → Shortcut 1 → Thundaga | Before: slots "–––", the pick stored nothing. After: slots Firaga / Blizzaga / Thundaga / Curaga, the pick stored Thundaga |
| Magic tour with `KH2RW_SPELL_TIERS=1,3,2,1,0,3` | PASS: Fire cast at level 1 (cmd 49), Blizzard 3 (122), Thunder 2 (123, Thundara), Cure 1, Reflect 3; Magnet not owned, not cast |

## Uncertainty and open items

- The sandbox's full gauge on a fresh or zeroed save is a test-room choice, not the executable (which starts a new
  game with no bars and fills by play). The story-end maximum is the executable's rule applied to every Sora bonus row.
- The world map camp still writes a Sora record with no Drive bytes; the room makes up for it in the sandbox. Story
  mode is unchanged (a new game has no bars, as in the executable).
- The Magic page's key presses were not driven in a run: the page uses the same Left/Right rows as Items, and the
  tier change was checked through the same setter by the test aid.
- The world map's own camp has no magic slots, so its Customize still lists spell items with no command; only the
  field's camp was fixed.
- FUN_1403f2290 writes 0 into a spell shortcut whose spell is not owned; this follows the trace and was not seen in
  a run.
- Nothing was compared with the installed game.

## Verdict

PASS for the three fixes in the room's runs and unit tests; installed-game comparison NOT RUN.

## Next

The world map camp could write the room's gauge bytes with Sora's record. FUN_140401d60's +0xc bit 5 term stays open
(T704).
