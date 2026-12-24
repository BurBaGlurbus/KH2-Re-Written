# T751 — KH2 Mod Studio: live 3D preview, model and animation importers, asset Explorer, UI cleanup

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. burba's ask (17:53Z/17:55Z, project thread): a model importer, UI cleanup without squished
screens, a 3D previewer while editing, an Explorer of all KH2 assets (effects and the rest) to put new things
together, and model and animation import from `.blend`, `.fbx`, `.glb`. Gate: none advanced; rewrite design.
Prerequisites: T748, T749. Build identity: branch `wt/creator-tool` from `ff042cd0`, package 0.1.2, Rust 1.99.0.
Source: the owner's Steam KH2FM (Steam build 15194255), read only. Blender 5.1.2 (the owner's install) for
`.fbx`/`.blend`.

Private evidence, outside Git: the session's scratch folder (`models/`, `anim/`: synthetic test models, Sora's
exported rig and the spin clip in `.glb/.fbx/.blend`; `mods-*`: Studio scripts' projects; `shots/`, `before/`,
`after/`: Studio pictures) and `%USERPROFILE%\kh2-mods-out\` (`imp-gear`, `anim-clip`, `anim2-clip`,
`anim2-plain`, `anim3-blend`, `combo-spell`: test-room captures, `.jsonl` logs and `.err`).

The work's commits are titled T750 (5c004fe3..03a9f0b4); the number was taken by another branch's record
(T750-openkh-mods-from-github), so this record is T751.

## Changes

- Live preview (`creator_app/preview.rs`): the game's models drawn to a picture on their own layer, posed on the
  open thing's motion, Keyblade in the hand, orbit/zoom/scrub/play, hit windows on the bar; imported models and
  clips; spell effect files on the world map's effect player (`world_map::effects`, now `pub(crate)`).
- Model importer (`creator::import`, `crate::imported_model`, `mods::item_model`): `.glb/.gltf` read here,
  `.fbx/.blend/.obj` through the user's Blender; an item recipe's `model` block draws it in Sora's hand.
- Animation importer (`data::clip_import`, `creator::import::{clip, rig_glb}`, `AttackCreation::clip`,
  `mods::creator::imported_clip`): clips become raw motions on Sora's skeleton; `kh2create rig`, `kh2create clip`;
  Studio Animation rows (import, clip, Sora's rig, joints on bones under Show more); `--growth-tour` takes
  `--capture-at`.
- Asset Explorer (`creator_app/tools.rs`, `creator::game::TableRows` effects/voices/pictures/spell files): kinds
  column, search, preview, sound play, Use in this mod / New ... with this.
- UI: step help on its own full-width lines (was squeezed beside Show more, cut mid-word, under the scroll note);
  smallest window 960x560.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all` | PASS |
| `cargo clippy -p data -p creator -p main --all-targets --locked -- -D warnings` | PASS |
| `data::clip_import` test `a_clip_becomes_a_raw_motion_that_reads_back` | PASS |
| `creator::import` test `a_small_glb_reads_back` | PASS (checkpoint 1) |
| Rig round trip through Blender (`kh2create clip` on `.glb/.fbx/.blend`): frame 0 within 0.0003 of rest | PASS |
| `--gear-tour-quick` with a mod's imported Keyblade: drawn in Sora's hand, `imported_weapon` logged | PASS |
| `--growth-tour` with an imported spin clip (`.glb`, and a Studio `.blend` import): motion 210 plays the clip | PASS |
| `--magic-tour` with a Studio spell (Fire program, Blizzard pose, Firaga effect from the Explorer, Thunder voice) | PASS (cast logged, Firaga-style effect seen) |
| Studio scripts: preview, importers, Explorer kinds, Use in this spell, sound and music decoded and started | PASS |
| Sound heard through speakers, drag-and-drop, a person using the window, the full test suite | NOT RUN |

## Uncertainty

The imported clip's Keyblade keeps the copied motion's path, so it does not follow imported arms. A clip made on a
skeleton other than the exported rig copies each joint's change from its own rest, right only where the bones point
the same way. Character and enemy looks are not imported (no writer for the game's model format; the rewrite would
need skinned glTF drawing on the game's skeleton). Effects in the preview start every element of the file at the
model, not as the spell's program starts them. The Explorer names models by file except Sora. The spell's voice in
the combined example was set in the recipe text, not through the Studio's list, in the scripted run.

## Verdict

PASS for the changes and checks above; nothing advances a gate.

## Next

Skinned character/enemy import onto the game's skeleton, the Keyblade following imported arms, retarget by bone
direction, drag and drop from the Explorer, effects started as their programs start them.
