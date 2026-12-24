# T1209: New Game sets START_1, so every world's first area programs are written

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1209 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1201 (story chain from data), T1205 (New Game image), T1207 (title New Game), T1208 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 8445e7cb |

## Problem

Story step 245 in T1208's numbering (Space Paranoids, the Pit Cell tr01,
signal 9) offered nothing in the field. The energy core's Investigate,
command 264 (03system `cmd`: execute 0x7f, argument 9; FUN_1403a8b10 case
0x7f raises the argument), is placed by spawn sets that only tr01's map
program 2 loads. tr01's program table entry stayed 0, so the core was never
there.

The cause was further back. The table entries come from flag scripts
(00progress; FUN_140152e80, op 1 writes programs for the flag's own world).
Each world's INIT flag writes its first areas. Space Paranoids' INIT is
0x442d, and it writes tr01 = [2, 0, 1]. The INIT flags are set by START_1
(0x800, TT). Its script sets 0x814 (TT INIT), 0x815 (SCENARIO_1_OPEN) and
every world's INIT flag. Nothing in the rewrite set 0x800, so no INIT script
ran, and every world started with an empty program table.

A save the installed game wrote during the Twilight Town prologue holds
0x800, 0x814, 0x815 and all the INIT flags, with tr01's programs at (2, 0,
1). The save itself stays local and is not in Git.

## Change

- `area::story_chain::START_FLAG` (0x800) and `new_game_flags`: they set
  START_1 with its scripts. The story walk runs it before the first area.
- `game_save::is_new_game_image`: New Game's image has no record for Sora
  and its dialog's config word set (T1205).
- `room_load`: when the loaded image is New Game's, the progress gets
  `new_game_flags` after `apply_progress`. The start request (tt01) is read
  from the image before this point, so INIT's write to tt01's entry does not
  change the opening.
- `reaction_command`: tour aid. With `KH2RW_TOUR_SORA_AT` set,
  `KH2RW_TOUR_GATE` presses without moving Sora onto the gate. The Pit
  Cell's core stands on a pedestal, so the old placement left Sora falling,
  and he could not take the command.

## Evidence (private, outside the checkout)

`%USERPROFILE%\kh2-story-flags-out\`:

- `census12.txt` and `census13.txt` are the story walk before and after.
  - Before: 739 hops, 525 events, 21 flags the walk had to set itself.
  - After: 850 hops, 619 events, 13 self-set flags. The walk reaches the
    ending.
  - After, Space Paranoids runs tr01 [2,0,1] event 101, tr00 events 102 to
    104, then tr01 [2,0,2]. There signal 9 is raised (flag 0x4405, event
    105), then TR01_MS101 and on to tr05.
- `progscript.py` holds the 00progress flag-script dump (START_1's op 12
  list, 0x442d's op 1 writes). `obj\progress-tt.dbg` and
  `obj\progress-tr.dbg` hold the flag names.
- `runs\pit413e` is story step 413 (0-based, the walk's line 414) in the
  field. tr01 comes up on programs [2,0,2] and the arrival waits on gate
  signal 9. Access Computer (264) is offered at the core. The press gives
  `gate_taken` signal 9, the jump to TR01_MS101 (programs 51), and the
  mission starts. `runs\pit413`, `pit413b` to `pit413d` are the runs before
  the tour aid was fixed.

## Checks

| Check | Result |
| --- | --- |
| cargo build (release, main) | PASS |
| cargo clippy `-p area -p main --no-deps -D warnings` | PASS |
| rustfmt on the changed files | PASS (the only diff is another thread's uncommitted `source/creator/src/area.rs`) |
| Story walk census: Space Paranoids passes the Pit Cell; whole walk to the ending | PASS (`census13.txt`) |
| Pit Cell in the field: the core offers 264, the press raises 9, the mission starts (`runs\pit413e`) | PASS (unattended, with the tour aids) |
| A real New Game from the title through to Space Paranoids | NOT RUN |
| Unit tests | NOT RUN (none cover this; the suite is kept small) |

## Uncertainty

- [I] Where the executable sets 0x800 after New Game's blank image
  (FUN_1401523a0) was not found. No flag script, area op 0x19, entry or
  link record names it, except as 0x815's setter. The rewrite sets it when
  the image is New Game's. The installed game's prologue save shows the
  same flags, but the exact moment it is set is not known.
- A sandbox save (Continue → Sandbox) is unchanged. It does not get these
  flags.
- The exe's flag word index is world*8 + (i>>5), so worlds' rows overlap.
  `Progress` keeps the flag ids, and the walk agrees with the save for the
  flags above.

## Verdict

PASS at census and unattended-run level for the Pit Cell step and the walk.
A New Game played by a person to Space Paranoids: NOT RUN.

## Next

The terminals' world screens (signals 0x3c to 0x3f, 0x57 and 0x58), the
Port Royal 0x3c steps, then the walk's mission ends world by world.
