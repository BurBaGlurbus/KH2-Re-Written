# T1218: Phil's training (HE00_MS104A/B) plays through: drops make Olympus' training prizes, and each one Sora takes fills the mission's count

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1218 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1213, T1217 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 14d1a10f |

## Problem

HE00_MS104A (step 243) and HE00_MS104B (step 248) are Phil's two training
sessions. T1211 got past them only by forcing the mission end.

- Each mission's records hold a timer (90 s) and count 0 (first value 0,
  maximum 20 for A and 100 for B; bit 30 is set in the maximum).
- The mission script's trigger 10 clears on 0x7b (the count full,
  FUN_1403fa230) and fails on 0x4a (the timer's end).
- The pots (F_HE030_S, objentry 800, type 23) break, and their death act
  raises 0x4b and scatters prize row 71 (`obj_scatter_prize`). Their
  scripts never touch the count, and nothing filled it.

What fills it, from the exe:

- FUN_1403dc170, the prize drop, ends with FUN_140414700. While a
  `PRIZE_HE` (objentry 0x5f3, placed in he00's `b_4a`; FUN_1404146a0
  keeps it in DAT_142aea3d0) is up, each of the drop row's nine counts
  makes that many `PRIZE_HE` prizes, unscaled.
  - Each prize's group comes from the kind (0x1405d098e: 0, 0, 1, 0, 0,
    1, 1, 1, 1).
  - FUN_1403dc950 gives each one the field prizes' random velocity and
    FUN_140412d40's life of 900 ticks.
  - Templates 0x1405d0458: centre 37.2 for group 0 and 21.7 for group 1.
    Sounds 0x29 and 0x2a, as the Struggle's.
- `PRIZE_HE`'s pickup, PRIZEOBJ vt+0x160 = FUN_140414600, works like the
  other pool prizes: Sora must be free, the prize must have started to
  fall, and its centre must be in reach (FUN_140413540). The prize flies
  into him (FUN_140413650), and FUN_1403fb2b0 adds its group's points
  (0x1405d0478: 10 for group 0, 1 for group 1) to count 0 while the
  mission runs.

## Change

- `struggle_orbs.rs`:
  - `OrbModel::Hercules` (`obj/PRIZE_HE.mdlx`), a pool prize with the two
    templates' centres and life 900.
  - `hercules_spawn` makes FUN_140414700's prizes for a drop row.
  - `note_hercules_prize` / `hercules_prize` record whether the room holds
    a `PRIZE_HE`. They are set where a place is entered (`room_area.rs`)
    or started (`room_launch.rs`).
  - Taken prizes add their points to the mission's defined count 0 while
    it runs. Run log event: `hercules_prizes_taken`.
  - `pool_tick` uses each prize's own template centre.
- `enemy_battle_hits.rs`: each drop also makes the training prizes when
  the room has one (`hercules_prizes` event).
- The prizes are drawn from `obj/PRIZE_HE.mdlx` like the Coliseum's
  (`drive_room.rs`, `room_load.rs`, `drive_fx.rs`).
- `KH2RW_TOUR_PRIZES=1` [Tour aid]: an unattended Sora, who does not walk
  to them, takes each pool prize from wherever it falls.

## Steps

1. Disassembled HE00_MS104A/B's mission scripts and decoded their
   records. Disassembled F_HE030_S's acts. Read he00's sets (`b_4a`,
   `b_4b`, `b_99`, `b_4z`) and the objentry types.
2. With headless Ghidra, cross-referenced FUN_1403fa230, FUN_1403fb2b0 and
   FUN_1403fb330. Found FUN_140414600 in the `PRIZE_HE` vtable. Dumped
   `PRIZE_HE`'s vtables and decompiled FUN_1403dc170, FUN_140414700,
   FUN_1404146a0, FUN_1403dc950 and FUN_140412d40. Read the data at
   0x1405d0458, 0x1405d0478 and 0x1405d098e. Outputs are private.
3. Ran the story steps unattended (step numbers 0-based):

       KH2RW_STORY_STEP=242 KH2RW_TOUR_PRIZES=1 KH2RW_TOUR_DEFEAT=1300:20 KH2RW_TOUR_DEFEAT_MODELS=F_HE030_S,F_HE030_L ... --frames 2400
       KH2RW_STORY_STEP=247 (the same aids) ... --frames 3000

## Evidence

Private run logs, outside the checkout: `kh2-story-flags-out/runs/h242*`
and `h247*`. The decompiles are in `gh/xcount*`, `gh/vtprize`, `gh/dec6`
and `gh/dec7`.

- h242d (before this change): 64 pots break, and the count stays at 0.
- h242e: each pot drops 3 training prizes (`hercules_prizes`). Without
  the pickup aid, Sora stands still and takes none.
- h242g / h242z:
  - Count 0 reaches 20 at tick 1304, and COUNTMAX (0x7b) comes at 1305.
  - HE00_MS104A ends with code 7.
  - Story signal 7 (`he00_ms104a`) moves the story on.
- h247g:
  - Count 0 reaches 100 at tick 1305.
  - HE00_MS104B ends with code 7, bonus "Complete Phil's Training
    (Maniac)".
  - Story signal 7 (`he00_ms104b`) moves the story on.
- h242e logs `hercules_prize_model` loaded, and `hercules_prizes_drawn`
  draws the prizes.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p main --all-targets --locked -- -D warnings` (clean worktree at 14d1a10f with this change and T1217, `gummi_table.rs` borrowed as in T1217) | PASS |
| Story runs h242z and h247g (above) | PASS: both missions end by their own count, with the pickup and defeat aids |
| `cargo test` | NOT RUN (standing rule) |

## Uncertainty

- The prizes' tick function was not decompiled. FUN_140414700's call to
  FUN_1403dc950 shows no fourth argument. The pool prizes' tick
  (FUN_140413240: fall, bounce, fade near the end of life) is assumed.
- FUN_140415840's test, which ends FUN_1403dc170 early, was not read.
  FUN_1403a3b50's check is taken as "a mission runs".
- The aids break every pot at once and take every prize from afar, so
  the training's pace against the timer is not tested.
- Comparing against the installed game is NOT RUN.

## Verdict

PASS for HE00_MS104A and HE00_MS104B in test runs with aids. With T1217,
every Olympus mission T1211 skipped now ends by its own rules. The P11
gate is not advanced.

## Next

The other worlds' gimmick, protect and gauge missions from T1211's list
(Land of Dragons, Disney Castle, Port Royal and on).
