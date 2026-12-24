# T1233: Space Paranoids' "Freeze the computers" (TR03_MS103) plays through: flying beams stay up, the let-go hook outlives its beam, and Sora's stance loop ends

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1233 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1232 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after bc26d06a |

## Problem

TR03_MS103 (step 429) clears on three 130s before its timer (0x4a) runs
out. Each 130 comes from one of the three F_TR160 beams: Freeze (command
517) on it when gauge 0 is full. The Freeze:

- captures Sora with slot 252 (range 21 on frames 0..127, frame trigger 9
  at 118);
- hooks thread 370 on Sora, which captures slot 253 (the let-go) with no
  wait of its own;
- runs a watcher that plays the act 'stop' on pulse 1. That act raises 130,
  then calls `obj_leave` with a 0.0 fade.

Five gaps:

1. **The beams fell out of the room.** F_TR160 is objentry type 8 with
   +0x48 bit 3 (it flies), and has no modelled body. The leave-ground
   stand-in for bodyless objects (a floor within one unit) sent each beam
   falling at 16 a tick from about tick 140.
2. **Sora never stopped switching stance.** Space Paranoids' Sora set has
   no battle idle of its own: both idles are of one stance. So the test
   "idle variant below 2 differs from `armed`" started motion 6 again every
   time it ended. Motion 6 has no command window, so a Freeze offered to an
   idle Sora was dimmed or refused.
3. **The let-go played at once.** The host plays a script's capture of
   Sora after the world step. So in the step after the Freeze, neither the
   drained event nor Sora's clip showed slot 252's range 21, and the hook
   ran straight to slot 253.
4. **The let-go never played.** The hook thread lives in the beam's own
   thread list. The beam is reaped in the tick of its `obj_leave`, five
   frames before range 21 ends, so Sora was left looping slot 252.
5. **Tour aid gaps.** `KH2RW_TOUR_RC_SHAPE` only moved Sora when he stood
   outside the shape. F_TR160's shape is 2000 across, beyond the record's
   reach, and it hangs past the arena's edge, so once the beam left Sora
   had nothing to stand on.

## Change

- `sysobj/air.rs` `leave_ground`: an objentry flyer (`entry_fly`) without a
  body here does not leave the ground. [I] The exe gives a flyer the flying
  body class, 1 + that bit (`enemy_combat::map_body`), and an object
  without a body (+0x9b8 bit 0 clear) skips FUN_1403b9090's ground branch
  (FUN_1403ba940). Which type-8 objects the exe gives a body is not traced.
- `controller/tick.rs` `stance_after_tick`: the stance switch only runs
  when the set's two idles are of different stances. [I] The exe's test of
  the set was not traced.
- Captures of Sora, `enemy::world::World::player_capture_unplayed`:
  - Set by `obj_motion_capture` on Sora.
  - Cleared when the host takes the captures to play
    (`ScriptBrain::take_sora_captures`, used by `boss.rs` and `summon.rs`).
  - While it is set, a hook on Sora waits (`Object::holder_word`), as it
    would on the capture's range 21. The exe starts the capture at once
    with its ranges (FUN_1403c8a40).
- Hooks on Sora after their object is gone:
  - `ScriptBrain::holds_player_hook` and `tick_player_hooks`: a gone
    object's hooks on Sora still run, alone. Its other threads are dropped.
  - The gallery keeps such an actor until they end (`reap_gone`,
    `BattleActor::tick`).
  - In the exe the thread lives on Sora (+0xd48, FUN_1403d76d0) and his
    update runs it.
- Tour aid `KH2RW_TOUR_RC_SHAPE` (`reaction_command.rs`):
  - Sora is also placed when he is inside the shape and the offer showed
    dimmed.
  - He is placed within the record's distance of the shape's centre.
  - A shape about the actor itself is taken from the side Sora is on.
  - He is put back where the aid first found him if he falls 500 below
    that point.

## Steps

1. Disassembled F_TR160 and TR03_MS103. Dumped F_TR160's capture BAR (slots
   252/253, type 20, entry "0010": ranges and frame triggers) and objentry
   0x70f.
2. Headless Ghidra: FUN_1403b9090 (the ground branch behind FUN_1403ba940),
   FUN_1403ba940 (+0x9b8 bit 0, +0x120 bit 0, FUN_1403da520),
   FUN_1403ba700 and its only caller (the trap).
3. Ran step 429 unattended (0-based) with private builds, then step 411
   (the Pit Cell) again on the final build:

       KH2RW_TOUR_DEFEAT=500:90 KH2RW_TOUR_PRIZES=1 KH2RW_TOUR_RC_SHAPE=517 KH2RW_RC_PRESS=300..9000/4 ... --frames 5000
       KH2RW_TOUR_PRIZES=1 KH2RW_TOUR_TAP_ATTACK=12 KH2RW_TOUR_RC_SHAPE=516 KH2RW_RC_PRESS=600..4000/10 ... --enemy-combat-tour, step 411

## Evidence

Private run logs, outside the checkout: `kh2-story-flags-out/runs/r429b`..`r429q`,
`r411j`.

- r429b..e: the gauge reaches 30 (137 at 508). Freeze is refused: Sora is
  air-attacking, then switching stance.
- r429g (traced): F_TR160's y falls by 16 a tick from about tick 140, past
  -6000.
- r429j/k: Freeze at 512, captures 252 and 253 in one tick (r429j). With
  the wait, 130 comes at 635, and then Sora loops slot 252.
- r429m (traced): the hook gated for 122 ticks, then gone with its beam
  (reaped at 635).
- r429n/o/p: 253 at 640 after the leave. Sora falls off the arena from
  where the aid stood him.
- r429q:
  - Freeze on owners 21, 22, 23 at 508, 724, 964.
  - 130 at 631, 847, 1087; each followed by capture 253 and the fall.
  - TR03_MS103 ends with code 7 at 1087 (bonus 45, "Freeze the computers
    at Dataspace").
  - Story flag `tr03_ms103` jumps to programs 78.
- r411j (the Pit Cell, final build): Freeze at 440, 253 at 626, 130 and
  mission end at 638, then `103_END`.

## Checks

- `cargo clippy -p enemy -p player -p main --all-targets --locked -- -D warnings`
  in a clean worktree of bc26d06a plus this change: PASS.
- `rustfmt --check` on the changed files: PASS.
- `cargo test`: NOT RUN (the trimmed suite has no test for these paths).

## Uncertainty

- The runs use tour aids: defeats, prize pickup, timed presses, and
  placing and turning Sora. A player's own play is untested.
- Both [I] rules above stand in for routines not traced: the stance test
  of a set with one idle stance, and the body of type-8 flyers.

## Verdict

PASS for the test runs with aids. P11 is not advanced.

## Next

TR01_MS101 (step 414): gauge 0 stays at 0. F_TR020's prizes come only from
hits whose reaction is 6..11 (2:64) while its +120 is set; the combat tour
does not reach them.
