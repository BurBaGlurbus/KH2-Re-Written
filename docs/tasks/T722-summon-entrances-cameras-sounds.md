# T722 — Summons: their entrance and limit cameras, voices and sounds, the call, the carried summon

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba (through the project coordinator): "all of the summons work perfectly ... all the
camera movement animations and attacks all 1:1", sounds and controls included; summon code only (a limits thread
ran beside this one, T721). Gate: none advanced. Prerequisites: the summons (T204, T207), the object-script
engine, the room's camera events (T602, the big chest's), the objects' sounds (T592), T721's limit cameras.
Build identity: branch `wt/summons-1to1` in a private clone, from local `main` at `8763766c`, local `main` at
`c60caaf5` merged in. Source: the selected Steam KH2FM build, validated by each run; the install was only read.

Evidence, private and outside the checkout: decompiles, reference lists and data dumps in the research folder
`summons-20261114` (`out\d1`..`d16`, `r1`..`r7`, `f1`..`f4`, `dd1`); the summon scripts' listings in
`rc-enemies-20261107\lst` (P_EX350 Chicken Little, P_AL010 Genie, N_HB040_BTL Stitch, P_EX330 Peter Pan, P_EX340
Tinker Bell, P_EX360 the fireworks); the dumped archives and `evtp` in `%USERPROFILE%\kh2-summon-out\dump`;
unattended `--summon-tour` runs with captures and logs in `%USERPROFILE%\kh2-summon-out\` (`base` before the
change, `r1`..`r9`, `final`, `final2`).

## What the audit found

The baseline tour (`base`) ran the four summons and their limits, and read against the executable it lacked:

1. **The cameras.** Every summon's script starts camera events of its own archive with `obj_camera_start`
   (1:157): "00" in its `appear` act, Chicken Little's "90" and Stitch's "10" as their limits start, Tinker
   Bell's "20" when she revives Sora. The room timed them inside the script and drew nothing, so every entrance
   played under the field camera.
2. **The end of the entrance.** The room ended the `appear` state when the summon's act changed; Genie's act
   never did, so Sora stayed held until the tour's next command.
3. **Voices and sounds.** `obj_voice`, `obj_play_se` and the summons' motion sounds (frame trigger 8) were
   logged and never played; the summons' sound and voice banks were not loaded.
4. **The dark scene.** The `appear` acts make a black light (`light_create`, flag 1, colour 0) after setting
   object flag 13 on the summon and on Sora; the summon's lights never reached the room's tint.
5. **The call.** Sora's call effect, the enemies' stop from the call until the summon is out, and the summon
   level of the save were missing.
6. **The carried summon.** A summon carried on Sora (`obj_attach` at code 0x4002) stood with its own heading,
   so its entrance motion, which carries the model as far as 3400 units from its object without a root curve,
   played somewhere the event's camera did not look.
7. **Tinker Bell.** Peter Pan's `appear` makes her (`sysobj_appear`); made objects had no motions and no model.
8. **Peter Pan's limit never ended** (a regression since T207): Sora flew on in a straight line for the rest of
   the summon's time.

## What the executable does

- `obj_camera_start` (1:157 / 1:219 `FUN_14042e070`; 1:164 `FUN_14042e0d0`) calls `FUN_1403db2f0(object, name,
  base)`: the type-22 entry `name` of the object's archive becomes a camera event of kind 0xb
  (`FUN_1403abdc0`) and the current event (`FUN_1403ad2d0`). With a base object `FUN_1403ad270` sets the
  event's base (`FUN_140406bc0`): state 3 for camera type 2 (the script's byte +9), else state 2.
  `FUN_140406a90`: state 3 copies the object's matrix (+0x40) and state 7 then follows its place; state 2 copies
  its +0x808 matrix once and stops. +0x808 is written by `FUN_1403ccb90`: the matrix less the motion's root
  (`FUN_1403c7b20`), the frame the object's own bones are drawn from (`FUN_1403b50f0`).
- Kind 0xb's record in 03system `evtp` (`FUN_1403ead50`) is `0b 00 6c 00`, time 0: no fade, and flag bits 2
  and 3 set, so the event's start neither hides the HUD nor stops object groups 0 and 1.
- `FUN_1403de610`, the summon's task: after `appear` is started it sets the state to 1, hides HUD layers 7..10
  (`FUN_14017b440`) and waits while an event is current (`FUN_1403ac220`). `FUN_1403cac50` runs the act's
  first routine at once (`FUN_1403cad00` -> `FUN_1403e2000`), which is where the script starts the camera.
  Layers 1 and 2 are the command menu (`FUN_14015d0c0`), 3..6 the gauges (`FUN_14016c680`); 7..10 belong to the
  module that makes `dk::COUNTER` and the timers (0x14017b500, 0x14017b660): the mission and limit widgets.
- `FUN_140405440` (execute 0x48): `FUN_1402c6b30(FUN_1403f6590(), 0x13, 0, 1, .., Sora)` starts element 0x13 of
  the system container on Sora and keeps it at +0xe08; `FUN_1403de610` ends it at once before `appear`
  (`FUN_1402be8a0`) or lets it run out (`FUN_1402be8f0`).
- `FUN_1403de460`: `FUN_1403b4320(2, 0xfff7ffdc)` gives every object outside groups 0, 1, 5 and 19 stop
  request 2 until the task's destructor (`FUN_1403de9b0` -> `FUN_1403b42d0(2)`); `FUN_1403baad0` also stops
  every object that is neither of the PARTY nor of the WEAPON class while the state is 1. `FUN_140400a30`
  fades the party out over 15 frames (`DAT_1405c9ef8`).
- The gauge: `FUN_1403c2740(gauge, 3, DAT_1409acdd6)`; `DAT_1409acdd6` is the save's byte +0x3526.
- A summon's sheet (`FUN_1403c2db0` -> `FUN_1403c02e0`): a character outside the party table (the summons are
  200..204) gets a sheet built by `FUN_1403c1d90` from Sora's record (`FUN_1403a14e0(.., 1)`) with Sora's
  level row (`FUN_1403ed2e0` falls back to row 1): a summon strikes with Sora's own numbers.
- `obj_attach` (1:18 `FUN_14042c550` -> `FUN_1403d9fe0`): bone code 0x4002 is the holder's +0x808 matrix
  (`FUN_1403b50f0`); the fifth and sixth arguments are a routine and an object kept at +0x6b0 / +0x6b8 / +0x6c0.
  `FUN_1403da250` (detach) puts the object back in the mode it was caught in and runs that routine at once.
  The head of every class's pre-update (`FUN_1403b4980`) lets go an object attached with flag bit 0 unless its
  holder is there and the holder's motion has range 13 (+0x18c bit 15). Sora's captured motions 253, 255 and
  256 of Peter Pan's set carry range 13: Peter Pan rides them, and is let go when Sora's own motion returns.
- `friend_start_limit`'s common part (`FUN_1401cd1f0`) lets an attached friend go; the default end-limit
  (`FUN_1401cc310`) is empty.
- `obj_set_flag(object, 13)` sets +0x120 bit 13 (`FUN_14042f350`). The lights' tint (`FUN_1403f7040` ->
  `FUN_1401626f0`) scales the scene's light, fog and light list.

## What the rewrite does

- `test_room/object_camera.rs`: an object's camera event as the script starts it, on `boss::Overlay`; a type-2
  event follows its base, another is based once. `enemy::traps::service` hands the event's name on;
  `ScriptBrain::cameras`; `summon::start_cameras`, `summon::camera_view` (taken by `camera_control`),
  `summon::camera_running` (part of `current_event::is_current`).
- The `appear` state lasts while a camera event is current; no command of Sora's is taken during it.
- `summon::play_sounds`: script sounds at their place, voices through the room's voice players with the
  summon's voice bank (`enemy_assets::want` at the call, for the summon and Tinker Bell), motion sounds through
  slots of their own (`motion_sound::Owner::Summon`, of the PARTY class).
- The summon's lights are part of the scene tint (`boss::requests`), and `boss::map_tint` leaves out Sora and
  the summon while the script holds flag 13 on them (`summon::keeps_colour`).
- The call: element 0x13 of the system container on Sora, ended or let run out as above;
  `summon::stops_enemies` pauses the gallery's actors and the room's enemy from the call until the summon is
  out; the gauge takes the save's summon level.
- `Object::detach` runs the attach's routine; `obj_detach` and `friend_start_limit` queue it;
  `Object::hold_or_let_go` is the attach test of the pre-update for the friends' objects, with the range-13
  windows of the captured motions handed over by the host (`World::capture_holds`, read from the summon's
  motion set). A friend carried on Sora's own frame takes his heading.
- `Sysobj::to_ground_mode` and the jump entry leave the limits' flight and hover modes, as every mode change
  runs the old mode's exit.
- Objects a summon's script makes whose entry is a friend's get motions (`Spawner`) and are posed and drawn
  beside the summon (`summon::pose_made`; the drawing takes a list of models).
- When the limit ends Sora leaves a captured motion he was left in.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | NOT RUN (project rule: no suite runs; no unit test covers this change) |
| Unattended `--summon-tour`, development build, arena (`final2`, the merged tree) | exit 0, no faults: 4 summons, 6 camera events started and ended (four "00", "90", "10"), 4 entrances ended with their cameras, 39 voice lines taken, 9 script and motion sounds, 4 limits started and ended, Tinker Bell made and drawn, all 4 summons left (Peter Pan by time) |
| Traced runs `r8` / `r9`: the drawn model against the event camera's target | Stitch's entrance: model at (-89, 35, 456) from the base, target (-103, 40, 431); Peter Pan's last shot: (-12, 142, 160) against (-24, 149, 81); before the heading change the two stood at opposite points |
| Release build, the launcher, a real map, a controller in hand | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] A state-2 base is drawn a half turn from the frame a type-2 base gives the scene yaw, as T721 fitted the
  limits' cameras to footage of the game. The summon and the camera share Sora's +0x808 frame, so their places
  agree whichever way that is; which side of Sora the entrance plays on rests on T721's fit.
- [I] The reader of +0x120 bit 13 in the renderer was not found (two operand searches); it is taken as "keeps
  its colour under the scene tint" from the scripts, which set it on the two objects the entrance shows just
  before the black light and nowhere else. Tinker Bell keeps her colour with the summon.
- [I] `Object::hold_or_let_go` runs for the friends' objects only; other objects' flag-1 attachments are as
  before. Sora's stand-in keeps a captured motion until it runs out after `obj_jump_direct`, so Peter Pan's
  limit ends up to a second after the script's end (the executable starts Sora's jump motion at once).
- [I] The mode an object goes back to when let go (+0x6a8: 5 for a flying one) is the ground mode.
- [Open] HUD layers 7..10 (the mission and limit widgets) are not hidden during `appear`. The party vanishes at
  the call instead of fading over 15 frames. `camera_reset` (1:295, Stitch) and `obj_show_picture` (1:285,
  Peter Pan's limit) are reported, not carried out. The made objects' own motion sounds are not scanned.
- [Open] A summon struck by an enemy should drain the summon gauge (`FUN_1403ddb50`); summons take no hits in
  the room.
- Seen in the tour and not looked into (not summon code): a reaction command taken stays on the menu after its
  offer has gone ("Rave" through Stitch's entrance).
- No comparison against the installed game's frames, timings or sound; no owner playtest.

## Verdict

PARTIAL. The four summons' entrances play their own camera cuts with the scene darkened around Sora and the
summon, the summons speak and sound, the enemies stand still from the call until the summon is out, Tinker Bell
flies in Peter Pan's entrance, a carried summon stands in Sora's frame, and every summon's limit ends. What is
listed under Uncertainty remains, and nothing was compared with the installed game.

## Next task

A side-by-side of each entrance and limit with the installed game (which side of Sora the cameras stand on
first), then the HUD layers, `obj_show_picture`, `camera_reset` and the gauge drain.
