# T510 — The room's camera row, placed effect sounds, Mickey's light effects

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba through the project coordinator (GitHub issues #53
and #67). Gate: camera, sound and effects (P19/P20 work); no gameplay gate moves. Prerequisites:
T170/T171 (follow camera), T472 (placed sound requests), T483 (Mickey). Build: local `main` at
`9a8e6333` plus this change, built in a separate worktree and target folder; package 0.1.2,
Rust 1.99.0 Windows MSVC, release for the runs. Source: the selected Steam KH2FM build 15194255,
validated at each run; the install was only read. Plain headless Ghidra 12.1.4 on a read-only
project copy; no Ghidra MCP.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\lockon-ko-20261108\`
(decompiles `out\e1`, `e2`, `c1`, `e3`, `u1`, `u2`; table dumps `d1.txt`, `d3.txt`, `d4.txt`;
disassembly `s1`; references `r1.txt`, `r2.txt`), the camera-kind census in
`research\issues-20261106\camera-kinds.txt`, and runs under `%USERPROFILE%\kh2-lockon-out\`
(`mickey`, `hb17`, `hb17p0`, `tt06`, `hb04`, `bb02`, each with its `.jsonl` log and captures).

## What the executable does

- **The room's camera row.** As the player is made, FUN_1403aa850 (and FUN_1403aaa80) reads the
  area program's camera kind (op 0x13, DAT_142a0f7d0) and calls FUN_140164c60(player, row),
  which copies a row of the table at 0x140718c00 into the field camera (FUN_140165a70, 24 bytes a
  row: field of view, radius, lock-on radius, radius minimum and maximum, height curve). Kind 0
  takes row 1 when the room's arif flag word has bit 1 (FUN_1403a5ad0) and row 0 otherwise;
  kind 2 takes row 2; kinds 1 and 3 take row 0 and then set camera mode 5 (FUN_140175960) or 8
  (FUN_140177c40). Row 0 is 1.5 / 420 / 380 / 250 / 500 / 0.008; rows 1 to 3 are
  π/3 / 600 / 520 / 400 / 700 / 0.005, with 633 as row 2's maximum. The image stores 0 for the
  field of view of rows 1 to 3; the start-up initializer FUN_140003e40 writes π/3 there.
- **An element's sound** (FUN_1402c58f0 / FUN_1402c5be0): once the element's start wait has
  passed, its sound (element +0x18, when positive) is requested through FUN_1401de150 at the
  instance's place (FUN_1402be970). While the request plays, every frame moves it to the
  instance's place (FUN_1401deee0); while the effect is paused, hidden or ending (FUN_1402be840,
  FUN_1402be7b0) the request is muted instead (FUN_1401df020 sets flag 8, which
  FUN_1401ddd60 turns into volume 0).
- **Mickey** (FUN_1404158c0, FUN_140414eb0): as he comes, system element 0x11 plays on Sora;
  the first time his light is full, elements 10 to 0x15 of his own container start, bound to him
  (FUN_1403b6670).

## What changed

| Change | Where |
|---|---|
| The table's rows and `area_row` (the kind and the arif bit pick the row); a room's player camera starts from its row, and a revive in the same room keeps it; `camera_row` log event | `game/player/src/follow_camera.rs`, `main/src/area.rs` (`camera_row_flag`), `test_room.rs`, `test_room/game_over.rs` |
| Element sounds of hit and system sparks, Drive and object effects and spell effects are requests at the instance's place; the Drive/object and spell ones then follow their element every frame (`Game::sound_follow`, `Mixer::place`) | `test_room.rs`, `test_room/drive_fx.rs`, `test_room/spell_fx.rs`, `audio/src/lib.rs` |
| Mickey: system element 0x11 at Sora's place while Mickey plays; his elements 10..0x15 when the light is first full | `test_room/mickey.rs` |
| The camp screen's walking model waits while a body change is loading (Mickey's hand-back crashed it when the camp opened in that window) | `test_room.rs` (`menu_model_present`) |

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` (1545 passed; new: `area_kind_picks_the_table_row`, `a_placed_voice_moves_with_its_source`) | PASS |
| al03, Volcanic Lord and Blizzard Lord with the party down (`mickey-al03.json`, `--boss-fight`, `KH2RW_TOUR_DEFEAT=240`, `KH2RW_TOUR_MICKEY=1`): kind 0, row 0; element 0x11 at Sora's place (tick 241); light full at 1691 starts elements 10..21 on Mickey's bones; revive at 1767; 19 Drive/object and 11 spell effect sounds logged with their place, gain and pan | PASS (`mickey`) |
| Same run before the camp fix: the tour opened the camp 43 ticks after the hand-back, before the body had changed back, and `menu_model_present` panicked | FAIL, fixed above (not rerun to that tick) |
| Room loads, 150 to 240 frames: bb02 (Belle's room) and hb17 map 1 take row 1 (arif bit 1); tt06 and hb04 take row 0; hb17 with map 0 and battle 85 sets kind 2 and takes row 2 | PASS |
| By eye or ear against the installed game | NOT RUN |

## Uncertainty and what is not built

- Camera modes 5 (kind 1, po00) and 8 (kind 3, missions) are not built; those rooms keep the
  field camera on row 0. FUN_140164c60 leaves the camera alone in mode 7; that case is not
  modelled. The row's name "indoor" for arif bit 1 is inferred ([I]); the code calls it the row
  flag.
- The mute while an effect is hidden or ending (FUN_1401df020) is not built: a followed sound keeps
  its volume until it ends. The hit and system sparks are placed where they start and are not
  followed (they do not move). Requests share a key by sound id, so two copies of one sound move
  together.
- The system element 0x11 is ended when Sora gets up ([I]: the executable's end for it was not
  traced). Mickey's messages 0xbbc3 / 0xbbc4 are not shown.

## Verdict

PARTIAL: the camera rows, the placed and followed effect sounds and Mickey's effects follow the
executable in the runs above; modes 5 and 8, the mute and an in-game comparison remain.

## Next

Modes 5 and 8 on a room that sets kinds 1 and 3; the mute through the effect's hidden state.
