# T885 — Script effects started on another object keep the script's own object for their end rule (#156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T885 |
| **Gate** | G-EFFECT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 38) |
| **Prerequisites** | T645 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126h` |

## What the original does

From T645's reading:
- FUN_1402c6b30 stores the calling object (its sixth argument) at +0x50 of every element record it makes, whether the element is bound or not.
- The end in FUN_1402c58f0's tail reads that object. With flag 0x400, the element ends when the object is gone or withdrawn, or its motion is in range 0x27.

T645 left one case out: an effect a script starts on another object. The room starts it where that object stands, with no anchor, so the end rule never saw the script's own object.

## Changes

- `enemy_script::BrainFx::owners`: for such a start (the start names another object), the effect's key and the script's own anchor.
- `enemy_battle` hands them to `FxState::fx_owners` with the calls.
- `spell_fx::Running::owner`: the element's anchor, or that owner.
  - `step_bound` runs the end rule on the owner.
  - The element still follows only its own anchor (an owner-only element never moves with the script's object).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| A script effect started on another object ending with its script's object in a run | NOT RUN (no run picked for it this round) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] Which object FUN_1402c6b30 receives when a script starts an effect at another object (`obj_effect_start` with another object). It is taken as the calling script's object, as T645 says for unbound starts.

## Verdict

PASS at build level; the run is NOT RUN.

## Next

#156:
- the Drive presenter's bound elements (`drive_fx`) under the same rule;
- the element alpha ramp;
- Final Xemnas's object camera (a boss's `obj_camera_start` is recorded, not played; only summons play theirs).
