# T1214: Beast's Castle BB08_GIMMICK plays through: the sleeping servant is made, Push lets Sora go, and a tour aid pushes her

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1214 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1213 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 73622140 |

## Problem

Story step 197 (bb08, programs 95) runs BB08_GIMMICK, mission 151. It is
an `ms_gimmick` script: it ends when an object raises signal 130 (or 8).
T1211's sweep only got past it by forcing the mission end.

The signal comes from the sleeping servant, N_BB080_BTL (objentry 34,
type 9, battle set b_10). Its script was traced:

- States: `pos_set`, `idle`, `sleep_in`, `sleep_loop`, `half_wake`,
  `atk_wake`, `wake_up`.
- Its trigger 11 takes command 53 (Push) and command 68 (Wake up). Its
  collision table's REACTION shapes are Push (group 2), Wake up (group 3)
  and command 30 (group 4).
- Push hooks an action thread on Sora (`obj_hook` at 217). The thread:
  - attaches Sora;
  - captures him into the servant's motions 252, then 253 (looping);
  - while capture 253 plays, sends the servant a move request, 0.18 a
    frame for 64 frame-time units;
  - then detaches Sora, calls `obj_idle` on him and starts his motion 0.
- Once the servant is more than 125 units from where she was placed
  (wp+4288), `half_wake` goes to `wake_up`, which raises signal 130.

Four things stopped this in the rewrite:

1. Objentry type 9 objects were never made in the field. Only types
   3/4/12/21 and the 8/13/23 gimmicks were.
2. `sysobj_motion_start` on Sora (1:11) changed only his stand-in in the
   script world. Capture 253 loops, so Sora stayed in the push motion
   until something hit him.
3. `obj_idle` on Sora (1:74) did not clear his held reaction command.
   It is FUN_14042d0e0 → FUN_1403b4da0(obj, 0), whose ground-mode enter
   hook for the player, FUN_1403a7330, zeroes +0xdd8. While the hold
   stayed, it outranked the shape (0xc9 against 100), so Push was never
   offered again.
4. The unattended run had no way to stand Sora in the shape and press
   Push again after each push moved the servant.

## Change

- `enemy_battle::supported` and the catalog take objentry type 9 as they
  take the 8/13/23 gimmicks: in story mode, in a boss fight, or when
  `KH2RW_FIELD_GIMMICKS` names them.
- `sysobj_motion_start` on Sora (`traps/object.rs`,
  `World::player_motion_start`) is carried out on him: his own set's
  slot, through `capture_motion`. Slot 0 makes him idle, which ends the
  captured motion. The run log event is `boss_sora_motion`.
- `obj_idle` on Sora (`World::player_idle`) clears the held reaction
  command in the room (`boss.rs`).
- Tour aids [Test]:
  - `KH2RW_RC_PRESS` also presses a held command (mode 8).
  - `KH2RW_TOUR_RC_SHAPE=<command>`: while Sora stands free (Idle, Walk,
    Run, StanceSwitch) and is out of the shape that offers the command,
    he is put on the floor in that shape. He stands a little out from
    its centre, on the side away from the actor, facing it. Standing on
    the centre dims the command by FUN_140407de0's facing test.
  - With `KH2RW_TOUR_RC_SHAPE` set, `KH2RW_RC_PRESS` presses that command
    only.
  - With `KH2RW_TOUR_RC_SHAPE` set, the autoplay's own script stays off:
    jumps, attacks, spells, guards, debug blows and the camp. The opening
    walk stays, because it brings Sora out of the room's start stance.
- `KH2RW_FIELD_GIMMICKS`' trace (`field_gimmicks`) lists type-9 objects
  too, with their shapes.
- A new run log event, `reaction_refused`, records which lock dims a
  shown command.

## Steps

1. Disassembled N_BB080_BTL and BB08_GIMMICK's mission script.
2. Dumped N_BB080_BTL's collision table (`collision_dump`).
3. Decompiled FUN_14042d0e0, FUN_1403b4da0, FUN_1403a7330, FUN_1404081c0,
   FUN_1403b89a0, FUN_1403b9a70 and FUN_14042f8d0 with headless Ghidra.
   Outputs are private.
4. Ran story step 196 (0-based; census line 197) unattended:

       KH2RW_STORY_STEP=196 KH2RW_TOUR_RC_SHAPE=53 KH2RW_FIELD_GIMMICKS=all \
       KH2RW_RC_PRESS=400,410,...,4000 KH2RW.exe room <install> <manifest> story-tt05-img.json --frames 3000 --autoplay <dir>

## Evidence

Private run logs, outside the checkout: `kh2-story-flags-out/runs/g196*`.
The decompiles are in `gh/dec3/`, and the script listings in
`nbb080.txt`.

- g196r, the final build:
  - 11 pushes are taken.
  - The servant moves from z -2011 to -2135, 124 units.
  - At tick 2254 she raises CLEAR_GIMMICK (130, argument 128).
  - BB08_GIMMICK ends with code 7, and the story signal sets 0x1434
    107_END and jumps to bb08 entrance 51.
- Earlier runs showed each fault in turn:
  - g196e: the push capture was not in the kit yet, because the kit
    swapped at 304.
  - g196f/g: one push, then Sora was held in capture 253.
  - g196h: Sora was released, but the hold kept Push from being offered.
  - g196n–q: Push dimmed with Sora on the shape's centre.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p main -p enemy --all-targets --locked -- -D warnings` (clean worktree at 73622140 with this change; the shared checkout holds other threads' unfinished files) | PASS |
| Story step run g196r (above) | PASS: BB08_GIMMICK ends by its own signal |
| `cargo test` | NOT RUN (standing rule: only the tests covering a change; none covers these paths) |

## Uncertainty

- Each push moves the servant about 12 units (0.18 a frame, the exe's
  FUN_1403b89a0 step). That needs about 11 pushes. This is not compared
  against the installed game.
- Sora is attached at the servant's code 0x4002 and pushes her along her
  heading turned −90°. In the run she moved toward +z, away from the
  push shape. Whether this matches the game is NOT RUN.
- Type-9 objects other than BB's servants are now made in story mode.
  The Sidecar (B_EX270_SIDECAR) and the party limit props are also type
  9; limits make their props themselves. Other rooms were not checked.

## Verdict

PASS for BB08_GIMMICK in a test run. The P11 gate is not advanced.

## Next

T1215: BB12_GIMMICK (bb12, programs 22). Wake the servants N_BB050,
N_BB060 and N_BB070, then use F_BB100's Sprinkle (237) and Light (235).
F_BB100 raises 130 once three are done.
