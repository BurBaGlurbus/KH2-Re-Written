# T427 — GPU skinning for enemies, the party and Sora

Owner Claude, 2026-11-06, requested by burba in the project thread ("do it anyway", after the T316 estimate put the gain at about 0.7 ms of 7 ms a frame). Issue #37. Gate: frame cost in the test room; no final gate is inferred.
Prerequisites: T316 (staging-belt mesh upload), T312. Build identity: branch `issue-37-gpu-skinning` from local `main` at `661ad16` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): runs under `%USERPROFILE%\kh2-issues-out\i37\`.

## What was measured first

Every model checked has exactly one bone per vertex (P_EX100 and its Drive form, Donald, Goofy, Shadow, Soldier, Sephiroth, Groundshaker, Gambler). For such a vertex `Skinning::skin` is one point transform by its bone's matrix, the w word unused, so Bevy's own skinning (one joint, weight 1) draws it with no custom shader.

## Changes

- `data::model_pose::Skinning`: `rigid()` gives each vertex's bone and bone-space coordinates when every vertex has one influence (else `None`); `evaluated_matrices` and `matrices_from_worlds` give the bone matrices without skinning the vertices. `sample_evaluated` uses the first.
- `visual::skin` (new): a part mesh holds its vertices in their bones' space with that bone as joint 0. The root's `SkinPose` holds the bone matrices; the plugin spawns one joint entity per bone with the first skinned part, writes each joint's `GlobalTransform` as `root * bone` after transform propagation (no decomposition into scale, rotation and translation), and gives each part identity inverse binds and `NoFrustumCulling`. The joints leave with the pose.
- `mesh_upload::centre`: a see-through skinned part still sorts by its posed bounds' centre, as the CPU path's rewritten mesh did. The enemy gallery gives it while a part fades.
- Enemies (`enemy_gallery`), the party (`party_room`) and Sora (`present`, the Drive form respawn and the skate pose) send matrices instead of vertices when their model qualifies. A motion switch's joint blend becomes matrices of the blended joints; the fallback point blend becomes a blend of each bone's matrix, the same points since each vertex follows one bone. Raw-matrix and basic-FK clips keep their matrices per frame beside their vertices.
- The CPU path stays: `KH2RW_CPU_SKIN=1` draws everything as before, for comparison runs, and a model with more than one influence on any vertex still uses it. Unattended runs still skin vertices on the CPU for their pose logs (`pose_jump`, `pose_switch`, the party's jumps); `KH2RW_NO_POSE_LOG=1` leaves those out of cost runs.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | RESULT |
| `cargo test --locked` | RESULT |
| lk15 Groundshaker tour (programs 59), enemies only on the GPU, against `KH2RW_CPU_SKIN=1` (`gpu1`, `cpu1`) | PASS: 10 captures each; at most 6 pixels differ by more than 8 levels, the rest identical |
| RUNS | RESULT |
| Against the installed game | NOT RUN |

## Uncertainty

- The GPU rounds differently from the CPU's FMA order, so pixels can move by a little; the compares above bound it for the scenes run.
- Townspeople, the menu models, the Keyblades, summons and the second Sora (rival) are still skinned on the CPU.

## Verdict

VERDICT

## Next

NEXT
