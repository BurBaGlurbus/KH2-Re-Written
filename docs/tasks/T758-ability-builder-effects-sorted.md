# T758 — Ability Builder, part 2: every effect of the game sorted by look, Sora's animations named

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-21. Ask (owner's answers to the builder's questions): "effects should be all effects from the
extracted kh2 game files and organized"; animations and effects sorted with as few "Other" as possible. Gate: none
advanced; rewrite design (a sorting aid, not a game rule). Prerequisites: T757. Build identity: branch
`wip/creation-flow` from `b77ae2ce`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: the session's scratch folder (`sheet.py`, `sheet0.png`, `sheet1.png`: 35 of Sora's
animations at two frames each; `tour9.py`, pictures `l0`..`l2`; the scratch `qs2\fx-index.json` and the counts
printed from it).

## Changes

1. **`creator_app/fx_index.rs`** (new): the effect files (every object's set from the object table, every spell's
   file) are read without their remaster pictures, each part is run headless on `effect::Instance` and sorted by
   what it would draw (`look_of`, `named`). `effect::family` (new, in the effect crate) says whether a program is
   lightning, a trail or an emitter. Work is spread over up to six threads, each file inside `catch_unwind`; the
   result is kept in `fx-index.json` (version, how many files were asked for, the list).
2. **VFX tab**: the sorted effects in place of the short list, grouped Fire, Ice, Thunder, Wind, Light, Dark,
   Magic, Sparks, Smoke, Trails, Shapes, Unseen; the spells', Sora's and the Keyblade's files first in each; a line
   says how far the sorting is. `builder::items` returns a kept `Lib` (it was rebuilt several times a frame).
3. **Animations**: `spell_casts` (creator: `magc` +0x28, +0x2c, +0x30) names the casts; fifteen more named from the
   contact sheets (7 Idle stretch, 8 Leap up, 9 Raise an arm, 10-13 Flinch 1-4, 14 Knocked down, 15 Blown away,
   16 Blown back, 17 Get up, 18 Air flinch, 19 Recover, 40 Air flip, 52 Stand still, 137 Arms out, 138 Stand
   ready). Script token `build:anim:<number>`.
4. Sound groups renamed Swing and hit, Battle, Enemies, UI.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked -- -D warnings` on `main` (all targets) and `effect` | PASS |
| `a_look_follows_what_was_seen` (synthetic sightings: each colour, white by blend and size, an emitter's white, a lightning program, ribbons, a coloured model, a plain model, nothing) | PASS |
| The sorting on the owner's install (debug build, scripted Studio run): 1,936 files asked for, 884 with effects, 10,202 parts, no panic, 164 s for the run | PASS: Fire 2,477, Ice 1,845, Trails 1,639, Sparks 1,172, Dark 613, Thunder 589, Light 454, Shapes 430, Magic 321, Unseen 234, Wind 215, Smoke 213 |
| Spot checks of known files (first sorting, before the spells' files took their spell's group): every part of the Fire files was Fire; Blizzard came out blue (now Ice by its file and by pale blue), Thunder white (now Thunder by its lightning program and its file); Fat Bandit's fire parts under Fire | PASS |
| The VFX tab listing them with its groups and names; the Animations tab's names | PASS (pictures `l0`..`l2`) |
| Each group looked at effect by effect, or a second run reading the kept file | NOT RUN |
| Effects that belong to no object or spell (event and map effect files) | NOT BUILT: they are not in the list |
| Full test suite (by instruction) | NOT RUN |

## Uncertainty

- The looks are a judgement from colour and program kind: an effect of two colours goes where most of its weight
  is, and 234 parts drew nothing in 150 ticks (they wait for a bone, a target or a longer time).
- The fifteen animation names describe the pose seen at two frames each; they are not the game's names.

Verdict: PASS for the rows above; NOT RUN and NOT BUILT rows stay open. Next: other characters' animations fitted
to Sora, then the new states and nodes.
