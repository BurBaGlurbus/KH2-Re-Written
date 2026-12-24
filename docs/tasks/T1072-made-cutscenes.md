# T1072 — A mod's made cutscene plays in the game

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-28, requested by burba in the project thread (the Cutscene Maker's phase 2; on a card the same day he chose that a made scene starts from the Theater and the Studio's Play, when the player enters a chosen room, and in place of one of the game's scenes), brief from the project's coordinator. Gate: none (a rewrite addition; the original has no mods or made scenes); no gameplay gate moves. Prerequisites: the mods system (T729–T752), Mythril Studio and its Cutscene Maker (phase 1 and pass 2, Mythril Studio's `docs/cutscene-maker.md`), mod formats (T1071). Build: local `main` at `985b7be7` with other sessions' uncommitted work in the tree (left alone), Rust 1.99.0 Windows MSVC; Mythril Studio at its `main` `49e5e70` with its uncommitted Cutscene Maker. Source: the owner's selected install, read only.

[rewrite design] throughout: the original has no made scenes. A made scene is sampled from its document; it is not turned into event script commands.

## Changes

- `source/creator/src/scene.rs` (new): the made scene document read at a frame, shared with Mythril Studio's editor so a scene looks the same in both: tracks and channels, every ease, animation layers and the motion a clip plays, shots and the camera view (roll, shake), the screen (fade, bars, shake, slow motion), subtitles (`game_text`, the game's characters), 2D face nodes (`node_at`), sound starts, places and attachments to bones (column-major matrices by hand), posing and mixing, `plays` (`enter`, `replace`) and `stage.map`. Tests: eases and turns, a scene at a frame, places and the camera.
- `source/creator/src/recipe/cutscene.rs` (new; `pub mod cutscene;` in `recipe.rs`): `read` (a format newer than 1 refused), `problems` in plain words, `needs` (game files, mod files, the replaced scene), `missing`, `SCHEMA`. Test: a scene says what is wrong.
- `source/data/src/sound_file.rs` (new): a mod's own 16-bit `.wav` and Ogg Vorbis `.ogg` (the existing `ogg` packets and `lewton` headers; no new dependency). Test: a `.wav` is read.
- `source/main/src/mods/scenes.rs` (new; one line in `mods.rs`): the made scenes of the mods this run applied (`applied()`, so unattended runs follow the same rule as mods), by key `<mod id>/<slug>`, the one replacing a scene, those entering a room; a scene with a problem is left out with a line on stderr.
- `source/main/src/cutscene/made.rs` and `made/faces.rs` (new; `pub mod made;` and a 4-line dispatch at the top of `cutscene::prepare`; `load::locator` and `load::load_pause` made `pub(super)`): the event player's part for a made scene. It reuses `setup` (room, scene picture, blur, camera, fonts), `tick` (pause list, Skip Scene, clock), `glow_switch`, `focus_switch`, `room_animation`, `resize_scene` and `finish` (captures and every hand-off), and adds its own load, setup (models as the Studio draws them, its floor when no room is named, its lens), tick (scene clock with slow motion, sound clips on the event's held/stopped keys, the end), present and compose (fades, bars, subtitles, the pause list). Effect tracks are not played (stderr says so).
- `source/main/src/theater.rs`: made scenes as a chapter per mod after the game's chapters, played as `--event made:<key>`; a mod with scenes opens the Theater.
- `source/main/src/test_room/made_scenes.rs` (new; one line in `test_room.rs`, one in `room_launch.rs`'s schedule before `story_events::tick`): on a room's arrival a scene entering it starts with the room's hand-off save, `--then-room` and `--resume` (end signal 0); a `once` scene is noted in `made-scenes-played.json` in `mods::state_dir()` (per install, not per save).
- With no made scene nothing changes: `made::wanted` returns none and `prepare` continues as before.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p creator -p data -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p creator --lib --locked -- scene cutscene` | PASS, 4 of 4 |
| `cargo test -p data --lib --locked sound_file` | PASS, 1 of 1 |
| `tools/Build-Launcher.ps1 -Skate3` | PASS; `target/release` holds only `KH2RW Launcher.exe` |
| Made scene in the game (`event ... --made scene-test/check --autoplay ... --captures 60,180,270`, `KH2RW_MODS_DIR` a scratch mods folder) | PASS: actor, two motions, two sounds loaded; sounds on frames 30 and 200; end at 300; three captures framed as Mythril Studio's Camera view at the same frames (horizon, actor height and place, the cut, bars, subtitle line); the subtitle font is the game's |
| Theater (`title ... --autoplay-settings`, presses to the Theater) | PASS: the mod's chapter after the game's, its scenes with Play all |
| Replacement (`--event tt:19:613` with the mod on) | PASS: `made_replaces`, the made scene played |
| Room entry (`room ... test-room-tt.json`, tt08, `KH2RW_CHAIN=1`) | PASS: `made_scene_enter` started, the scene played to its end, the room loaded again, no second play |
| A stage room (`stage.map` tt08) | PASS: the scene stands in the station |
| Without mods, `--event tt:19:613 --load-only` | PASS: the game's scene loads as before |
| Full suite, the smoke run | NOT RUN (project rule for this work: only the tests that cover the change) |
| Real pad presses in the Theater, a person's play | NOT RUN |

Evidence: the pictures are in Mythril Studio's `docs/cutscene-maker-shots/game-*.png` (screenshots of the owner's install; that repository is private). Logs and the scratch mod were in the session's private scratch folder.

## Uncertainty

- At frame 180 (while the actor moves) the game's pose and place differ from the Studio's by about a frame's worth (a capture is taken as the clock is held; the event picture's frame and the editor's playhead may differ by the overstep).
- A made chapter's picture in the Theater is the game picture of that row number.
- `once` per install; a replaced scene in the ending chain does not go on to the chain's next scene.
- Sounds start on their frame without the event player's late-picture delay (`sound_delay`).

## Verdict

PASS for the three starts and the Theater listing, at build, check and unattended-run level; play by a person NOT RUN.

## Next

Effect tracks of a made scene; the room shown in the Studio's stage; a Theater picture per mod (all done in pass 3, below).


## Pass 3 (2026-11-28): effects, looks, the ending chain, Theater pictures

Owner Claude, the same day, requested by burba in the project thread ("do whats not built yet"), brief from the project's coordinator. Gate: none (rewrite additions). Build: local `main` at `985b7be7` with other sessions' uncommitted work in the tree (left alone), Rust 1.99.0 Windows MSVC; Mythril Studio at `49e5e70` with its uncommitted Cutscene Maker. Source: the owner's selected install, read only. [rewrite design] throughout.

### Changes

- `source/main/src/cutscene/made/effects.rs` (new; `pub mod effects;`, a `Made` field pair `shown`/`places` and one system in `made.rs`): a made scene's effect tracks played as Mythril Studio's stage plays them, through `world_map::effects` (file, element, life, channels, attachment to a bone, tint times opacity), stepped by whole scene frames with the shot's camera; taken away at their life's end, the scene's end or Skip Scene. The element's own sound is not played. The "effect tracks are not played" stderr line and log field are gone (`made_loaded` now says `effects`, the files read).
- `source/main/src/cutscene/made.rs`: `--ending`, `--ending-queue`, `--journal`, `--cutscenes` and `--bg-mask` are taken, so a replaced scene of the ending chain goes on to the chain's next scene through `finish` as the game's own scene would; sounds start, fade and stop on their frame as seen (`super::sound_delay`, the event's own rule); the floor's backdrop is also the glow pass's clear colour (it was black above the walls); actors are posed with their looks (`creator::scene::look`), each model's look bone read with it.
- `source/creator/src/scene/look.rs` (new; `pub mod look;` in `scene.rs`): look clips (`looks`: frames, an actor or a point, ease in and out with the event look's `(1 - cos(pi t)) / 2`); the look bone (`data::object_collision::look_bone`); the head turned before skinning about the look bone with what it carries, the face's way read off the head it carries, about the up axis (at most 80 degrees) then up or down (at most 45). Tests: a look eases in and out; an actor target is its head where it stands.
- `source/creator/src/scene/picture.rs` (new; `pub mod picture;`): a scene's `picture` (a 256 x 144 PNG in the mod, `cutscenes/pictures/<slug>.png`). Test: a scene names its picture.
- `source/creator/src/recipe/cutscene.rs`: problems for a look at nothing or at a track that is no actor; needs for effect files (game) and the picture (mod); the schema has `looks` and `picture`.
- `source/main/src/mods/scenes.rs`: `Scene::picture` (the PNG read and made 256 x 144).
- `source/main/src/theater.rs`, `source/main/src/title.rs`, `source/visual/src/theater.rs`: a mod chapter's pictures (`OwnPicture`, `Theater::set_pictures`): its scenes' own pictures become sheets after the layout's images; the list shows the scene's at the cursor, else the chapter's (its first scene's that has one); a mod chapter with none shows no picture instead of one of the game's by its place. The game's chapters are as before (the picture is asked again when the scene cursor moves; for them it is the same image).
- Nothing was made `pub` for Mythril Studio this pass (`test_room::spawn_room`, `visual::room::load_room_archive` and `world_map::effects` were already public).

### Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the files changed here | PASS (`cargo fmt --all` not run: other sessions' files) |
| `cargo clippy -p creator -p visual -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p creator --lib --locked -- scene cutscene` | PASS, 7 of 7 |
| `tools/Build-Launcher.ps1` | PASS; `target/release` holds only `KH2RW Launcher.exe` |
| Effects (`event ... --made scene-test/fxhand --autoplay ... --captures 90,150,210`) | PASS: two free fires (one tinted blue) and one on Sora's weapon hand, framed as Mythril Studio's Camera view at the same frames; gone after their life |
| Looks (`--made scene-test/look2 --captures 20,60,110,170`) | PASS: the same pictures as Mythril Studio's stage at those frames (a point ahead, a point to the side, another actor, a high point) |
| Ending chain (`--event tt:19:613 --ending --ending-queue es:0:995\|es:0:998` with the mod replacing tt:19:613) | PASS: `made_replaces`, the made scene to its end, then `es:0:995` decoded in place (stopped there by hand) |
| Theater picture (`title ... --autoplay-settings`, `KH2RW_TITLE_PRESSES` to the mod's chapter and scene) | PASS: the scene's picture behind the chapter list on the mod's chapter and behind its scene list |
| Sound delay | PASS by log: `"delay":0.0` at a frame time of 1/60 (the rule gives nothing at 60 FPS and more) |
| A replaced scene's ending chain with the real ending's files, the full suite, a person's play | NOT RUN |

Evidence: pictures in Mythril Studio's `docs/cutscene-maker-shots/pass3-*.png` (screenshots of the owner's install; that repository is private). Logs and the scratch mod were in the session's private scratch folder.

### Uncertainty

- The look's neck turn and its limits are a rewrite design, not the event look's formula: the event look sets the look bone's Y toward an angle pair; applied to a point on field bodies whose idle motions pitch the head, it tipped heads backwards.
- `once` stays per install: the save is the game's own image with no room for a mod's flags.
- The sound delay is the event player's own rule; at 60 FPS it is 0, so no difference was heard or measured.

### Verdict

PASS for the four first-tier items and look-at and the Theater picture at build, check and unattended-run level; play by a person NOT RUN.

### Next

A curve view and depth of field in Mythril Studio (`Command::Focus` in the game), ready-made scenes; an effect element's own sound in made scenes.
