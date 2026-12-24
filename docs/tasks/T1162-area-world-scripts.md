# T1162 — The area's world scripts run, and their save edits (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("keep working through github issues").
Gate: the story chain's area scripts only; no gate moves. Prerequisites: T1040/T1041 (the story chain), T1159 (the
talk window's choices raise their signals). Build identity: local `main` at `12296354` plus this change, Rust 1.99.0
Windows MSVC, a release build (another thread's uncommitted edits were in the working tree; this change touches none
of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles and disassembly (read-only project copy): FUN_1403a24c0 (op 0x0a), FUN_1403a6420,
  FUN_1403a4f60, FUN_1403a4e10, FUN_1403a4e80, FUN_1403a4d90, FUN_1403a4f90, FUN_1403a50c0, FUN_1403f4a20,
  FUN_1403f4860, FUN_1403f48c0, FUN_1403f4910, FUN_1403f4980, FUN_1403f47b0, FUN_1403f4740, FUN_1403f4ad0,
  FUN_1403ed7d0, FUN_1403ecf30, FUN_1403ed190, FUN_1403a1330, FUN_1403a1680, FUN_1403a14e0, FUN_1403c4a40, and the
  natives 0:61, 0:75, 0:92..0:99 from the trap table dump;
- a census of every installed ARD's type-3 entries and the programs whose op 0x0a names them, with the scripts
  disassembled (`%USERPROFILE%\kh2-issues-out\ws_census*.txt`, `ws\`); the census example was not committed;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\ws1` .. `ws5`.

## What was left

The rewrite ran only an area's ARD scripts named `tutorial-*`, every one of them on entry, from their trigger 3. The
other scripts never ran. Day 3's `tt_leveluptype` stores the dream's choice, so the level-up ability column was never
picked: every level gave the first column's ability ("[I: no save picks one]").

## What the game does

- An area program's op 0x0a names an ARD entry by its raw index (FUN_1403a6420 with type -1). FUN_1403a4f60 lists it
  with the spawn sets (DAT_142a10010, bit 0 = a script).
- The area's start, FUN_1403a4e10, hands each to FUN_1403f4a20. That takes one of eight slots (DAT_142ae5d88, the
  mission's among them), runs trigger 2 once, and makes trigger 3 the main thread.
- FUN_1403f4860 steps the main threads every frame unless DAT_142a11400 bit 5 is set. FUN_1403aabe0 sends every
  signal to trigger 10 of every slot (FUN_1403f4980). The area's end clears the slots (FUN_1403f48c0).
- The shipped scripts (census): the `tutorial-*` windows; the story's item, AP and ability grants on trigger 2
  (`tt_applus1/2`, `tt_drop_*`, `he_drop_*`, `mu_get_ability`, `tr_get_ability1/2`, `lk_get_craw/dash`,
  `ca_drop_coin`, `nm_drop_*`); signal answers on trigger 10 (`tt_leveluptype`, `tt04_ms106`, `al09_check`); field
  controls (`f_he110_control`, `he_trophy`, `tt_mistery`, `wi00_rtn`); copies of `ms_boss` in al05, tr04 and tr09.
- Their save natives:
  - 0:61 is the save's party record of a character (FUN_1403a14e0: Roxas reads Sora's);
  - 0:95 sets record +0xe, the level-up column;
  - 0:92, 0:93, 0:94 and 0:96 add to +9, +0xa, +0xb and +8 (Strength, Magic, Defense, AP bonus);
  - 0:75 sets the weapon and second weapon;
  - 0:97 takes one of an item's stock (second argument 100) or the item out of a record's item slots;
  - 0:98 puts an equipped ability in a form record's first free slot;
  - 0:99 puts an ability in a record's first free slot, equipped when asked.
- A level-up's ability is the row's `+8 + column * 2` with the column from record +0xe (FUN_1403ecf30 and
  FUN_1403ed190 pass it to FUN_1403ed7d0).

## Changes

- `field_tutorial`: starts the scripts the area's op 0x0a names (`AreaSetup::world_scripts`), at most eight, once
  per area load. Each runs its trigger 2 at the start (`ScriptBrain::world_script_start`). The area's signals reach
  trigger 10, then the main threads step. Their 1:41 signals go back to the area, their 1:296 tutorials open as
  before, and their mission calls are logged only.
- `boss::mission_tick` hands the tick's signals to the world scripts after the mission's.
- `enemy`: natives 0:61, 0:75, 0:92..0:99. A record handle names the character (`PARTRAM_HANDLES`). Each edit is a
  `SaveCall` for the host.
- The host carries the edits out on the save image, and on the live numbers the image is written from: Sora's camp
  AP, Strength, Magic and Defense, his ability slots, the stock, and party and reserve members' ability slots.
- `Vitals::growth_column`: read from the image's record, set by 0:95. Level-ups give that column's ability and panel
  line.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `ws1`: tt32 from `jb29.sav`, "Take It" and "You bet it is!" | PASS. `tt_leveluptype` starts at tick 2; signal 9 at 231 gives `LevelUpType { character: 1, column: 0 }` |
| `ws2` / `ws3`: signal 10 at 50, then the growth tour's levels | PASS. Column 1; level 7 learns 411, against 390 with no signal |
| `ws4`: signal 10, then 76 (event 311's jump) | PASS. The hand-over image's record +0xe is 1 |
| `ws5`: tt08 evt program 110 | PASS. `tt_applus1` runs trigger 2 at tick 2: `AddStat { character: 1, at: 8, n: 1 }` |
| The other grant scripts, `f_he110_control`, `he_trophy`, `al09_check` in their areas | NOT RUN |
| The live weapon model after 0:75 (follows at the next load) | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- DAT_142a11400 bit 5, which holds the main threads, has no known setter in the rewrite; the threads always run.
- The `ms_boss` copies' mission calls (table 4) are logged and dropped; the area's mission runs its own script.
- 0:97's slot case and 0:98 change only the image's records (no live form or item-slot copy is updated).

## Verdict

PASS for the host, the level-up column and the AP grant at run level; the other scripts NOT RUN.

## Next

#189: a New Game run with real input; the next stretch of the story chain (TT32_MS302).
