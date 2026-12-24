# T1266: bonus levels hand out their magic; Atlantica's last songs on the walk

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1266 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1265 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 5e866c1d |

## Ask

Stage B of "all flags and story 1:1". After T1265, Atlantica's songs 4
and 5 were still off the walk. They wait for a second Magnet (item 0x57,
twice) and for Thunder three times (item 0x17). Neither the chests nor
the event gifts give either one.

## Findings (headless Ghidra, private notes in kh2-story-flags-out/gh)

FUN_1403c3f00 is the item giver. FUN_1403edf90 (one row of a bonus level)
calls it for the row's two "ability" slots (`bons` +8 and +0xa), so those
slots can hold any item. FUN_1403c3f00 then routes the item by its kind:
- an ability (kind 0x13) goes to FUN_1403a1330;
- anything else, the magic elements included (kind 0x12), goes to
  FUN_1403c3fe0, which raises the stock count and runs FUN_14039a9c0.

The missions' bonus rows give Sora:
- Fire 0x15 (HB08_MS102 and AL05_MS203);
- Blizzard 0x16 (HB04_MS403);
- Thunder 0x17 (HE18_MS108, MU08_MS204 and LK15_MS202);
- Reflect 0x58 (WI03_MS104, TR09_MS205 and BB15_MS203);
- Magnet 0x57 (CA01_MS204 and EH14_MS103).

## What changed

Game rule:
- `test_room::camp_menu` now hands what a bonus row names over by item
  kind, as FUN_1403c3f00 does. An ability goes to the ability slots, as
  before. Any other item goes to the stock (`ItemRt::give`, or the camp's
  stock). Before, every bonus row item went to the ability slots, so a
  bonus level's magic element became an "ability".
- `level_growth::apply_bonus` marks the numbers dirty, so the camp hands
  the row over at once. Before, it waited for the next level-up.

Story walk (`area::story_chain`): a won mission's bonus level now also
gains the checked items in its rows (`bonus_gains`).

## Evidence

Private, in kh2-story-flags-out:
- `census26.txt`, `census27.txt`, `flagtable13.tsv`;
- the bonus listing from the walk;
- `gh/rfe0.txt`, `gh/rf00.txt` and `gh/dbon/` (the decompiled
  FUN_1403c3f00, FUN_1403c3fe0, FUN_1403edca0 and FUN_14039a9c0).

| | T1265 | now |
| --- | --- | --- |
| story flags ever set on the walk | 1041 | 1064 |
| story flags set at the walk's end | 1033 | 1056 of 1453 |
| Atlantica (lm) on the walk | 33 | 56 (every song; only its six fail branches left) |
| setter exists, walk never reaches it | 106 | 83 |

## Checks

| Check | Result |
| --- | --- |
| rustfmt (changed hunks; camp_menu's other unformatted lines from e63f2613 left alone) | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy -p main --no-deps --all-targets --locked -- -D warnings` | PASS |
| census walk and `--flag-table` | PASS (counts above) |
| a room run: a bonus level's magic element counted in the stock | NOT RUN |
| full test suite | NOT RUN (owner's rule) |

## Uncertainty

- The room's stock path for kind 0x12 is `ItemRt::give`. It is not yet
  checked that the field's Magic command reads the stock the same way the
  exe does.
- FUN_1403c3fe0's special case for kind 0x15 (a slot record) is not
  ported for bonus items.

## Verdict

PASS for Atlantica on the walk and for the room's routing by kind (by
code reading). FAIL for "every flag 1:1": the Coliseum cups, the
Twilight Town job counts, the Port Royal ship stages and the one-off
branches remain.

## Next

- The Coliseum cup menu's programs.
- The Day 2 job total from the TT06 mission traps.
