# T1205: New Game's difficulty and vibration reach the field

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1205 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1040's New Game image (`story::new_game`) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 52428d96 |

## Problem

The New Game image holds the dialog's choice: difficulty at +0x2498 and
the config word at +0x41a4 (0x40b, with bit 0 clear for vibration on). It
has no record for Sora (max HP 0) because the field fills the members on
arrival. `apply_game` and `apply_camp` stop at an image with no Sora
record, so the choice never reached the field. Every New Game played at
the room's own difficulty and config. This gap had been open since T1040.

## Change

An image with no Sora record whose config word is set is New Game's.
A blank, story-only image has config 0. For New Game's image:

- `apply_game` takes the config word and the enemy runtime's difficulty
  (`difficulty_of`, shared with the full path).
- `apply_camp` takes the config word and the camp's game mode.

Story-only images made from a game that started as a New Game carry the
same choice, which is also right.

## Checks

| Check | Result |
| --- | --- |
| clippy, fmt | PASS |
| New Game on Critical shows Critical damage in the first fight | NOT RUN |
| New Game with vibration off keeps it off in the camp's settings | NOT RUN |

## Uncertainty

- The test is "config word not 0". An image from an older build that
  saved config 0 with no Sora record keeps the old behaviour.

## Verdict

PASS at build level. In-game use is NOT RUN.

## Next

None for this gap.
