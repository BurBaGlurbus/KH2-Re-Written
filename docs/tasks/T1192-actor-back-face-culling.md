# T1192 — Characters hide the back side of their one-sided triangles, as the PC does

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-06, requested by burba through the project's coordinator ("the cloaks on characters still have
those weird graphical issues I need you to fix them"), after T1191. Gate: development of the test room, field and
event drawing; no gate moves. Prerequisites: T1191 (actor alpha passes). Build identity: local `main` at `9cc6210a` plus
this change, in a separate worktree, Rust 1.99.0 Windows MSVC, release builds in a private target folder (before:
T1191's `KH2RW-after.exe` built from `9cc6210a`'s tree; after: `KH2RW-back.exe`). Source: the selected Steam KH2FM
build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- the draw spec on file: `%LOCALAPPDATA%/KH2FinalRewrite/research/playable-room-20261008/tt-world-01/draw-01/draw-spec.md`
  §4.4 and the decompile `draw-01/g/vt-model/1401bde90_FUN_1401bde90.c`;
- scratch reader tools (`cloak_dump.rs`: mesh group headers, attributes, colours and one/two-sided triangle counts;
  `rig_textures.rs`), their dumps and texture PNGs in `%USERPROFILE%/kh2-cloak-out/`;
- captures: `%USERPROFILE%/kh2-lighting-out/cloak-b1` (before) and `cloak-a1` (after), test room combined config,
  `KH2RW_TOUR_VIEWS=-450,10,-150,0`, tick 200; event 613 at frames 150/400/700/1000 in
  `%USERPROFILE%/kh2-rig-out/ev-after` (before) and `%USERPROFILE%/kh2-cloak-out/ev-back` (after).

## Findings

- FUN_1401bde90 draws a skinned model's four vertex buffers: the even ones with the default cull mode (none) and the
  odd ones between `FUN_140126200(3 - (flip != 0))` (D3D11_CULL_BACK, CULL_FRONT for a mirrored object) and the reset.
  The split is the strip function: 0x00 entries are two-sided, 0x20 / 0x30 one-sided (draw-01 §4.4).
- `data::model_geometry` already emits a 0x00 entry in both windings and a 0x20 / 0x30 entry in its own, so culling
  back faces on every part reproduces both buffers.
- Nearly every character triangle is one-sided: Axel (B_EX110) 4165 of 4208, Sora (P_EX100) 2928 of 2976, Roxas
  (P_EX110) 3094 of 3108. The rewrite drew all of them with no culling, so the inside of a coat, sleeve or hood showed
  through its openings: Axel's lower coat drew a flat black panel (its inside) over its folds.
- T1191's record named B_EX100 as Axel's coat; B_EX100 is a grey Nobody body. Axel is B_EX110 (coat page environment 0,
  HD 2048x1024, opaque, vertex colours 0x80, no normals); its pictures bind correctly.

## Change

- `visual::actor_alpha::CULL` = back faces, with the reason.
- `test_room::room_spawn::spawn_parts`: unshaded parts (characters, weapons, summons, NPCs, enemies) cull back faces;
  shaded map objects keep no culling (not compared here).
- `cutscene`: event actors and their second skin cull back faces.
- The crown patch materials (`outfit`, `journal_model`), which replace an actor part's material, cull the same way.
- The blended pass (`AlphaPass`) copies its part's material, so it culls too.

## Checks

- Test room, Axel (B_EX110) framed from the front, base against after, same config, settings and tick: the lower
  coat's black inside panel is gone and the coat's folds show; no part of Sora, Donald, Goofy or Axel draws inside out.
  PASS at run level by capture.
- Event 613 (Roxas and Axel), frames 150/400/700/1000, base against after: no part lost or inside out, the hood and
  coat unchanged where seen from outside. PASS at run level by capture.
- No original-game picture of a coat was available to compare against; the change rests on the exe's cull state.
- `cargo fmt --all --check`: the only difference is the line in `room_launch.rs` that `9cc6210a` already leaves
  unformatted (left as it was). `cargo clippy -p visual -p main --all-targets --locked -- -D warnings` (private target):
  PASS. `cargo build --release -p main --locked` (private target): PASS.
- No unit test covers actor materials (the suite was cut to two tests in T706); none added, none run.

## Uncertain

- Mirrored objects (negative scale): the PC culls front faces then; Bevy's culling is applied to the triangles as
  transformed, which was not checked on a mirrored actor.
- Menu models, the enemy gallery and mod-made meshes keep their own materials with no culling; not compared.
- Map objects (BOBs, the shaded path) are skinned models too and likely go through the same function; left unculled.

Verdict: PASS at run level by capture for Axel in the test room and event 613. Next: an original-game coat capture
to compare, and the same check on mirrored actors and BOBs.
