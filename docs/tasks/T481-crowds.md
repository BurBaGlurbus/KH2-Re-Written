# T481 — Crowds: the M_EX660 and M_EX760 sprite crowds (#186, part)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba through the project coordinator (issue #186). Gate: field
objects and battle presentation (P19/P24 work); no gameplay gate moves. Build: local `main` plus this
change, built in a private export of HEAD. Source: the selected Steam KH2FM build 15194255, validated at
each run; the install was only read. Plain Ghidra 12.1.4, headless, read-only project copy.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-cmk\` (`crowd-spec.md`, decompiles
`out\vt1`, `out\d1`..`out\d4`, spawn scan `scan.txt`, runs `run-hb17*`, `run-mu07*`).

## What the executable does

- Objentry type 0x16 objects go to FUN_1404129d0, which picks the class by sub type: 2 is
  YS::CROWD_M_EX660 (FUN_140425990; M_EX660_CROWD, M_EX800_CROWD), 3 YS::CROWD_M_EX760 (FUN_140427570),
  10/11/14 YS::CROWD_EVENT, 15 YS::CROWD_N_MU060; the other sub types are prizes.
- A crowd's members are not objects: every spawn adds records to the one sprite pool (YS::MASSOBJ,
  FUN_1404128d0) of its objentry (FUN_14041f7c0), 1500 records for M_EX660 and 2000 for M_EX760. Each
  frame every record runs its callback and the pool hands its point (position, sprite group, alpha,
  frame byte) to the program 203 draw (FUN_140412450 → FUN_1404d7ed0) of the PAX in the crowd's own
  `.mdlx`, as the prizes and Trinity Limit's shots are drawn.
- M_EX660: a 7 × 7 grid 1000 wide round the spawn, each cell jittered, dropped to the floor
  (FUN_1403f3dd0, mask 4) and lifted 364 to 464; eight sway phases (x and z ±sin²/cos² · 100, y sin · 50,
  6° a frame); a member under 300 in front of the camera is hidden; under 1200 from Sora it rises by half
  the shortfall.
- M_EX760: 30 cells of a 1000 × 1000 grid (5 × 5 used) per spawn, each dropped to the floor and kept
  on the spawn's floor (within 10); three cells take the rare kind (M_EX770_RAW, sprite group 1). The
  crowd tick marks groups within 1800 of Sora (and the nearest one); in those, a member farther than 700
  from Sora hides while it is nearer the camera than Sora.
- Spawn scan of every area: hb17 (26 × M_EX760, battle programs 25/66/85), he09 (M_EX660 and
  M_EX760), mu07 (84 × M_EX660), lk13 (M_EX660), dc00 (M_EX800_E_CROWD).

## What changed

- `enemy::crowd`: the placement, the sway, the visibility rules and the group reach, unit-tested.
- `crate::crowds` and area loading: a crowd's members are placed on the area's loading thread, so a
  crowd costs the field no frame on arrival; `test_room/crowd.rs` steps them each tick and
  `drive_fx` draws them with the crowd's own sprites. `--crowd-tour <dir>`.

## Not built

A near member turning into a real enemy (FUN_14041eb30, FUN_1404270b0; the area's own enemies are off
by default), the 1000-Heartless count (FUN_140427d30), members struck by kind-0x44 attacks
(FUN_140427220), M_EX760's chase and scatter states, M_EX660's charge (argument 2 = 100), CROWD_EVENT,
CROWD_N_MU060.

## Checks

`cargo test -p enemy crowd` PASS (6 tests); release build PASS. `--crowd-tour` in hb17 (battle program 85):
648 members in 26 groups, the horde drawn round Sora; mu07 (program 73): 1470 members. Cost per frame:
update 4 to 11 us, draw 0.16 to 0.22 ms on average (0.53 ms at most); placement 0.5 to 2 ms on the loading
thread, so the crowd adds no frame on arrival.

## Verdict

PARTIAL: placement, sway, visibility and the draw; the items under "Not built" remain.
