# T1288: the wrapping gun's effects, model parts and stick turn (#195)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #195 (Wrapping Room gun, YS::NMPLAYER), follows T1281. |
| **Owner** | issues pass 2026-12-14. |
| **Prerequisites** | T1242 (gun built), T1281 (reload command). |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02). Local `main` at `da05bdee` plus this change. |

## What changed

- `source/game/enemy` (`Sysobj::hidden_parts`, `show_part`, `part_hidden`;
  traps 1:108 / 1:109): `obj_show_part` / `obj_hide_part` now act on the
  part they are given. The trap passes its second argument in EDX through
  FUN_1403cd810 / FUN_1403cc9b0 and FUN_1401a8a90 / FUN_1401a7cf0 to the
  model's slots +0x70 / +0x78; for a skinned model (kn::ModelSKL) those are
  FUN_1401c2a30 / FUN_1401c26a0, which set or clear the draw flags of every
  mesh group whose part (`word >> 6 & 0x1f`) matches, or of all groups for
  -1. The old code hid the whole model for any part (the earlier note said
  the routines drop the part; the disassembly shows it forwarded).
- `source/main/src/test_room/enemy_gallery.rs`: a script actor's mesh part
  whose group is hidden is not drawn. A whole-model hide is now every part
  hidden (`hidden_parts == u32::MAX`).
- `source/main/src/test_room/nm_gun.rs`, as FUN_140403f10 does each frame:
  - while a mission runs with no shots left, effect 0xd of the gun's own
    list runs bound to it (+0xe40) and the loaded one ends; otherwise 0xc
    (+0xe38) runs and the empty one ends (FUN_1403b6670(gun, id, 1, 0),
    FUN_1402be8f0);
  - part 1 shows and part 2 hides when empty, the other way round when
    loaded.
- `nm_gun.rs`, the stick turn (FUN_140424440 with FUN_1403a8fa0's default
  branch and FUN_1403a7fb0): the request is the stick turned onto the
  camera's ground plane and made unit length, so any tilt turns at the full
  rate (+0xe28 = 3 degrees a frame, DAT_140717480 = 1.0), and its world X is
  what turns the gun: with the camera behind the gun, a push ahead also
  turns it once it faces off centre. Before, the stick's own x times its
  tilt was used.
- `enemy_script.rs`: `ScriptBrain::start_effect` / `end_effect` /
  `show_part` let a player class act on its object as the exe's class
  does; the start and end go out with the brain's next events.

## Settled, nothing to build

- The turn about X: the class's constructor (FUN_1404044d0) gives +0xe30 =
  1 degree a frame and +0xe34 = 15 degrees, and the script keeps them, but
  the action reads the request's +0x14, which FUN_1403a7fb0 always sets to
  0. The init (FUN_140403e80) zeroes the turn, so the gun never tilts.

## Found, not built

- The deck: the init (FUN_140403e80) calls FUN_1403db140(gun, 10), which
  hangs the gun archive's own `comd` image and sequence (BAR types 0x18 /
  0x19) on the command menu in mode 10 (FUN_1403b2a90). Mode 10's drawing
  was not traced, so the row is still not drawn.
- The camera class that reads +0xe08 / +0xe18 was not found; the NMPLAYER
  class's slots and ACTION_NMGUN's slots set no camera.

## Evidence

- Private: decompiles and disassembly of FUN_140403f10, FUN_140404410,
  FUN_1404044d0, FUN_140424440, FUN_140403e80, FUN_1403a8fa0,
  FUN_1403a7fb0, FUN_1403b6670, FUN_1403cd810, FUN_1403cc9b0,
  FUN_1401a7cf0, FUN_1401a8a90, FUN_1401c2a30, FUN_1401c26a0,
  FUN_14042fd10 / FUN_14042fd40, FUN_1403db140, FUN_1403b2a90, the
  YS::PLAYER<NMPLAYER> and ACTION_NMGUN vtables, in the pass research
  folder `issues-pass-20261214` (outside the checkout).
- Run (private, `kh2-issues-out/pass-20261214/runs/gun1`): story step 839
  (NM10_MS203), `KH2RW_TOUR_GUN=200,10`, 2500 frames.

## Checks

- rustfmt --check on the touched files: PASS.
- cargo check -p main --locked; cargo build --release -p main --locked:
  PASS.
- cargo clippy -p enemy --no-deps -D warnings: PASS. cargo clippy -p main:
  fails only on the two lints in other sessions' uncommitted files
  (room_simulate.rs, world_map/made.rs), as in T1280/T1281; none in the
  files touched here.
- Tests: none cover this; the run is the check.
- Run gun1: the gun's effect 0xc starts at tick 35 as the gun comes on; the
  reload is offered at 5 shots (921, 1681) and taken (922, 1682), 54 shots
  fired, CLEAR_GIMMICK sent, as T1281's run. Captures at 405 and 1010 show
  the gun's blue dome (part 2) with its glow, where the build before showed
  the red dome (part 1). The empty state (0xd, part 1) was not reached: the
  tour reloads at 5 shots.

## Uncertainty / left

- The second mesh list of a skinned model (its part in the low 5 bits) is
  not modelled; the rewrite's parts carry only the first list's number.
- The stick turn's sign for a push ahead follows the rewrite's camera frame
  (scene yaw = engine yaw negated, screen right = engine +X); not compared
  with the installed game by hand.
- The deck row's drawing and the camera class (above). Hand play not done.

## Verdict

PASS at build and unattended-run level for the loaded state, the part
switch and the effect start; the empty state and the stick turn's feel NOT
RUN. #195 stays open.

## Next

#195: mode 10's deck drawing, the camera class, hand play.
