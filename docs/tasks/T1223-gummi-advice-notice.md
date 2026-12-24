# T1223: The Gummi opening's advice notice, and the Advice Log's seen pages (#164, #142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1223
- Gate: the Gummi flight's opening; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass: "keep working on github issues until they are all closed")
- Prerequisites: T1199, T1203 (the pause menu and its Advice Log), T1222
- Build/source identity: local `main` at `f129cc7a` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g25`..`g35`
  (FUN_1402c7e20, FUN_1402c7e70, FUN_14020fed0, FUN_140233a40, FUN_14020ff40, FUN_14023ccc0, FUN_14023c980,
  FUN_14023c680, FUN_14023c8d0, FUN_14023cc60, FUN_14023cee0, FUN_140151ae0, the path strings at 0x1405b6328,
  DAT_140623bf8) and `files\` (advice.bin, advice.lad, advice_000.imz, private copies); run
  `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\t164a*`

## What the game does

- `gumibattle/advice.bin` holds 0x40-byte records from +8, with the count at +4:
  - +0 the id;
  - +4 a condition kind;
  - +8 its argument;
  - +0xc an order;
  - +0x10 a message;
  - +0x14 the Advice Log's page number.
- A seen id has its bit in DAT_1409ba868 (save +0x10fb8). FUN_1402c7e20 tests it and FUN_1402c7e70 sets it.
- The opening (FUN_14020ff40) state 0 picks a record with FUN_140233a40 and keeps it (+0x20). The pick is the record
  of lowest order whose id is unseen and whose condition holds:
  - kind 0: no argument, or advice `arg` seen;
  - kind 1: the route is `arg` and the record is not a first one (FUN_140209980);
  - kind 2: the Gummi stock holds item `arg`;
  - kinds 3 and 4: the chosen ship holds block `arg`;
  - kind 5: not a first record, and the mission level (FUN_140151ae0) is `arg`.

  FUN_140211670 then loads the notice (FUN_14023ccc0): `gumibattle/advice/<lang>/advice.lad`, a LAYD with one
  SEQD, and the page's `advice_%03d.imz` as its image.
- State 1's end (the look's 120 frames, or Decide) shows the notice (FUN_140211680) instead of the mission window
  and goes to state 3 without restarting its timer. State 3 waits for Decide. Then FUN_140211650 closes the notice,
  FUN_1402c7e70 marks the id seen, and the mission window opens (state 2).
- Decide counts in states 1, 2, 3 and 5 only when no notice was picked, or once the opening's whole time (+0xc)
  reaches 300 frames (DAT_140623bf8).
- The notice (FUN_14023c980):
  - Showing plays group 4 with sound 0xf3729, then group 5 holds.
  - A close request taken in group 5 plays group 6 with sound 0xf3730, then frees the window.
- The Advice Log (FUN_1402f0e20) lists kind-0 records and records whose id is seen.

## Built

- `gummi::advice`: the record reader, the seen bits and the pick. Kinds 3 and 4 never hold, as there is no
  blueprint.
- `gummi::goal::Opening`:
  - the `Notice` and `NoticeClosed` steps;
  - the whole-time count;
  - Decide's 300-frame gate.
- `visual::gummi_advice_notice`: the window's states, groups and sounds.
- `gummi_flight::advice` loads the layout and the picture, then draws it on the 2D layer. The picture's slot stands
  for image 0.
- A shown notice's id goes back as `--gummi-advice`. The world map sets its bit in the loaded save.
- The pause's Advice Log lists the pages of the save's seen ids and the notice's page.
- Tour aid: unattended, Decide is pressed while the opening waits on the notice.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p visual -p main --all-targets --no-deps -D warnings` | PASS |
| `t164a`: route 1-1 flight with no save, captures at 150, 200, 290, 330 and 700 | PASS. The pick is advice 0 (page 1). The notice showed at 122, and the unattended Decide closed it at 301, the first frame past 300. The mission window followed, then the launch at 422 and play at 614. The 200 capture shows "GUMMI BATTLE TIPS / Basic Controls" with its picture over the stage. At 330 it is gone and the mission window is up |
| A flight with a save that has seen advice, and the hand-back | NOT RUN: unattended flights don't hand back |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [Not built] The notice's button labels (FUN_14023c680, part 0xd..0xf). They come from a help-text table found by
  the picture's name (FUN_1402f02e0, DAT_140bee3e8), and no installed file for it was found (as in T1203). The
  capture shows the picture's text box empty.
- [I] Kind 0's argument check reads FUN_1402c7e20 of +8: the decompile drops the call's argument.
- Kinds 6 and up (records with messages, used elsewhere: the result's state 7 and its +0x28 count for kind 9) are
  not built.

## Verdict

PASS at run level for the notice's pick, its timing and its look in the opening. #164 and #142 stay open.

## Next

The help-text table for the notice's and the Advice Log's labels; the result's state 7 notices (kinds 6+).
