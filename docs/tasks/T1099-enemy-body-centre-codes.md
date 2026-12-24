# T1099 — An enemy script's body-centre bone codes on its own object (#156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: combat (P19 work) in the test room only; no gameplay gate moves. Prerequisites: T1001 (the objects' collision
centres, `enemy_combat::centre_offsets`), T1095 (where a motion's bound effect starts). Build identity: local `main`
at `d24672ac` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted made-cutscene and player edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the script listings `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\*.lst`
(69 `trap_obj_apply_bone_matrix` calls with code 0x4001 or 0x4009); the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\att1` (before) and `att2` (after).

## What the game does

FUN_1403b50f0's codes 0x4001 and 0x4009 are the object's matrix moved to the centre of its first kind-1 (OBJ) or
kind-9 collision entry whose group is on (T1001). `spell_fx` already places an actor's bound effects there.

## Cause

On the script brain's own object, the bone read (`Env::bone_matrix`, used by 1:83 `obj_apply_bone_matrix` and the
presentation copy) passed these codes on as bone indices. No such bone exists, so the script got its object's plain
position. A motion's bound effect start (T1095) also took the origin for them.

## Changes

- `enemy_script::OwnPose` carries the object's two centres (`EnemyCombat::centres`).
- The brain host's `bone_matrix` answers 0x4001 / 0x4009 on its own object with the object's matrix at that centre.
- `bound_start` places an element on 0x4001 / 0x4003..0x4008 at the body centre and on 0x4009 at the heal point, as
  `spell_fx` does for an actor.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| The eh area room fight as T1098 (`limits-area-eh.json`, 1500 ticks), `att2` against `att1` | PASS (no change seen): no script faults, the same 154 script effects and 6 defeats, positions equal to float rounding. M_EX920's one 0x4001 read is on the object it captures, not on itself |
| A script reading its own body centre in a run | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Which of the 69 reads are on the script's own object was not sorted out; none was seen in a run.
- The centres are those of the collision groups on by default (as `centre_offsets` takes them).

## Verdict

PASS at build level only: the codes now answer the object's centres; no run showed a script using them.

## Next task

#156's other items: the effect alpha ramp, F_TR100's zone pop-ins, a boss's object camera.
