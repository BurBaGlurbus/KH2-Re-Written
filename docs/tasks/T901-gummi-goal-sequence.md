# T901 — Gummi flight: the goal sequence (keyhole, goal sound, ship home and guarded, fade-out) before the result (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T901 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (Gummi thread, 2026-11-26) |
| **Prerequisites** | T900 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/gummi-900` |

Private evidence (outside the checkout):
- `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-20261102\gummi142\res\` (earlier decompiles: FUN_1402104b0, the GOAL_EVENT update FUN_140210730, the follow FUN_140210d30, the fade FUN_14020f580) and `fly1\ship\` (FUN_1401ff830, FUN_1401ffc00, the ship hit FUN_1401ff340, the ship update FUN_1401fd1e0);
- `%LOCALAPPDATA%\KH2FinalRewrite\research\gummi-20261126\out\g901a.txt` (the waits and steps), `g901b.txt\1401fd1e0.asm` (case 3's glide constants).

Runs: `%USERPROFILE%\kh2-issues-out\gummi-20261126\g901*` (keyhole captures; the log was lost when the run waited for captures past the end), `g902*` (route 1-1 with the log; captures 8880 / 8945 / 8960 / 8968).

## What the original does

- **The goal.** FUN_1401e8c80 ends play (battle phase 0xe). FUN_1402104b0 sets ship flags 0x400000 and 0x200000 unless the ship is destroyed. With 0x400000, FUN_1401ff340 returns before any damage.
- **GOAL_EVENT** (object 0x14072bfe0) is updated by FUN_140210730. It keeps a state (+0x1c) and a timer (+0x18).
  - **State 0:**
    - starts element 0x33 of the battle container;
    - places it 3000 ahead along the rail (+0x10);
    - plays SE 0xf36af (se997 #39).
  - **States 1 to 3** carry the element each tick (FUN_140210d30). It sits at (0, 0, ahead) times the rail frame, with the frame's rotation and scale 0.5. `ahead` falls by 20 a tick (DAT_1405b541c).
  - **State 1**, once the timer passes 60:
    - FUN_1401ffc00 puts the ship in state 3 and stops the score (FUN_140207ac0);
    - FUN_140231aa0 starts the goal HUD task.
    - This change leaves through the default branch, so the timer is **not** reset.
  - **State 2**, once the timer passes 120: FUN_14020f580(60, 0, 1) starts the fade-out, and the timer resets.
  - **State 3**, once the timer passes 30: the result task (FUN_140210f20), the field reset, and a fade in; then state 4 (the result panel).
- **The ship's state 3** (FUN_1401fd1e0 case 3) reads no input:
  - v = −field +0x80 (the offset), normalised (FUN_140142080), times dt · min(1.5, length / 50) (0x1405b532c = 50, 0x1405b22e0 = 1.5);
  - added through FUN_1401e9b00, the screen box;
  - then the dodge fall-off, bank, roll and effects 3 / 6 run.
- **The rail** stops at its last point (stage state 5) while the sequence goes on.

## Changes

- New `gummi::goal::GoalEvent` (states 0..3) with steps `Start`, `Carry`, `ShipGoal`, `FadeOut` and `Result`.
- `gummi::ship::Ship` gets `goal_guard`, `guard_for_goal` and `reach_goal`:
  - `hit` does nothing while guarded;
  - in `State::Goal`, `tick` glides home (`glide_home`) and runs the rest with an idle pad.
- The flight:
  - at the goal it guards the ship and runs the sequence instead of ending;
  - past the rail's end it keeps the last frame;
  - `Result` ends the flight, which hands its numbers to the world map as before.
- `gummi_flight::fx` starts element 0x33 under its own handle and places it each tick with the rail frame's axes at 0.5 scale.
- `draw_fade` lays a black fill on the 2D layer over the fade's 60 ticks.
- A finished autoplay run now exits even when a capture tick falls after the end. Before this, it waited for the capture forever.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p effect -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| Route 1-1 autoplay (`g902`) | PASS: goal at tick 8817 (Start, sound 997039 played once), ShipGoal at 8878, FadeOut at 8938, Result at 8969. The ship glided from (−180, −140) to (−72, −56). Captures show the keyhole (element 0x33) ahead of the camera and growing, and the picture darkening at 8968 |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The fade's curve. The gummi fade (DAT_140af73c0 slots) is drawn as a straight line from clear to black over 60 ticks. The exe moves to the result 30 ticks after the fade starts, so only half of it shows here, as in the exe's timing. Whether the gummi fade is that fast was not read.
- [U] Element 0x33's FUN_1402beba0(…, 1) flag is not modelled.
- [U] The goal HUD task (FUN_140231aa0 / FUN_140231c20) is not built. The HUD is not built either.
- [U] The ship's state 5 recovery before state 3 is not modelled, since the rewrite has no state 5.
- [U] Effects 3 and 6 in state 3 are not built (no ship model).
- [U] The BGM fade FUN_140212020(180) in state 0: the flight plays no music.
- [I] The run shows a tight crowd of enemies in front of the camera near the end of route 1-1. That predates T901 and was not looked into.

## Verdict

PASS for the slice.

## Next

#142: the flight HUD (MENU_MEDAL / MENU_SCORE / MENU_GAUGE / MENU_RANK / MENU_ITEM) and the goal HUD task.
