# T757 — Ability Builder, part 1: its own window (test room, library, row-per-clip timeline, sliding settings), the start question, shared clip settings

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-21. Ask (owner, in the project thread): build the Ability Builder inside Mythril Studio after the Skill Builder of the Roblox game Jujutsu Shenanigans (nine screenshots given): the live 3D test room in the centre, the timeline at the bottom with each node a clip on its own row, the library on the left (Animations, Sounds, VFX, Nodes) with search, the settings panel sliding in from the right, transport and Test in game on top; shared clip settings; libraries sorted into groups; state, hitbox and further nodes.

The owner answered 19 questions first (replace the Move step; time ruler first with the node list as a second tab; Default and On hit sections first; Simple / Advanced; a start question with Ground, Air and Finisher checkmarks; dark style with pastel node colours; after Sora, Roxas and Riku every animation that fits the player character; few "Other" groups; fit other skeletons to Sora; current import types; sphere, capsule and ring hitboxes; power with a damage readout; the state order; the node order with every effect of the game's files sorted; Heal HP, Add MP, Add Drive; sounds and effects sorted as well as can be; size and opacity keyframes first; no multiplayer sound settings; the KH2 conditions). Gate: none advanced; rewrite design (the original has no such tool).

Prerequisites: T754, T755, T756. Build identity: branch `wip/creation-flow` from `d13b12ac`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: the owner's brief and screenshots (`kh2-mods-out\ability-builder-ref`), the
session's scratch folder (Studio scripts `tour7.sh`, `tour8.sh`, pictures `b0`..`b4`, `q0`, `q1`, `c0`..`c2`, the
scratch project `qs2\items-test`).

## Changes (this part)

1. **A window of its own** (`creator_app/builder.rs` `lay`, `draw`, `bar`; `shell::draw`): top bar, library, the
   room, the timeline, the panel. An ability or spell opens into it; Back returns to the test room view.
2. **Start question** (`shell::new_ability`, `Ui::AbilityKind`, `Ui::AbilityCreate`, `builder::shape_new`).
3. **Library** (`builder::items`, `group`, `animation_name`, `palette`): four tabs, search (`Field::BuilderSearch`),
   group headings; Sora's animations named and grouped; an animation dropped or clicked becomes the move's.
4. **Timeline rows** (`Geo::row`, `timeline`, `pointer`): one row per clip, row names that choose the clip, row
   scrolling; the track lanes and their stacking are gone.
5. **Sliding panel** (`State::panel`, `sync`, `inspector`): eased in and out, at once with less motion; close X;
   the ability's own settings under its name in the top bar.
6. **Shared clip settings** (`shared_rows`, `Do::Mute`, `Do::Duplicate`): `label`, `colour`, `off` on a clip's
   recipe entry. `creator::recipe::timeline` leaves a switched-off clip out; the preview skips it.
7. **Node colours** as pastels; states named I-frames, Combo window, Cancel window; the stage's floor is the
   arena.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked -- -D warnings` on `main` and `creator` (all targets) | PASS |
| `a_switched_off_clip_is_left_out` (creator: off effect, sound and state left out, the next effect read, `label` and `colour` read past) | PASS |
| `the_party_list_follows_the_test_room`, `project_list_duplicate_rename_delete` (unchanged, rerun) | PASS |
| Studio script: Add, Abilities shows the start question; Air and Finisher ticked, Create: the builder opens on "Ground attack · Finisher" with Ground and Air tabs; recipes `like` `ground-finisher-1` / `air-finisher-1`, `when` as ticked | PASS (pictures `q0`, `q1`, `c0`) |
| Studio script: nodes added from the library (three hits, an effect, a sound, a push, two states): a row each with its eye; the effect chosen: the panel in with its settings and This clip (Name, Colour tag, Switch it off, Duplicate, Delete) | PASS (pictures `c1`, `c2`) |
| `kh2create check` on that project (three abilities, the new keys) | PASS ("The mod is good") |
| The library's tabs and groups (Animations, Sounds, VFX, Nodes) | PASS (pictures `b0`..`b4`); the names of Sora's unnamed animations are their numbers |
| By hand: dragging from the library, the panel seen sliding, renaming and tagging a clip, the eye, the search typed, row scrolling, Test in game from the builder | NOT RUN (scripted clicks and tokens only) |
| A switched-off clip watched in the game | NOT RUN (the reader's test stands for it) |
| Full test suite (by instruction) | NOT RUN |

## Uncertainty

- The groups of Sora's animations 7 to 19, 40 to 73 and 130 to 138 come from their band of numbers, not from
  looking at each; the Magic band is a judgement.
- Everything listed under "Not built yet" in docs/creator-kit.md is still to do; nothing in this part adds a way
  into the game that T754 and T755 did not have, except `off`.

Verdict: PASS for the rows above; NOT RUN rows stay open. Next: the libraries (other characters' animations fitted
to Sora, every effect file sorted, sounds), then the new nodes and states in the agreed order.
