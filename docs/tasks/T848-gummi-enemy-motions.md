# T848 — Gummi flight: the enemies play the motions their scripts ask for (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T848 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 22) |
| **Prerequisites** | T845 (the enemies drawn) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125q` |

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\g24\` (captures at 140, 150, 160, 300; private), `g24.out` / `g24.err`.

## What the original does

- 3:35 starts a motion on the object's motion player (FUN_140216dc0, obj+0xd0), and the object shows it.
- The sets of the scripted enemies hold slots 0, 44, 151 and 152 (G_EX300: 0, 44, 151). Their scripts ask for 44 on start and 152 when idle, so the scripts' motion ids are the sets' slots.

## Changes

- `gummi_flight`:
  - each enemy model is loaded with every motion of its set (slots up to 512), built tick by tick (`npcs::build_anim`: the vertices' places per tick);
  - `draw_enemies` shows the motion the enemy's script last asked for. It counts the flight's ticks from when the motion began, wraps past the end to its return frame (`loop_start`), and rewrites each part's vertices from that tick's pose.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g24`) | PASS. Motions loaded: 512 / 784 / 785 slots 0, 44, 151, 152; 842 / 1415 slots 0, 44, 151. In the captures the G_EX200s show their flight pose (motion 44, then 152) in place of T845's first-slot pose. No script fault; the flight reached the goal. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The motion is shown at one key per flight tick from the first key, as the field's NPCs are; blending between motions (3:35's blend) and 3:37 / 3:129's queue are not applied.
- The weapons on joints still need the joints' matrices. `build_anim` gives vertex places, not the joints'. The skinned path (`build_anim_bones`, `spawn_skinned_model`) would give them.

## Verdict

PASS for the slice: the enemies play the motions their scripts ask for.

## Next

#142:
- the joints (skinned enemies) and the weapons on joints;
- the motion queue and blends;
- the next calls (3:43 …).
