# T1254: The reaction command search stops where the game's does (#208)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1254
- Gate: the reaction command slot's behaviour; no gate moves
- Owner: Claude for burba, 2026-12-10. The coordinator's brief: #208's next step after T1253.
- Prerequisites: T1253
- Build/source identity: local `main` at `ea432f5b` plus this change. The release `KH2RW.exe` was built from it on
  2026-12-10. The selected Steam KH2FM build was validated at each run. The install was only read.
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out`:
  - `g110`, `g111`: FUN_1403ba4c0 and FUN_1403baad0;
  - `g115`: FUN_14040d810, the motion range dispatcher;
  - `g116_disp120.txt`, `g117`, `g118_refs.txt`: the +0x120 writers, with FUN_140390510 and FUN_14039a350;
  - `g119_refs.txt`, `g120`, `g121`: the DAT_142a11400 writers, with FUN_1401cb180.

  Runs: `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\tri-chest0`, `tri-chest1`, `tri-push0`, `tri-push1`.

## What the game does

FUN_1404081c0 searches only when FUN_1403ba4c0 finds Sora fit and DAT_142a11400 bit 14 is clear. Otherwise
FUN_140408520 finds nothing and empties the slot. FUN_1403ba4c0 lets the search run only while all of these hold:

- Sora is not dead (+0x9b8 bit 2).
- Sora was posed (+0x9b8 bit 10, set after every pose).
- +0x120 bit 6 is clear. Only FUN_140390510 and FUN_14039a350, which are world map objects' setters, set it.
- Motion range 34 does not hold (+0x18c bit 27, FUN_14040d810 case 0x22).
- FUN_1403baad0 does not find him stopped. Its terms are:
  - stop requests;
  - a summon appearing, for objects that are not PARTY or WEAPON;
  - the minigame pool's park;
  - a world map scene.
- His class record's flag bit 13 is clear (the record his +0xc names).

## Built

- Motion range 34 is kept with the clip's other windows (`clip_poses.rs`).
- `reaction_command::search_off` sets `Sora::disabled` while Sora is dead or range 34 holds. The search then returns
  nothing and the slot empties.
- The other terms are always clear in the room:
  - he is posed every tick;
  - no world map object;
  - his class is PARTY, as `room_sound` takes it;
  - no minigame pool;
  - no map scene.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` (touched files); `cargo clippy -p main --all-targets --no-deps -D warnings` | PASS |
| `tri-chest0` (before T1253's clear, same log) and `tri-chest1` (this build): `--chest-tour` on `test-room-tt-a9.json` | Same in both. Open (32) is offered at tick 20, taken at 60, and gone at 61 with no hold |
| `tri-push0` / `tri-push1`: story step 196 (BB08's servant), `KH2RW_TOUR_RC_SHAPE=53`, presses every 10 ticks from 400 | Before: Push is taken at 400 and held (mode 8) for one tick, then nothing. After: taken at 400 with no hold, then nothing. Both runs take only that one push and exit 1. T1214's run took 11. The stall is the same in the build without this change, so it does not come from it. Not traced |
| A motion carrying range 34 | NOT RUN. Not looked for in the installed motions |
| Hand play, and a comparison with the installed game | NOT RUN |

## Uncertainty

- [U] The game keeps stop requests on Sora (+0x64c). The room does not, so that term is left out.
- [U] Where DAT_142a11400 bit 14 is set was not found. FUN_1401cb180 clears it at a party limit's end. The bit is left
  out.
- [U] His class record's flag bit 13 is taken as clear.
- The BB08 push run no longer reaches the servant's second push. The cause is outside this change and is not traced.

## Verdict

PASS at run level for the chest. NOT RUN for an enemy command whose capture ends: the push run stalls in both builds.
#208 stays open for the owner's hand check.

## Next

Find why story step 196 stops after the first Push (the servant's shape is not offered again). Find the setter of
DAT_142a11400 bit 14.
