# T1098 — A motion switch's blend: the attachment list pass (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: animation (P19 work) in the test room only; no gameplay gate moves. Prerequisites: T377 (the IK chain blend,
which left this pass out), T1020 (the blend's scales). Build identity: local `main` at `971bc6b3` plus this change,
Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's
uncommitted made-cutscene and player edits were in the working tree; this change touches none of their files).
Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g164a\` .. `g164f\`: FUN_1401c3a30 from 0x1401c4e0d, FUN_1401c5190 and its machine
code 0x1401c5190..0x1401c54b0, FUN_1401c5d00, FUN_1401aa7d0, FUN_14013fcc0, FUN_14013f850, FUN_14013f900,
FUN_140142280, FUN_1401a7a80); throwaway research examples, not committed (`%USERPROFILE%\kh2-issues-out\pass-20261202\
attach_skeleton_tmp.rs`, `attach_check_tmp.rs`) and their output `attach_census.txt`; the run `runs\att1`.

## What the game does

- A pose snapshot (FUN_1401c5d00) copies its motion's attachment list to +0x20. The list lives in the motion's extra
  block (header word 2, read when word 3 is not 0): a chain of records (a tag word, then a length in 16-byte units
  after a 16-byte head) ended by tag -1. The first tag-0 record's word 2 counts pairs of shorts (joint a, joint b),
  16 bytes in. A snapshot of a blended pose has no motion, so no list.
- FUN_1401c3a30's joint walk moves a cursor through each pose's list. Where both lists hold joint a at the walk's
  joint, the `to` pose's pair is kept (at most 8).
- After the walk, for each kept pair:
  - joint b blends again as a plain joint (its X and Y rows mixed, rebuilt by cross products, even for a helper);
  - joint a takes b's world matrix;
  - FUN_1401c5190 rebuilds a's descendants depth first.
- That rebuild works on fresh arrays:
  - each descendant's unscaled world is its local times a new identity (FUN_140142280);
  - its scale is a new (0, 0, 0, 1) vector (machine code 0x1401c5270..0x1401c5277, applied by FUN_1401aa7d0 at
    0x1401c53b8).
  So a descendant keeps its place (its local translation through its anchor's new matrix), and its axes are zero
  for the blend's frames.
- Of 7,359 motions in 503 enemy, boss and party motion sets, only 22 have a list: those of M_EX920. Each holds one
  pair, (85, 51). In M_EX920's skeleton, joint 85 (a child of joint 0) has one child, 86; joint 51 is a child of joint 41. What the two parts are was not looked at.

## Changes

- `data::motion`: `InterpolatedMotion::attachments`, read from the extra block as above (raw motions too).
- `data::motion_eval`:
  - `Evaluated::attachments` carries a pose's list.
  - `ChainBlend::attach_from` / `attach_to` take each pose's list.
  - `blend_poses_with_chains` runs the pass after the walk.
- The enemy actor's pose snapshot keeps the list beside its chains (cleared for a blended pose).
- Sora's, the party's and NPCs' blends pass empty lists: no Sora or party motion has one.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p data -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| List count over the 503 motion sets (throwaway example) | 22 motions, all M_EX920, each `[(85, 51)]` |
| M_EX920 slots 0 -> 10 and 16 -> 11 blended at 0.25 / 0.5 / 0.75 (throwaway example on the installed data) | PASS. Joint 85 sits on joint 51 in both poses. Without the pass it drifts 8 / 13 / 10 and 69 / 111 / 57 units off joint 51 mid-blend. With it, the distance is 0 throughout, and joint 86 has the zero axes the code gives it |
| The eh area room with its enemies (M_EX920 among them) and Sora fighting (`limits-area-eh.json`, `KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_SORA_LEVEL=99 KH2RW_TOUR_TAP_ATTACK=8`, `--enemy-combat-tour`, 1500 ticks), `att1` | PASS: no script fault, 63 enemy motion switches |
| M_EX920 seen switching motions in a capture | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Joint 86's zero axes collapse whatever is skinned to it for the blend's frames. That follows from the machine code
  above; no capture of the game shows it.
- NPC motion sets were not counted.
- A pair whose joint a is the middle joint of an IK chain the walk takes is not matched, as the walk skips that
  joint; no list has one.

## Verdict

PASS at build and data level: the blend's attachment list pass is in, and M_EX920's joint 85 stays on joint 51
through a motion switch.

## Next task

The rest of #164's list.
