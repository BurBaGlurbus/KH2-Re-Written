# T849 — Gummi flight: skinned enemies (T848's pose fixed) and weapons on joints (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T849 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 24) |
| **Prerequisites** | T845, T848 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125t` |

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g25\`, `g26\` (captures private), `g26.out` / `g26.err`.

## What was wrong in T848

T848 rewrote each part's vertex places every tick in the part's corner order. But a part's mesh (`visual::room::part_mesh`) keeps each corner once, in the order it first appears. The positions it wrote did not line up with the mesh's vertices, so the shape came out scrambled: the "folded, winged" look in T848's captures. At the same ticks the skinned path draws the models' true shapes, so it is the right one.

## What the original does

- The weapon a 3:6 call makes sits on a joint (weapon +0x40 / +0x44, FUN_1401f22d0). Its muzzle and direction go through that joint's matrix in the object's model (FUN_1401f1b20 → FUN_1401e64e0).

## Changes

- `gummi_flight`:
  - Every scripted enemy model is skinned on the GPU (its vertices each follow one bone, `skinning.rigid()`), with its set's motions built as each tick's bone matrices (`npcs::build_anim_bones`, now `pub(crate)`). The model's `SkinPose` takes the matrices of the motion its script asked for. The CPU vertex rewrite is gone. A model that is not rigid would keep its first pose (none here).
  - The flight keeps each enemy's motion clock. A weapon on a joint leaves from that joint of the current motion's tick: the enemy's placement × the joint's matrix × the weapon's offset and direction.
  - `enemy_transform` is shared by the drawing and the aim. Each enemy shot logs its weapon's joint.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings` (exit 0), `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g26`) | PASS. All five scripted models load skinned with their motions (512 / 784 / 785: slots 0, 44, 151, 152; 842 / 1415: 0, 44, 151). The captures show the models' whole shapes, in their motions. 384 shot records came from weapons on joint 5 (G_EX300s'); 6 shots struck the ship (4 before). No script fault; the flight reached the goal. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The weapon's offset and direction are turned from the exe's model frame into the scene's as the vertices are (y and z negated). The joint's second number (+0x44) is not used.
- Motion blends and the queue (3:37 / 3:129) are still not applied.

## Verdict

PASS for the slice.

## Next

#142: calls 3:43 onward toward a third enemy type; motion blends.
