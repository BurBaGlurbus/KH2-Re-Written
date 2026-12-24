# T922 — Enemy scripts read their own posed bones (`obj_apply_bone_matrix`); the dragon's aim points (#171)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T922 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (thread for #171 / #169, 2026-11-26) |
| **Prerequisites** | T920, T921 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `ride-phase2` off local main `919db751` |

## Findings

- The dragon (B_EX330) writes the four points its blown gauge enemies fly at into the shared block 49 every tick. They are points on its bones through `obj_apply_bone_matrix`, by phase (W4256):
  - 1: bone 178, (20000, ±5000, ±5000) (L1005);
  - 2: bone 106, (21000, 3000, -14000) and others (L1227);
  - 3: bone 106, (14000, -800, 8000 / 12000) (L1561);
  - 5 and 6: L1724 / L1887.
- Trap 1:83 is answered by `traps::weapon` first, and it asks `Env::bone_point`. The battle actors' host (`ScriptBrain`) has no `bone_point`, so the trap gave the dragon's own origin.
- So every blown enemy flew at the dragon's origin. In the first two phases the big part shapes (radius 5000) lay across that line often enough. In the third, the left cannon stood ~20000 off it and no blown enemy reached it (`t920-f`: 246 blown, none on the dragon).

## Changes

- `ScriptBrain::set_own_pose`: after each pose (`battle_pose`), the host gives the script its actor's bones (`ActorBones`), place and heading (`OwnPose`). The script reads them next tick.
- `BrainEnv::bone_matrix` answers the object's own origin (0x4000) and bones through `enemy_combat::mesh_matrix` (FUN_1403b50f0's matrix, as its collision meshes are placed).
- `traps::weapon::apply_bone_matrix`: with no `bone_point`, the host's `bone_matrix` applies (`out[k] = m[k]·x + m[4+k]·y + m[8+k]·z + m[12+k]·w`, as `traps::presentation`'s copy reads it); with neither, the object's position as before.
- This also changes the trap for scripts that ask for Sora's 0x4000 / 0x4001 frames: they now get the matrix `ScriptBrain` already answered for the other copy of the trap.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| `t920-h` (16000 ticks, level 50) | Tail 533, right cannon 1812, **left cannon 3198**, all by blown enemies (1626 / 1627 / 1633 hits), no Megalaser needed. Then a game over at 4049: the room's Sora has 20 HP (see T923) |
| `t920-i` (`KH2RW_TOUR_SORA_HP=120`) | Tail 533, right cannon 1812, left cannon 3198, **right wing 5333**. The left wing's waves (points 103 / 104 again from 6926) were never made: the list was full (T921's cap, 20 EH_G_EX120 from the napalm staying on it) |
| `t920-l` (as `t920-i`, list of 64 places, T921) | Tail 533, right cannon 1812, left cannon 3198, right wing 5333, **left wing 7044, `boss_fight_won` at 7332**. No forced breaks and no Megalaser: every part broke to blown gauge enemies |
| `t923-a` / `t923-b` (rebased onto local main `205604b4`, which has T940) | Tail, both cannons and the right wing broke at the same ticks (533 / 1812 / 3198 / 5333). Game over at 5277 with 120 HP and at 5724 with 250 HP: since T940 gives the dragon's napalm (ATKP 279, script group 0) one combo group, nearly every napalm contact counts (120 counted hits of 125, against 46 of 1334 before). The win was not reached on that base |
| Unit tests | NOT RUN |

## Uncertainty

- [I] The pose is one tick old when the script reads it.
- The dragon's parts' HP pools here: tail 120, cannons 240 each, wings 200 each (`ride_debug`).

## Verdict

PASS for the slice. With T920, T921 and T923 one unforced level-50 run reached the win (`t920-l`). Only one run did; runs vary.

## Next

- The napalm's EH_G_EX120 (made by B_EX330's `sysobj_appear`, 20 each time) have no body or target shapes here and never leave. Trace what ends them (their `leave` acts, EH_G_EX120 words 1181 / 2301 / 3115) or why they cannot be hit.
- A hand-played ride, to see the blown enemies' flight and hits on screen; the Megalaser never fired in the winning run (the blown enemies broke every part first).
