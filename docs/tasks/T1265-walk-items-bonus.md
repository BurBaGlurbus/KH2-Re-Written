# T1265: Torn Pages, Atlantica's items and bonus levels in the story walk; the room reads the live Drive maximum

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1265 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1263, T1264 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 85ce5dd4 |

## Ask

This is stage B of "all flags and story 1:1". T1264 left two groups off
the walk: Pooh's chapters (49 flags) and Atlantica (47). Both wait on
things the player holds, which `Progress::set`'s tail reads:
- FUN_14039aa80 needs Torn Pages (item 0x20);
- FUN_14039a9c0 needs items 0x57 and 0x17, and save+0x352a.

## Findings (headless Ghidra, private notes in kh2-story-flags-out/gh)

**save+0x352a is Sora's Drive gauge maximum.** The save keeps Sora's
gauge at 0x3528 as partial, bars and maximum. The rewrite's save layout
already says so: `save::state::DRIVE` = PARTY + 0x1038 = 0x3528, written
from `drive.partial/level/max`. OpenKh's Final Mix save class names
0x3529 DriveBarCurrent and 0x352a DriveBarMax; that is a label only, not
the evidence. The exe never writes 0x1409acdda directly; only
FUN_14039a9c0 and FUN_14039afc0 read it. So Atlantica's third song
(0x2c27) waits for a Drive maximum of 5 or more.

**Who runs FUN_14039a9c0:**
- FUN_1403c3fe0, an item gained (kind 0x12);
- FUN_1403edca0, a bonus level taken, after FUN_1403edf90 adds its rows;
- FUN_14039afc0's tail.

**Who runs FUN_14039aa80:** FUN_1403c3fe0, on item 0x20.

## What changed

Game rule:
- `source/main/src/test_room/chest.rs` now gives `Progress` Sora's live
  Drive maximum (`sora.player.drive.max`). Before, it read the room's
  stale save image (`save.base`), which bonus levels never update. When
  the maximum grows, the room runs the Atlantica check, as FUN_1403edca0
  does.
- `Holdings::byte_352a` is renamed `drive_max`.

Story walk (development aid; `source/game/area/src/story_chain.rs`):
- **Items.** The walk now gains the items the checks read:
  - a gift row the fired entry names (`trsr` kind 1, FUN_1403a1a60);
  - every chest row (kind 0) of a world the walk has been to, once its
    flag is set [walk: the player opens it then].

  `Progress::gain_item` runs the page and Atlantica checks, as the room
  does.
- **Bonus levels.** When the walk raises a mission's MISSION_COMPLETE or
  MISSION_DEADBOSS, it takes the mission's bonus level once (record +0x0d,
  `trap_mission_dead_boss`). Sora's `bons` rows raise the Drive maximum
  (capped at 9, FUN_1403edf90) and run the Atlantica check.
- **Again when stuck.** When nothing unspent fires, an entry spent before
  the story last moved on can fire again. "Moved on" means an entry flag
  set for the first time. This is how Merlin's book opens chapter 4 from
  the same hb13 programs as chapter 3.
- `Source` gains `treasures()` and `file()`, both with defaults. The
  census example and `main::area::story_walk` implement them.

## Evidence

All private, in `kh2-story-flags-out`:
- census walks: `census22.txt` … `census25.txt`;
- flag tables: `flagtable10–12.tsv`;
- Ghidra output: `gh/w352a.txt`, `gh/rdd.txt`, `gh/r9c0.txt`,
  `gh/dbon/`.

| | T1264 | now |
| --- | --- | --- |
| story flags ever set on the walk | 974 | 1041 |
| story flags set at the walk's end | 954 | 1033 of 1453 |
| Pooh (po) on the walk | 12 | 60 (all chapters) |
| Atlantica (lm) on the walk | 15 | 33 (songs 1–3) |
| setter exists, walk never reaches it | 173 | 106 |

The walk takes five Torn Pages and one Magnet (0x57) from `trsr`. It finds
no Thunder (0x17) and no second Magnet there.

## Checks

| Check | Result |
| --- | --- |
| rustfmt on the changed files | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy -p main --no-deps --all-targets --locked -- -D warnings` | PASS. Without `--no-deps`, `creator` fails on another thread's uncommitted code, not part of this change |
| census walk and `--flag-table` | PASS (counts above) |
| a room run showing Atlantica's 3rd song opening from the live gauge | NOT RUN |
| full test suite | NOT RUN (owner's rule) |

## Uncertainty

Several parts of the walk are assumptions, not traced rules:
- That the player opens every chest as soon as its flag is set.
- That a mission's bonus level comes with its complete or dead-boss
  signal. Bonus levels an enemy names, rather than a mission, are not
  modelled.
- Where the game hands out the other magic items (the second Magnet,
  the Thunders) is not traced. Atlantica's songs 4 and 5 stay off the walk.

## Verdict

- PASS for the page and song-3 groups and for the room's Drive-maximum
  fix (by code reading; no room run).
- FAIL for "every flag 1:1". Left: Atlantica 4–5, the Coliseum cups, the
  Twilight Town job counts, the Port Royal ship stages, and the one-off
  branches.

## Next

- Trace the magic item gains, for Atlantica 4–5.
- The Coliseum cup menu's programs.
- The Day 2 job total from the TT06 mission traps.
