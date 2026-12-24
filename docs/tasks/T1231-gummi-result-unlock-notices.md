# T1231: The Gummi result's unlock notices (#164, #142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1231
- Gate: the Gummi flight's result; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass: "keep working on github issues until they are all closed")
- Prerequisites: T1220, T1221, T1222, T1223
- Build/source identity: local `main` at `84185eb2` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g36`..`g41`
  (FUN_140238820, FUN_140233c10, FUN_140233c90, FUN_140210730, FUN_140209b50, FUN_14023c680, FUN_1401f39c0,
  FUN_1401f3a40, FUN_1401f3920, FUN_140192b00, FUN_140192e20, DAT_1405b6280, DAT_140623bd4) and `files\`
  (advice.bin, advice.lad, advice_030..040.imz, treasure.bin, private copies); runs
  `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\t164b`..`t164g`; the test save `tb_unlock.sav` beside them (a
  copy of a test save with route 2's EX 1 and level 3 closed and every treasure bit but the last set)

## What the game does

- The result's state 4 (FUN_140210730), before the panel opens, does three things in order:
  - writes the found treasures' bits and items (FUN_1402080f0, T1222);
  - copies the run block;
  - runs the unlocks (FUN_140209b50).

  These set the flags the notices read. The record write (FUN_140209750) waits for the result's Decide.
- gb::MENU_RESULT state 6 (FUN_140238820) walks the list at DAT_1405b6280: kinds 6, 7, 8, 10, 9, 11. Each kind shows
  the first advice.bin record of that kind (FUN_140233c10) when its flag holds:
  - kind 6: a first clear opened levels 1 and 2 (DAT_140af7210);
  - kind 7: level 3 opened (DAT_140af7211);
  - kinds 8 and 10: item 0x58 was given for every treasure (DAT_140af5734);
  - kind 9: one notice per item FUN_140205a40 added, with the item's name in the message (not built);
  - kind 11: this level's EX opened (DAT_140af7213[level]). The record is the one whose argument is the level
    (FUN_140233c90).

  For each notice, FUN_140211670 and FUN_140211680 load and show it, then the result goes to state 7. State 7 takes
  Decide once the panel's timer reaches 60 (DAT_140623bd4). That timer has counted since the result began, so the
  210-frame banner wait has already passed it. When the window is gone, state 6 looks for the next notice. With none
  left, the columns come up (state 4).
- The notice is the same advice.lad window as the opening's (T1223). FUN_14023c680 draws the message:
  - at the window's context (FUN_1401f39c0: FUN_140192bb0 / FUN_140192c30), which slides up and fades in with it;
  - in the group's text size (FUN_140192e20) and the context's colour (FUN_140192b00);
  - centred (align 2), half a line lower when the message has one line.

## Built

- `gummi::advice::result_notices` and `ResultFlags`: the list and its conditions. Kind 9 is not built.
- The world map's result:
  - `gummi_result_start` (bits, items, the 0x58 gift and the unlocks) runs on the result's first frame and returns
    the flags. `gummi_save_write` now does only the record write and the treasure share, on Decide.
  - `ResultPanel::hold` keeps the panel waiting after the banner while notices are queued. The prize hand-out waits
    for them too.
  - The notices play on `visual::gummi_advice_notice` with their picture. That picture takes one 2D-layer slot,
    reused by the next notice and the next result.
- `visual::gummi_advice_notice` draws the message. The advice picture helpers (`stored_picture`, `decode`) moved
  there from the flight's pause menu.
- `GummiData` loads advice.bin, advice.lad's sequences and the pictures of records of kind 6 and up.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p visual -p main --all-targets --no-deps -D warnings` | PASS |
| `t164b`, `t164c`: route 1 and route 2 level 1 results on the plain test save | PASS. No flag is set, so no notice shows. The prize hand-out, the box and the close run as before. The close writes the record (`cleared`, `unlocked`, share 43.75 and 31.8) |
| `t164e`: route 2 level 1, rank 6, on `tb_unlock.sav`, with the last treasure found | PASS. The start gives items 105 and 88 (0x58) and opens level 3 and EX 1. The notices follow one another after Decide: kind 7 at 213, 8 at 358, 10 at 503, 11 at 648, each with its picture. The hand-out waited until after them |
| `t164g`: the same, Decide later | PASS. The 334 capture shows "Opened Mission Level 3" with the message "Mission Level 3 unlocked!" centred in the red box under the picture. An earlier build (t164f) drew the message off screen: it added the group's +0x10/+0x14 to the context |
| Kind 6 (a first clear) seen in a run | NOT RUN: the test saves have route 1 cleared |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] The list's fifth entry is taken as kind 9, because the decompile drops it. Kind 9 is not built, so the order
  of the others does not depend on it.
- [I] The banner part of the panel stays as it is while the notices show. Whether the original fades it was not
  traced.
- Text size: group +0x18 is 0 in advice.lad, and the fallback size of 15 is taken as the default, as for the item
  window.
- The task index (`docs/tasks/README.md`) has another session's uncommitted rows, so this record (and T1220 to
  T1223) is not indexed yet.

## Verdict

PASS at run level for the result's notices of kinds 7, 8, 10 and 11, and for the start/decide split of the save
write. #164 and #142 stay open: kind 9, kind 6 by sight, and the opening's button labels (T1223).

## Next

Kind 9 needs FUN_140205a40's list of items added by the flight, which is not traced.
