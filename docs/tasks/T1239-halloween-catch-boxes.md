# T1239: Halloween Town's "catch Lock, Shock and Barrel" plays through

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1239 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1238, T299 (fighters share one object list) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 4dba24fe |

## Problem

T1211 skipped NM10_MS201 (story step 759). The mission's trigger 10
clears on signal 82. In the game, Sora knocks a kid (N_NM050/060/070_BTL)
dizzy, then uses "Capture" (reaction command 371) on one of the three
F_NM170_CATCH boxes. The box hops at the kid, and its hit (ATKP 877)
boxes it. The boxes share a count in teamwork block 31. With all three
kids boxed, a box raises 82.

The rewrite had four faults on that path:

1. When Capture struck the box, its OBJ_DAMAGE faulted. It faces along
   the blow (1:79 on the damage record's +0x00), and the record had no
   direction words.
2. `obj_blow` (1:129, FUN_1403d3e50) took the vector as the velocity.
   The exe takes the x/z heading normalised, times the vector's w (80),
   and the y with its sign turned. So the box barely moved.
3. FUN_1403ba9a0 (1:60, and the gate before an act's first run) reads
   the physics mode's +0xc bit 0. The blow's mode (0x1c1) has it.
   `air_blocked` left the blow out, so the box's wait for landing
   passed at once. Its landing motion replaced motion 181, which holds
   the hit window, before the hop began.
4. A window Sora owns that reaches another fighter ran the carrier's
   OBJ_ATTACK with Sora's object as the victim. The box's trigger 15
   asks the victim's entry (1:222 = 127/128/129), so it never caught a
   kid.

## Change

- `source/game/enemy/src/world.rs`: the damage record's +0x00..+0x0f
  read the blow's direction, in the script's frame, w 0.
- `source/game/enemy/src/traps/state.rs`: `obj_blow` builds the
  velocity as FUN_1403d3e50 does.
- `source/game/enemy/src/sysobj/air.rs`: `air_blocked` includes the blow.
- `source/main/src/test_room/enemy_battle_hits.rs`,
  `enemy_script.rs`: a carried window that reaches a fighter runs the
  carrier's OBJ_ATTACK with the struck fighter's object, its objects
  lent into the carrier's list for the call (as in a tick). An actor
  without a script world still gets Sora's object, as before.
- `source/main/src/test_room/enemy_battle_tour.rs` [tour setup]:
  - `KH2RW_TOUR_KEEP_AIM=<models>:<act>[:<acts>]`. While an actor of
    those models is in `<act>` (the trio's `faint`), Sora stands behind
    the nearest actor of the `KH2RW_TOUR_KEEP_CYCLE` model, facing that
    actor. Otherwise he keeps near the nearest actor of those models
    that is not in the other acts (`catch`).

## Steps

1. Disassembled F_NM170_CATCH and N_NM050_BTL. Decompiled
   FUN_1403ce740, FUN_1403d3e50, FUN_1403ba9a0 and FUN_14042efc0
   (plain headless Ghidra).
2. Read the box's attack window with `motion_triggers` (slot 181: range
   10, ATKP 877, group 2). Read ATKP 877 (team 1, power 0) and the box's
   collision file.
3. Ran story step 759 (combat tour) after each fix: n759b through n759m.

## Evidence

Private, outside the checkout: `kh2-story-flags-out/runs/n759a` to
`n759m`, `kh2-story-flags-out/gh/decce740`, `dec3e50`, `decba9a0`,
`decefc0`.

- n759b (before): Capture taken at 900. At 922 the box's script faulted
  at word 803.
- n759e (blow fixed): the box hops along Sora's swing.
- n759h: the box played motion 182 straight after 181 and had no
  window.
- n759i (air fix): windows `(877, 2)` were open. The carrier's
  OBJ_ATTACK ran 6 times with Sora as the victim.
- n759j (victim fix): `catch` ran on boxes and kids. Kids that were not
  dizzy escaped. This matches the box's timer:
  - The timer is 0 unless block 31 marks the kid.
  - It is 5400, 9000 or 600000 by the count of kids boxed so far.
- n759m: the trio fainted at 749, 3222 and 4320, and each was boxed.
  At 4396 signal 82 cleared the mission (mission end code 7, bonus
  "Defeat Lock, Shock & Barrel"). At 4538, story signal 7 for
  nm10_ms201 took the field jump to 14/8.
  - Tour settings: `KH2RW_TOUR_DAMAGE=400`, `KH2RW_TOUR_KEEP=90`,
    `KH2RW_TOUR_KEEP_CYCLE=F_NM170_CATCH:300` and
    `KH2RW_TOUR_KEEP_AIM=N_NM050_BTL,N_NM060_BTL,N_NM070_BTL:faint:catch`.
- The final dragon ride (EH_G_EX290's ATKP 1626 into the dragon) uses
  the same carried path: see Checks.

## Checks

- `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings` in a
  clean worktree of 4dba24fe plus this change: PASS.
- `rustfmt --check` on the changed files: PASS.
- Dragon ride, 8000 frames, before (KH2RW39) and after (KH2RW45), in
  `kh2-issues-out/ride-920/r1239-base` and `r1239-new`: PASS.
  - Both runs closed at about tick 5400.
  - The dragon took the same kinds of carried hits in both (ATKP 1626,
    1627, 1633).
  - After the change, every carrier hit names its struck object (167 of
    167).
  - A carrier that reaches the dragon now ends one tick later (actors
    3, 6 and 4 reaped at 456, 469 and 536). This is EH_G_EX290's
    `obj_cmp` with the boss reference. Before, they ended 45 to 100
    ticks later by another path.
  - Carriers that reach other gauge enemies go on, as the script's
    compare says.
- `cargo test`: NOT RUN.

## Uncertainty

- Magnet's ground hold (mode 0xe, +0xc 0x311) also has bit 0, so
  FUN_1403ba9a0 is true there too. It is left out of `air_blocked`
  until a Magnet run checks it.
- `obj_blow` was found only in F_NM170_CATCH among the disassembled
  scripts. Other callers would change with it.
- The blow's landing still plays motion 17, as the damage blow's does.
  Whether mode 4 picks that motion for a script's blow was not traced.
  The box sets its own motion after landing anyway.
- The struck kid's attach to the box (1:18) and its following were not
  checked frame by frame.
- The tour raised Sora's damage four times. At plain damage, one kid
  fainted in 5000 frames.

## Verdict

PASS for the test run. P11 is not advanced.

## Next

Halloween Town: NM00_MS202 (step 762), NM10_MS203 (steps 766/767).
