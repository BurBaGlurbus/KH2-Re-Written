# T759 — Ability Builder, part 3: the Drive forms' and KH1 Sora's animations on Sora

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-21. Ask (owner's answers): after Sora, Roxas and Riku, "any animation that can be applied to
the player character"; other skeletons fitted to Sora. Gate: none advanced; rewrite design. Prerequisites: T758.
Build identity: branch `wip/creation-flow` from `f16b3b0c`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam
KH2FM, read only.

Private evidence, outside Git: the session's scratch folder (the skeleton probe's printout; `tour10.py`, picture
`f0`; the scratch project `qs3\form-test`; the game run `grow-form.jsonl` and `grow-form\test-room-0*.png`).

## Finding

A probe of the installed models (a throwaway test, not kept): `P_EX100_BTLF`, `_MAGF`, `_TRIF`, `_ULTF`, `_HTLF`
and `_KH1F` have 228 bones with the same parent of every bone as `P_EX100`; their motion sets hold 37, 45, 52, 50,
33 and 62 filled slots. `P_EX110` (Roxas) has 229 bones and matches only the first 8; `P_EX120` (Riku) 238,
`P_EX130` 231, Donald 158, Goofy 155, `P_EH000` 209, `P_CA000` 229: none of those can take a copy.

## Changes

1. **Recipe**: `"animation": { "set": "obj/....mset", "number": N }` (`creator::recipe`: `animation_set`; a path
   under `obj/` ending in `.mset`; the number must be a number).
2. **Game** (`data::creations`): the new body slot is the other set's motion (`copy_motion_from`), with the move's
   triggers and speed as before; the weapon takes the held-in-hand branch for the motion's length.
3. **Studio**: `GameData::borrowed` (the six sets' motions), the Animations tab's groups Valor Form, Wisdom Form,
   Master Form, Final Form, Antiform, Limit Form; the preview plays the set's motion; the clip's name and length.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked -- -D warnings` on `main`, `creator`, `data` (all targets) | PASS |
| `an_animation_of_another_set_is_read` (creator: the set and number read, a plain recipe has none, a path with `..` refused at `animation.set`) | PASS |
| Studio script: a new project's ability given the library's entry 92 (Valor Form 12): recipe `{"number": 12, "set": "obj/P_EX100_BTLF.mset"}`, the timeline's clip "Valor Form 12" 70 frames long, Sora posed on it in the room | PASS (picture `f0`) |
| `kh2create check` on that project | PASS ("The mod is good") |
| The game's growth tour with it (debug build): motion 210 started three times, its hit landed with the new row 2066 at tick 409 for 14; captures at 405, 415, 425 show Sora on the form's motion with the Keyblade in hand | PASS |
| Each of the six sets' motions tried (277 in all), names for them, an air move from a form | NOT RUN: they are listed by number |
| Roxas, Riku and other skeletons fitted to Sora | NOT BUILT |
| Full test suite (by instruction) | NOT RUN |

Verdict: PASS for the rows above; NOT RUN and NOT BUILT rows stay open. Next: fitting other skeletons (Roxas,
Riku), then the new states and nodes.
