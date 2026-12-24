# T1215: Beast's Castle BB12_GIMMICK plays through: the servants walk the room, light the three lamps, and a tour aid lifts them up the last steps

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1215 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1213, T1214 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 9d7245a3 |

## Problem

Story step 205 (bb12, programs 22) runs BB12_GIMMICK. It is an
`ms_gimmick` script that ends when an object raises signal 130. T1211's
sweep only got past it by forcing the mission end.

The room's objects (objentry names from OpenKH's dictionary):

- N_BB050_BTL, Cogsworth (31, type 9), stands at the crank (F_BB110).
  His script keeps the mission gauge. It drains 1/60 a frame unless
  Sora's motion is a capture (`motion_is_capture`, 1:101). At zero he
  plays `mission_lose`; Mrs. Potts walks back and Restore (236) brings
  him round.
- N_BB060_BTL, Lumière (32), walks a 34-node path. Lamp serials 112,
  113 and 114 map to stop nodes 9, 22 and 32.
- N_BB070_BTL, Mrs. Potts (33), follows Sora (`move_selector`,
  `move_jump`, `idle_wait_sora`) and returns along her own path when
  the gauge runs out.
- F_BB100, the three lamps (676). Sprinkle (237) and Light (235) light
  one when both servants stand at it (`mission_point`). The third lamp
  raises 130.
- F_BB120, breakable boxes (726) with solid meshes, across the way to
  lamp 2.

Several faults stopped the mission:

1. `area_world` / `area_area` (1:23, 1:24) answered a fixed world 2 and
   area 0. Cogsworth's start thread waits for area 12 before it fills the
   gauge and names the crank.
2. The tour aid from T1214 took a single command. Here the commands
   change by stage, and a shape whose group is off was still chosen.
3. Sprinkle's trigger on the lamp looks for Mrs. Potts and Lumière with
   `obj_search_by_entry`. The other actors' objects were not visible to
   the lamp's script while the command ran.
4. Type-9 objects had no map body, so the servants did not walk on the
   room's floors.
5. The heading turn skipped frames under a motion's no-control range.
   FUN_1403b4780 turns +0x68c toward +0x7a8 every frame, gated only by
   +0x9b8 bit 3, so the servants landed facing away from their path.
6. A jump ignored the move request. FUN_1403cb100 → FUN_1403b7ad0
   steers the air velocity by the +0x10 / +0x1c request each frame.
   Mrs. Potts' hop is a jump of speed 1 steered that way.
7. The way to lamp 3 climbs two sheer 130-unit steps (floor 300, 430,
   560; collision group 0, wall attribute 0x1f2, no hidden ramp in any
   group). The servants hop 42 units: `method_obj_jump` (1:55,
   FUN_14042cc80 → FUN_1403cbb00) sets an apex of `v.y` = 42
   (FUN_1403b73f0, time to apex √(2h/g)). Their 90-radius map body
   cannot ride over the edge, so they stop at the foot of each step.

## Change

- `HostFacts.place`: the room's world and area, from the area resource.
  `area_world` and `area_number` answer it (`enemy_battle.rs`,
  `summon.rs`, `enemy_script.rs`).
- `KH2RW_TOUR_RC_SHAPE=<command>[,<command>...]` [Tour aid]: Sora is
  stood in the shape of the first listed command whose actor offers it
  now (`reaction_offered`, so its group is on). A held command the
  script did not let go of is released once Sora stands free.
- A shape command's trigger 11 runs with the other battle actors' objects
  lent to the target's script world, so `obj_search_by_entry` finds them.
- `map_body` takes objentry type 9 with class 0 (FUN_140406940 clears the
  class bits of +0x740).
- `end_tick` turns toward the wished heading under no-control ranges too
  (`frame.rs`). This changes every enemy and is cited to FUN_1403b4780.
- `update_jump` steers the air velocity by the move request
  (`air.rs`).
- Tour aids [Test]:
  - `KH2RW_TOUR_DEFEAT_MODELS=<model>,..`: `KH2RW_TOUR_DEFEAT` also
    downs objects of these models (F_BB120, the boxes a player strikes).
  - `KH2RW_TOUR_UNSTICK=<ticks>`: a walker in `move_pass` / `move_path`
    that has not come 60 units nearer its path's next node in that many
    ticks is stood on the node. Mrs. Potts in `move_jump` more than 100
    below Sora is stood by him. Progress is counted by the climb left
    when the goal is higher than a hop. Run log event: `tour_unstick`.
  - `KH2RW_FIELD_GIMMICKS_EVERY=<frames>` sets the gimmick trace's
    interval.

## Steps

1. Disassembled N_BB050_BTL, N_BB060_BTL, N_BB070_BTL, F_BB100,
   F_BB110 and F_BB120, and listed their acts and triggers.
2. Decompiled FUN_14042cc80, FUN_1403cbb00, FUN_1403cbd30, FUN_1403b73f0
   and FUN_1403cb360 (the jump), plus FUN_1403b4780 (the turn), with
   headless Ghidra. Outputs are private.
3. Probed the room's collision with temporary debug rays (since removed).
   - Floor grid around x 1000..2650, z -950..1000.
   - Every mesh, hidden ones included, under and across the steps.
4. Ran story step 204 (0-based; census line 205) unattended:

       KH2RW_STORY_STEP=204 KH2RW_TOUR_UNSTICK=60 KH2RW_TOUR_DEFEAT=200:600 \
       KH2RW_TOUR_DEFEAT_MODELS=F_BB120 KH2RW_TOUR_RC_SHAPE=143,237,235,146,147,236 \
       KH2RW_RC_PRESS=400,410,...,9000 KH2RW.exe room <install> <manifest> story-tt05-img.json --frames 2600 --autoplay <dir>

## Evidence

Private run logs, outside the checkout: `kh2-story-flags-out/runs/g204*`.
The decompiles are in `gh/dec3/`. The script listings are
`dis1_N_BB0[567]0_BTL.txt` and `dis1_F_BB1[012]0.txt`.

- g204zj, the final build:
  - Lamps 1 and 2 are lit with both servants at them.
  - The aid lifts Lumière at ticks 2002 and 2063 (nodes 27 and 28) and
    Mrs. Potts at 2151.
  - At tick 2339 lamp 3 raises CLEAR_GIMMICK (130, argument 114), and
    BB12_GIMMICK ends with code 7.
- g204zb to g204zd: without a working lift, the gauge ran out (tick
  about 2297). Mrs. Potts went back to Cogsworth and Restore refilled
  the gauge, then the next try stopped at the same step.
- g204zc: the collision probes. They found sheer steps at z ≈ 450 and
  z ≈ 160, in group 0 only.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024` on the changed files | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` (clean worktree at 9d7245a3 with this change; HEAD alone does not build, because commit 50a77a1e needs another thread's uncommitted `gummi_table.rs`, which was copied in for the check only) | PASS |
| Story step run g204zj (above) | PASS: BB12_GIMMICK ends by its own signal, with the unstick aid |
| `cargo test` | NOT RUN (standing rule: only the tests covering a change; none covers these paths) |

## Uncertainty

- How the servants get up the two 130-unit steps in the game is not
  known. Under the ported rules (42-unit hop, sphere body, the same
  collision) they cannot. The lift is a test aid, not game behaviour.
  The game may have a step-up, a collision class or a body this port
  lacks. Comparing against the installed game is NOT RUN.
- The gauge's capture hold (Sora in a capture motion) never fired in
  these runs. Which of Sora's motions it covers in the game is not
  traced.
- `end_tick`'s turn change affects every script enemy. Only BB12 was
  run.
- The servant ids from the T1214 record were wrong. N_BB050 is
  Cogsworth, N_BB060 is Lumière and N_BB070 is Mrs. Potts.

## Verdict

PASS for BB12_GIMMICK in a test run, with a tour aid for the steps. The
P11 gate is not advanced.

## Next

The Olympus missions skipped by T1211: HE00_MS104A/B, HE07_MS103,
HE17_MS105 and HE18_MS108.
