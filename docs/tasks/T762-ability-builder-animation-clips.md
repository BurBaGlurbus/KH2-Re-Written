# T762 — Ability Builder: animation clips cut, moved, stacked and faded; a clip's own settings

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-21. Ask (owner, in the project thread): "it wont let me reduce the animation length via the
time line shortening, i should be able to add animations on top and after other animations and a fade in and out
option to smoothly overlay them at the end, also clicking on a node should show its property settings on the
right". Gate: none advanced; rewrite design. Prerequisites: T761. Build identity: branch `wip/creation-flow` from
`7b09638b`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: the session's scratch folder (`mixtest.py` on the `keys.py` harness, pictures `m0`,
`m1`; the scratch project `qs6\key-test`; the game run `grow-mix.jsonl`, `grow-mix\test-room-0*.png` and
`grow-mix-sheet.png`).

## What was wrong

- The animation clip's end set the move's speed (T754's design): shortening it played the whole animation
  faster, and there was no way to cut it, move it or have a second one.
- A click on the animation clip showed the whole ability's settings (name, stats, conditions) under "Ability
  settings", not the animation's own.

## Changes

1. **`data::motion_mix`** (new): layers (`Layer`: set, number, frames, from, speed, fades; `weight`,
   `source_time`), `Source::read` (a set's motion as the preview reads it), `mix` (60 a second, parent-relative
   blending, the last pose held).
2. **Game**: `AttackCreation::layers`; `creations::mixed`; a mix's body slot is one raw motion with the move's
   triggers; the weapon is held in the hand for the mix's length.
3. **Recipe**: `"animations"` read by `creator::recipe::layers` (switched-off ones left out, at most 16, each value
   checked and named by its place).
4. **Studio**: `Track::Mix` (a row per animation clip), `to_mix`, library animations added as clips (after the
   last on a click, where dropped on a drop), start-edge trims moving `from`, the clip's settings rows, the base
   animation's own settings and title, the preview's `Want::Model::mix`, script places `start:` and `end:`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked -- -D warnings` on `main` (all targets), `data`, `creator` | PASS |
| `layers_fade_and_poses_blend` (data: weights across fades, source time, a matrix rebuilt from its parts, a halfway blend turns and moves halfway, locals and worlds undo each other) | PASS |
| `a_mix_of_animations_is_read` (creator: numbers, another set, timings, fades, a switched-off clip left out, a bad speed named `animations[0].speed`) | PASS |
| Real input (`mixtest.py`): the end dragged to 40 cuts the clip to 0-40; the start dragged to 10 starts it at 10 from 10 frames into it; a cut clip dragged by its middle moves and keeps its starting point; a library animation clicked goes after the first with a 6-frame fade in, overlapping by 6; a click on the second clip shows its own settings (Animation, frames with seconds, Starts at, Speed, Fade in, Fade out, This clip) | PASS, 5 of 5 (picture `m1`) |
| `kh2create check` on the mixed project | PASS ("The mod is good") |
| The game's growth tour with the mixed move (debug build): motion 210 started at tick 400; captures at 410, 440, 480 and 520 show Sora through both animations with the Keyblade in hand | PASS for the mix playing; its hits whiffed in this tour (the Shadow stood out of reach), so a mixed move's hit landing is NOT RUN |
| The fade seen frame by frame, a clip on top of another (not after), Fade out, Speed changed in the panel | NOT RUN by hand (the blend is covered by the data test) |
| Full test suite (by instruction) | NOT RUN |

## Uncertainty

- A mix loses root motion (a raw motion has none); an animation that carries Sora forward stays in place in a mix.
- The fixture's Keyblade hits keep their frames; cutting or moving the animation under them does not move them.

Verdict: PASS for the rows above; NOT RUN rows stay open.
