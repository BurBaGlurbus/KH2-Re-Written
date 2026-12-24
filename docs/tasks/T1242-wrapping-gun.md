# T1242: Halloween Town's Wrapping Room (NM10_MS203): the wrapping gun

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1242 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1240, T1239 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 6c9e516c |

## Problem

T1211 skipped NM10_MS203 (story steps 766/767). The mission's trigger 10
adds 1 to count 0 on signal 130 and completes on COUNTMAX (0x7b) of
count 0. Its counts are count 0 (0 to 100) and count 1 (30, warning at
5).

In the game, Sora stands in the wrapping gun (F_NM180, objentry 968,
type 0). Presents (F_NM170_S/M/L/XL, objentries 1060..1063) fall from
the three machines (F_NM160). A gun shot that meets a present in the air
wraps it, and its `finish_present` raises 130 once per present it holds
(10 for one kind). Lock, Shock and Barrel's toys knock the fallen ones
away (`hit_trio`).

The rewrite had none of this:

1. The area's map program fell back. NM10_MS203 jumps with program 63,
   whose sets place the gun, the machines and the toys but no player at
   that entrance. The loader took the next program that had a player, so
   none of the mission's objects were made.
2. The gun is a player object (`YS::NMPLAYER`, ACTION_NMGUN). The
   catalog left type 0 out, its missing collision entry stopped its
   battle start, and the first type-0 set entity became Sora's body.
3. Nothing turned the gun, fired it, or read the shots' direction.
   `effect_dir` (0:54) always gave zero, so the shots hung at the
   muzzle.
4. The shots (ATKP 972..974, team 4) hit only Sora's side.
5. No enemy window struck another actor unless Sora owned its attack, so
   the fallen presents never went away. The machines stop when too many
   presents are out, and the count stalled.

## What the exe does

- 1:330 FUN_14042c180 stores the gun's two camera points (+0xe08,
  +0xe18). 1:333 FUN_14042c250 -> FUN_1404049a0 stores the turn per frame
  and its limit about Y, then X, in degrees times pi/180 (+0xe28..+0xe34).
  The constructor FUN_1404044d0 sets the defaults. F_NM180's OBJ_INIT
  sets (0,-140,130), (0,-70,-70) and 1/60/0/0 degrees.
- ACTION_NMGUN (FUN_140424440) turns the gun by the stick within the
  limit.
- FUN_140403f10 builds the deck: command 0x19b (fire) is greyed while
  count 1 is below 1 (FUN_1403fb640), and 0x19c (reload) shows while
  count 1 warns (+0x18 bit 3, FUN_1403fb870).
- FUN_140404410 runs 0x19b as motion 0xc9 with count 1 down by one
  (FUN_1403fb2b0(-1, 1)), and 0x19c as motion 0xa1 with count 1 back at
  its first value (FUN_1403fb950(1)).
- Motion 0xc9's frame trigger 1 starts the muzzle effect and gives the
  script trigger 0x10 its handle. The shot thread reads the effect's
  place (0:53) and direction (0:54, FUN_14041e380: the effect's matrix on
  (0,0,1,0) from DAT_140623ce0). It then flies the shot 25 a frame along
  minus that direction for 180 frames, or until it hits.
- FUN_1403cf830 (the attack's constructor): an ATKP row of team 0 takes
  its owner's team (+0x4dc, 3 read as 4), and the mask is
  `~(1 << team | 1)`. The toys are team 0 (not a battle type,
  FUN_140411700), so their attacks (ATKP 268, 272, 277) strike the
  presents (team 2), whose OBJ_DAMAGE plays `hit_trio`.

## Change

- `source/main/src/area/loading.rs`: a jump that names its map program
  keeps that program's sets even when they place no player there. Sora
  and the members stand where the first program with a player puts
  them.
- `source/game/enemy/src/sysobj.rs`, `traps/presentation.rs`:
  `Sysobj::cannon`, and traps 1:330 and 1:333.
- `source/game/enemy/src/traps/service.rs`, `env.rs`: `effect_dir`
  answers the effect's +Z, falling back to the element's start
  direction for a handle trigger 0x10 just gave (as `effect_pos` does),
  with w 0. New `Env::motion_effect_direction`.
- `source/main/src/test_room/spell_fx.rs`, `source/game/player/src/magic.rs`:
  `FxLive::dir`, the running effect's +Z.
- `source/main/src/test_room/enemy_script.rs`: a bound element's start
  direction (`bound_direction`) and the effect direction for the
  scripts. `ScriptAttack::hits_enemies`, and `play_motion`, `cannon` and
  `set_yaw` for the gun.
- `source/main/src/test_room/nm_gun.rs` (new):
  - Sora stands hidden in the gun, his own moves held.
  - The stick turns the gun.
  - Decide fires when the last motion has ended, with count 1 down by
    one. With no shots left, Decide reloads.
  - The camera looks from +0xe18 toward +0xe08.
- `source/main/src/test_room/enemy_battle_hits.rs`:
  - The gun's shots strike the other actors as the player's, and a shot
    that strikes is marked hit.
  - Other windows strike the actors whose team the attack's mask holds
    (`attack_mask`, `team_in`).
- `enemy_battle.rs`, `enemy_catalog.rs`, `enemy_combat.rs`,
  `area_enemies.rs`, `room_simulate.rs`, `room_launch.rs`: the gun is a
  room actor with no collision entry, not Sora's body, and holds the
  field's moves. `Brain::team`.
- `drive_room.rs` [tour]: the autoplay's Drive and limit steps wait
  while Sora is in the gun.
- `KH2RW_TOUR_GUN=<from>[,<every>]` [tour aid]: fire every `every` ticks
  and turn toward the nearest present in the air.

## Steps

1. Disassembled NM10_MS203, F_NM180, F_NM170_L and F_NM160, and read the
   string table for the presents' act names.
2. Read the mission's records (`msnall`): count 0 to 100 and count 1
   (30, warning 5).
3. Headless Ghidra:
   - DecompAt of the NMPLAYER functions (`gh/nmp`, `nmp2`, `nmp3`) and
     of FUN_14041e380 / FUN_14041e2c0 (`gh/fxdir`).
   - DecompAt of FUN_1403cf830 and FUN_1403d2390 (`gh/cf830`).
   - Disassembled FUN_140404410 for its count arguments.
4. Ran story step 766 (combat tour) with the steps above.

## Evidence

Private, outside the checkout: `kh2-story-flags-out/runs/n766c` to
`n766o`, and the `gh/` folders named above.

- n766c (before): no gun actor. Counts stayed `[0,30,0]`.
- n766g: the shots fly 25 a frame from the muzzle. The first present is
  wrapped.
- n766l: count 0 stalled at 32 from tick 3080, with 18 fallen presents
  lying on the floor and the machines idle.
- n766n (the team rule): the presents played `hit_trio` 81 times, 86
  presents appeared, and count 0 reached 38 by tick 9000.
- n766o (26000 frames, `KH2RW_TOUR_GUN=200,10`):
  - Count 0 reached 100 and COUNTMAX completed the mission (code 7) at
    17272. The gun reloaded 27 times.
  - Story signal 7 for nm10_ms203 at 18272 (after the 1000-tick boss
    overlay, as in T1240) took the field jump to 14/8 with event 212.
    The unattended run stops at the hand-over, as designed.

## Checks

- `cargo clippy -p enemy -p player -p main --all-targets --locked -- -D
  warnings` in a clean worktree of 6c9e516c plus this change: PASS.
- `rustfmt --check` on the changed files: PASS (one older line in
  `room_launch.rs`, outside this change, is not rustfmt's shape).
- `cargo test`: NOT RUN.

## Uncertainty

- [I] The deck's two rows are not drawn. Decide fires, and reloads only
  when no shots are left. The game also offers reload from 5 shots
  down.
- [I] The turn limit is taken about the set's heading. The stick's
  share is the stick's own x, not the camera-turned request the exe
  reads. The turn about X is 0 for F_NM180 and is not modelled.
- [I] The camera reads the two points as eye (+0xe18) and target
  (+0xe08). The camera class that reads them was not traced.
- [I] The window strikes between actors go through Sora's hit path with
  the owner's ENMP numbers, as the windows Sora owns already do. This
  is new for every fight. An actor whose team its attack's mask holds
  can now be struck by another actor's window: team 0 objects with
  windows, and team 1 or 4 actors under team-2 windows. Only the
  Wrapping Room was run.
- The present kinds' wrap counts and the machines' limit were not read
  out one by one. The mission's own count is what was checked.

## Verdict

PASS for the test run. P11 is not advanced. Play by a person NOT RUN.

## Next

Report Halloween Town, then TT10_WORK_TIMBER, TT12_WORK_BOX and the
hb21 rock.
