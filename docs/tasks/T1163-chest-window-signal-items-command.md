# T1163 — A chest window's close raises signal 0x24, and the Items command's lock (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("keep working through github issues").
Gate: the story chain's Day 3 dream only; no gate moves. Prerequisites: T1162 (the area's world scripts), the chest
windows (T334-T339). Build identity: local `main` at `65d07486` plus this change, Rust 1.99.0 Windows MSVC, a release
build (another thread's uncommitted edits were in the working tree; this change touches none of their files). Source:
the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles and disassembly (read-only project copy): FUN_140159100, FUN_140159180, FUN_140159970,
  FUN_140158ee0, FUN_140159320 (the `dk::TREASURE_*` constructors and their vtables), FUN_1403b26b0, FUN_1403b27c0,
  FUN_1403f36c0, FUN_1403c47a0, FUN_1403c3f00, FUN_1403c3fe0, the trap table's 1:322 (FUN_140430130), a search for
  every `[reg + 0x24]` bit operation;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\ws8` .. `ws10`.

## What was left

TT32_MS303 (Day 3's dream, after the level-up choice) waits for the area signal 36 to give the Items command back
(1:322) and open the Items tutorial (16130); closing that raises the exit that plays event 313. Nothing in the rewrite
raised 36, and 1:322 was not translated, so the chain stopped at the chest.

## What the game does

- `dk::TREASURE_BOX_INFO` (the small chest's item window, FUN_140159550) has FUN_140159100 as its first method, run
  when the window is released: it closes the picture and raises the area's signal 0x24 (FUN_1403aabe0), always. The
  big chest's window (`dk::TREASURE_EVENT_INFO`, FUN_140159180) raises none.
- The command menu's set-up (FUN_1403b26b0) sets its +0x24 bit 4 when the save's first-consumables list (+0x36e8,
  filled by FUN_1403c47a0 as consumables arrive) is empty. FUN_1403b27c0 is true while bit 4 is set or the list is
  empty; FUN_1403f36c0 then builds the Items row as the blank command 0x68.
- 1:322 (FUN_140430130) clears bit 4.

## Changes

- `visual::treasure_info`: counts the chest windows released (`take_boxes_ended`).
- `room_hud`: each released chest window raises the area's signal 0x24.
- `enemy`: 1:322 `command_enable_item` is forwarded; the script host collects it with the other menu switches.
- `reaction_command::State::items_locked` (bit 4): set when an area starts and no consumable was obtained yet,
  cleared by 1:322 from the mission or a world script. While it or the empty list holds, the Items row is the blank
  command, dimmed, and opens nothing.
- [Rewrite] Some of the rewrite's grants (prize pickups, sandbox unlocks, made saves) fill the stock or Sora's item
  slots without the list, so a consumable held also counts as obtained.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p enemy -p visual -p main --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `ws9`: tt32 program 155 from `ws6.sav`, chest tour | PASS. Chest at 61 (signal 31), box window at 121, released at 223: signal 36, `command_enable_item`, tutorial 16130 |
| `ws10`: the same with signal 36 at 60 and autoplay | PASS. Tutorial closes at 240, signal 34 with 16130, mission exit -1, signal 15, event 313 to tt32 entrance 51 |
| The blank Items row on a save with no consumable (the runs' saves held potions) | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The mission's and world scripts' other menu switches (1:334, 1:354, 1:356) are still dropped; only 1:322 is
  carried out for them.
- The menu's set-up is taken to run once per area (with Sora's object); its other bits (3, 5, 6) are not modelled here.

## Verdict

PASS at run level for the signal and the chain step to event 313; the blank row NOT RUN.

## Next

#189: tt32 entrance 51 (the next stretch of the dream); a New Game run with real input.
