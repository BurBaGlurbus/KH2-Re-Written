# T753 — Mythril Studio: drag and drop, friendly model names, Keyblade held under imported arms, imported looks, display scale

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. Ask: everything left open by T751 — drag and drop from the asset Explorer and from
Windows, friendlier model names, the Keyblade following imported arm animation, importing character and enemy
looks, and checks at 125%/150% display scale with the saved window place. Gate: none advanced; rewrite design.
Prerequisites: T751. Build identity: branch `wip/creation-flow` from `af407a30`, package 0.1.2, Rust 1.99.0.
Source: the owner's Steam KH2FM, read only. Blender 5.1.2 (the owner's install) for the synthetic test models.

Private evidence, outside Git: the session's scratch folder (`r5/`: Studio script runs with their pictures,
synthetic rigs, clips and looks made in Blender on exported rigs, proof mods) and the test-room output folder
(`blade-before`, `arm-before`, `arm-after`, `look-game`, `elook-game`: captures, `.jsonl` logs, `.err`).

## Changes

- Drag and drop (`creator_app/carry.rs`): an Explorer line pressed and moved becomes a drag; the open thing's
  step with the field that takes it comes up and that field is outlined (the Explorer's own Use button
  otherwise); a drop does what "Use in this ..." does; Esc or the right button puts it back. Files dragged from
  Windows (`FileDragAndDrop`) show a drop sheet and are imported into the open Keyblade (model), ability
  (animation), character or enemy (look), or the owner picks what it becomes.
- Friendly model names (`creator::game::model_names`, `creator_app/tools.rs`): the journal's characters and
  enemies by object id (`jiminy.bar` `char`, names in `jm.bar`), party members by objentry +0x4c (and Sora's
  forms by +0x57), Keyblades/staffs/shields by the items whose weapon entry shows them; the model file shown
  smaller beside; the search matches both.
- Keyblade under imported arms (`data::creations::held_weapon`): an attack with an imported clip writes its
  weapon slot as a raw motion holding the copied swing's first pose for the clip's length (hit windows kept);
  the hand joint carries the blade. The preview holds it the same way.
- Imported looks (`creator::look`, `creator_app/flow.rs` look rows, `preview.rs`, `test_room/user_look.rs`,
  `mods` `ItemKey::Look`): a skinned model's joints go on the game skeleton's bones by hand, by name
  (`bone_NNN`), by place (nearest rest position within 4 units), else with their parent; skin matrix
  `bone(now)·bone(rest)⁻¹·joint(rest)·inverse bind`. Sora (character recipe) and the Shadow (enemy recipe
  based on row 34) draw it in place of their bodies in the preview and in the test room. `kh2create rig out.glb
  NAME` and a Studio row export any of those skeletons.
- Display scale: `KH2RW_STUDIO_SCALE` and the script's `scale:` token override the scale factor for tests.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main -p creator -p data --all-targets --locked -- -D warnings` | PASS |
| `creator::look` test `joints_go_on_bones_by_name_and_place_and_follow_them` | PASS |
| Studio script: drag an Explorer Keyblade onto Game model; a map onto the Use button; a .glb dropped from Windows onto an open Keyblade, a mixed file onto a map (chooser) | PASS |
| Explorer names (enemies, characters, weapons; search by name and by file) | PASS |
| Growth tour with an arm clip on Sora's rig, before and after: blade stays fixed in the hand after; the hit still lands (tick 423) | PASS |
| Studio preview of the same clip: blade held in the hand | PASS |
| Look on Sora (bone names, and renamed joints matched by place) and on the Shadow: Studio preview | PASS |
| Look in the test room: Sora (growth tour, `user_look` log) and the room's Shadow | PASS |
| 125% and 150% scale pictures; saved place and maximized restored on normal launches at 100/125/150% | PASS |
| Idle: home 0.1% CPU / 0.02% GPU, Animation step with the preview playing 3.3% CPU / 2.0% GPU (the T751-era build on the same script: 0.3% / 0.02% and 6.1% / 2.9%) | PASS |
| Real 125%/150% Windows display setting (not changed: system setting) | NOT RUN |
| Looks for Donald and Goofy in the game, for enemies other than the room's Shadow, area/boss enemies | NOT RUN (not built) |

## Uncertainty

By-place matching takes the nearest bone; where the game skeleton has bones at the same place the lowest number
wins, which may be a helper the motion does not move (fix by hand under Show more). Looks are unlit and their
normals are not posed. The held Keyblade pose is the copied swing's first frame, not an authored grip.

Verdict: PASS for the tested items above; the rows marked NOT RUN stay open. Next: looks for the party members
and the area enemies in the game (their own spawn paths), a per-look scale/offset, posed normals.
