# T754 — Mythril Studio: move builder (stage, timeline, presets, nodes) and the test room's move runner

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. Ask (owner, through the coordinator): take the basic functions and node styles of a
skill builder of another game (a move is a timeline of nodes: Animation, Wait, Hitbox, Sound, Velocity, Visual...)
into Mythril Studio's ability, attack and magic building: a 3D stage with preset effects dragged onto points,
hitboxes edited in 3D, sounds, everything on a video-editor timeline; the design-engineering rules for motion and
press feedback; what reaches the game said honestly. Gate: none advanced; rewrite design (the original has no such
tool). Prerequisites: T748-T753. Build identity: branch `wip/creation-flow` from `7979a50b`, package 0.1.2, Rust
1.99.0. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: the session's scratch folder (`r6/`: Studio script runs `t1`..`t8`, `demo`,
`demo2`, `magic` with their pictures and logs, the scratch mods dirs, `idle.ps1` with `idle-cpu.txt` /
`idle-gpu.txt`) and the test-room output folder (`move1`, `move2`, `move-demo`, `move-demo2`: captures, `.jsonl`
logs, `.err`).

## Changes

- Recipes (`creator::recipe`, `data::creations`): an attack recipe may hold `effects` (file, element, frames,
  `at` caster/hand/tip/bone, offset, scale, tint), `sounds` (bank, sound, frames), `movement` (frames, push),
  `rules` (frames, kind invincible / next_press / can_act) and a hit `shape` (`at`, offset, radius, height). All
  optional; old recipes and `.kh2mod` files read as before.
- Into the game's own files: a move's sounds become frame trigger 8 `[bank, sound]` and its rules range triggers
  27 / 11 / 1 in the copied body motion (`with_move_triggers`, before the speed retime). A hit with a `shape` is not
  written as a weapon window.
- The test room's move runner (`test_room/move_runner.rs`): while Sora plays a created attack's motion it starts
  each effect file's elements at their frame where they were placed (`fx_styled`, World anchor, scale, tint, life),
  tests each shaped hit as a volume of its own with the hit's attack row (`combat_tick`'s list), and pushes Sora over
  each push window (eased out, `Player::push`, before collision). Log events `move_loaded`, `move_start`,
  `move_effect`, `move_volume`, `move_push`, `move_rule`.
- Studio (`creator_app/builder.rs`, `preview.rs`, `flow.rs`, `theme.rs`): Ability and Magic have one Move step in
  place of Effects / Animation / Hitboxes. Stage (preview with the Shadow as a target dummy, floor grid, side
  camera), timeline (six coloured tracks, ruler in seconds, playhead, Play/Space, Loop, 1x/½x/¼x, Fit, Ctrl+wheel
  zoom, wheel scroll, move and trim with snapping to frames, clip edges, the playhead and 0 (Alt: none) with a short
  guide line, a resisting start edge and a 160 ms settle, Ctrl/Shift multi-select, Delete, Ctrl+D, Ctrl+C/V,
  arrows, Home/End; the animation's end trims its speed), presets (Effects: Sora's and the Keyblade's own sets and
  every spell effect file; Sounds: the install's banks and the Keyblade's own bank 500; Hits: Keyblade swing, sphere
  at the tip, sphere in front, ring around, tall pillar; Moves: dash, hop, step back, cannot be hurt, next press, can
  act), drop on a bone / the blade tip / the floor or on a lane, click adds at the playhead; hitboxes drawn as
  see-through spheres and ovals (filled while active) with side and top handles and a draggable body, effects as
  marks, both following 1:1 and snapping to bones; inspector rows per clip with a reach line; Nodes view (cards in
  start order with Wait pills); Copy code / Paste code (`creator::moves`, `KH2MOVE1.` + URL-safe base64 JSON).
  Preview plays placed effects at their frames and the sounds the playhead passes (the rewrite's mixer, device let
  go after quiet seconds). A new ability starts with the Keyblade's whoosh (bank 500 #53) on its hit.
- Whole app: press feedback (0.97 in 100 ms, back in 160 ms, cubic-bezier(0.23,1,0.32,1); none with reduced
  motion) on buttons, chips, icon buttons, tabs, cards, nodes and inspector rows; a tooltip opens at once within
  0.5 s of another.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`; `cargo clippy -p main -p creator -p data --all-targets --locked -- -D warnings` | PASS |
| Tests `creator::moves::a_move_code_round_trips`, `recipe::move_builder_fields_read_and_old_recipes_still_do`, `creations::move_sounds_and_rules_become_body_triggers` | PASS |
| Studio scripts at 1600x900, 1920x1080 and 1100x760: drag a preset onto the hand bone, drop on lanes, resize and move a hitbox, select, zoom, nodes view, a spell's Move step | PASS (pictures in `r6/demo`, `r6/demo2`, `r6/magic`) |
| Test room, Studio-made move (`move-demo2`, growth tour, `KH2RW_EQUIP_CREATED`): motion 210 at tick 400; `move_rule` invulnerable true at frame 0; `move_push` moves Sora from (-159, 265) to (-74, 303) by tick 409; FIRE_1 started at tick 405 and seen in captures 1-3; sound 500053 played as `move_se`; the ring volume at tick 425 hit with row 2067 (`hit`, tick 425) | PASS |
| Hand-written recipe (`move2`): caster sphere hit with row 2066 at tick 428; sound 500003 as `move_se` at tick 410 | PASS |
| Idle (debug build, 1600x900): home 0.08% CPU / 0.02% GPU; Move stage playing 4.2% / 2.3%; Move stage paused 0.14% / 0.03% (T753: home 0.1%, step page playing 3.3% / 2.0%) | PASS |
| Studio script `drag`: an effect clip moved 9 frames on its lane ([6, 56] to [15, 65]); a sound clip pulled past the start settles at 0 ([0, 30]) | PASS |
| Keys (Space, arrows, Home/End, Delete, Ctrl+D/C/V) and the system clipboard of Copy code / Paste code (the script steps press no keys; the code itself round-trips in its test) | NOT RUN |
| Sound heard in the Studio preview and in the game (by a person) | NOT RUN |
| Each animation slowed 4x, Windows' own reduce-motion setting, keyboard-only use of the builder | NOT RUN |
| A spell's timeline in the game | NOT RUN (not built: preview only) |

## Uncertainty and what is not built

- Effects are started at their anchor's place at their first frame and stay there (the game's elements bound to a
  bone follow it; placed files do not). Spell `.mag` files hold many elements started together; one element is
  chosen by number only.
- Sounds play only where their bank is loaded (the test room: menu, Keyblade 500, Shadow 201, 999); volume is
  preview only (the trigger has none).
- The preview's push does not collide with the dummy; the game's does (body push).
- Not built: camera track, variants and conditions, projectiles, "game move" building blocks, a spell's timeline in
  the game, per-sound trim and fades, box hitboxes (the game tests spheres and ovals only), the shaped hits on
  enemies other than the room's Shadow (`enemy_battle_hits` is not given the runner's volumes).
- Opening the Sounds tab reads every bank's header once (a few seconds of one core in the background).

Verdict: PASS for the checks above; NOT RUN rows stay open. Next: run the volumes against gallery enemies, a
spell's own motion to carry its timeline, camera shake and look-at, variants with conditions, projectiles.
