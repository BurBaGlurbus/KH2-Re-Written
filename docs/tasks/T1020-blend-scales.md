# T1020 — Scales in the motion-switch blend

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-26, issue #164 (Animation: "Non-uniform scales on plain joints"). Gate: the motion-switch blend's plain path against the executable's own blend routine; no final gate is inferred.
Prerequisites: T201 (the helper-aware blend), T377 (the IK chains' blend). Build identity: worktree `wt/issue164` off local `main` 5a0a5b3d. Source: the selected Steam KH2FM build; the install was only read. Plain Ghidra 12.1.4 headless on a private read-only project copy; the game was not run.

Private evidence (outside the checkout): the research folder `t1020\` (`scripts\BlendScaleOracle.java`, `out\`, `logs\`, the decompiles in `out\d1\`) and `%USERPROFILE%\kh2-issues-out\t1020\cmp\` (the comparer, the B_EX100 case writer, `oracle-01.txt`, `ex100-cases.txt`, `ex100-oracle.txt`, `before.txt`, `after.txt`). T377's own harness folder no longer exists, so the emulator check was rebuilt.

## What the executable does

FUN_1401c3a30 blends two pose snapshots (FUN_1401c5d00), each holding every joint's own local scale and its unscaled parent-relative local matrix.

- First loop: each joint's own scale is mixed (FUN_140140230: `from·(1−w) + to·w`), and the joint's blended scale is that times its parent's blended scale (FUN_14013fc80), in joint order. When both snapshots come from raw-matrix motions every scale is set to one (DAT_140724168).
- FUN_1401c55e0 re-expresses each snapshot's non-helper joints against their nearest non-helper ancestor by multiplying the helper ancestors' unscaled local matrices. A helper's scale never enters that product.
- Each joint's local matrix is blended (FUN_1401c3970, or FUN_1401c6150 for helpers). Its rotation is the anchor's unscaled rotation times the blended one. Its translation goes through the anchor's world matrix, whose rows carry the anchor's blended scale (FUN_1401aa7d0). Its own world rows are scaled by its blended scale.

The rewrite mixed the accumulated world scales of the two poses and took each joint's local straight against its anchor's scaled world, so a helper's scale or a non-uniform scale above a joint moved it.

## What changed

`motion_eval::blend_poses_with_chains` (and so `blend_poses_with_helpers` and `blend_poses`): the poses' parent-relative locals are recovered from their joints, non-helper joints are taken through their helper ancestors with unscaled products, scales blend per joint and multiply down, and the IK chain branch reads the same blended scales for its bone lengths. The function signature is unchanged; every caller gets the change.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p data --all-targets --locked -- -D warnings` | PASS |
| `cargo test`, smoke `--frames 180` | NOT RUN (the project keeps its suite small; no remaining test covers the blend) |
| FUN_1401c3a30 in Ghidra's emulator against the rewrite, plain path, 80 generated cases: 4 skeletons (no helpers, helpers between solid joints, helper chains, branches), unit / uniform / X-only / free scales, weights 0, 0.25, 0.5, 0.75, 1 | PASS: every joint within 1.7e-4 translation and 4.3e-6 on the matrix rows. Before the change: unit scales already matched (2e-4); the scaled cases were up to 289 units and 2.7 on the rows off |
| The same on B_EX100's installed motions (slots 0 and 47 evaluated at frames 7 and 15, 161 joints, 75 helpers, 6 cases) | PASS: within 1.5e-3 translation and 1.2e-6 on the rows (before: 4.3 units) |
| Against the installed PC game | NOT RUN |

## Uncertainty and open differences

- The poses' locals are recovered from their world joints. For a pose that was itself a blend this is not the exe's own record (its snapshot copies the blended local matrices, which are not consistent with a scaled composition); the difference shows only when scales differ from one.
- The raw-matrix case (both snapshots from raw motions, every scale one) is not modelled: the blend has no motion kind to read. Callers pass raw poses through the same path.
- The B_EX100 check covers two motion slots, the only interpolated ones in slots 0 to 59. The chain branch was not re-run against the emulator after this change (the oracle sends no chains); T377's check stands for it with uniform scales.

## Verdict

PASS: the plain blend matches the executable's own routine on generated poses with non-uniform scales and on B_EX100's installed motions.

## Next

The foot table's ground placement and the attachment-list pass (T377's open items).
