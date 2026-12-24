# T624 — The motion's switched-off effects, effects ending with an actor's next motion, the map effects at a black tint, the attack ray through object meshes, the overlays' callback tags

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #156 (the enemy script engine's
Sephiroth leftovers). Gate: development of the enemy script engine, effects and hits in the test room; no final gate is
inferred. Prerequisites: T206 / T209 (boss framework, overlays), T222 / T402 (map hit record, attack ray), T224 / T598
(tracked boss effects, map tint), T296 (element motion end), T421 / T597 (object meshes, riding). Build identity:
detached worktree from local `main` `36b316ef`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build
15194255), validated each run; the install was only read. Plain Ghidra 12.1.4 headless on T598's read-only project
copy (`ghidra-kh2-t598`), no MCP.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t624\`
(`t624-notes.md`; decompiles `out\d1`..`out\d10`, disassembly `out\a2`, `out\a9`, references `out\r1`..`out\r9`,
constants `out\dd7.txt`, operand searches `out\f800000.txt`, `out\f1b8.txt`; logs `logs\`). Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t624\` (`seph-before`, `seph-after`, `seph-final`, each with its
`.jsonl`, `.out.txt`, `.err.txt`; `cargo-test.txt`, `build-release.txt`; the builds in `before-exe`, `bin-after`,
`bin-final`).

## What the executable does

- **The motion's switched-off effects.** The motion controller (obj+0x158) keeps 16 effect ids at +0x1b8, -1 when free.
  `obj_motion_disable_anmatr_effect` (1:270, FUN_14042d3e0 -> FUN_1403c7280) adds an id: nothing if it is listed,
  else it takes the last free slot. `obj_motion_enable_anmatr_effect` (1:271, FUN_14042d410 -> FUN_1403c72c0) frees
  the first slot holding it. Frame trigger 1 (FUN_14040dd70 case 1, also FUN_14040e620) asks FUN_1403c7db0 first: a
  listed id starts no element and gives the script no trigger 0x10. A new motion leaves the list alone. Three
  installed models' scripts call these traps (the trap census).
- **Elements that end with the next motion.** FUN_1402c6b30 puts a bound element (flag 1) with flag 0x20 on the motion
  list of the object it is bound to (FUN_1403c8000 on obj+0x158; FUN_1403b6670 passes that object). The next motion
  start (FUN_1403c7300) marks every listed element (+0xc bit 25); FUN_1402c58f0 then calls FUN_1402c7300 once: flag
  0x80 ends its loop (FUN_1402be8f0), flag 0x40 fades it (FUN_1402be6a0), else it stays. This holds for any object,
  battle actors included.
- **The map effects at a black tint.** FUN_1403f7040's latch (DAT_142ae7660): the tint turning black calls
  FUN_1401625f0 once, which sets +0xc bit 23 (FUN_1402bebb0) on every live element of the map's container; the tint
  leaving black calls FUN_140162460, which clears it (FUN_1402bea70). Bit 23 keeps an element out of the draw pass
  (FUN_1402bd830) and mutes its sound (FUN_1402be7b0 -> FUN_1401df020); it is still stepped. The two routines also
  switch flags on the map's group objects (FUN_14016ecb0 / FUN_14016f400) and on two of the map model's parts
  (FUN_1401893f0 / FUN_140189960); what those flags do is not traced. The same pair runs when the first full-screen
  layer opens and the last one closes (FUN_14038ee70 / FUN_14038f150).
- **The attack ray.** FUN_14040c2b0 with mask bit 16 calls FUN_140171090 with the mask's low 16 bits as the class
  (`MOVZX EAX, SI`) and the record's +0x18 as the collider out; without bit 16 it sets +0x18 to 0 and calls
  FUN_140171350, which tries the map alone. FUN_140171090 first runs FUN_140163fc0 over the object-mesh list
  (DAT_140abccc0): every mesh that is switched on and whose matrix rows each have a squared length of at least 0.01
  (FUN_140173ef0, DAT_1406239d8) is tried with the polygon filter cleared; a hit shortens the segment and names the
  mesh. The map is tried last on what is left; if it crosses, it wins and the collider is 0. The record's normal
  (FUN_14040c3c0) and surface (FUN_14040c380) come from the named mesh's polygon through its matrix (FUN_140173500,
  FUN_140173300). The Keyblade volume's environment test (FUN_1403d0bb0, class 4) uses the same FUN_140171090, and its
  spark (FUN_1403d1960) reads the mesh's normal and surface.
- **Who installs the Tag 0–99 callback.** DAT_140b651d8 is written only by the event start FUN_1402cc4b0 (its fifth
  argument). Its two callers, FUN_1403ad2d0 and FUN_1403ac350, both pass FUN_1403ac630. FUN_1403ad2d0 is called by the
  mission start overlay (FUN_1403fb000), Mickey's arrival (FUN_1403fc7a0), an object's named camera event
  (FUN_1403d8cf0) and the object camera event (FUN_1403db2f0); FUN_1403ac350 by the area's event records
  (FUN_1403f60d0, FUN_1403f6280). FUN_1403ac630(tag): 1 bases the event on Sora (FUN_140406bc0 state 3 for camera
  type 2, else 2), 2 on the dead boss (state 4), 0 makes a screen request (FUN_140156ce0) when the event's flags have
  bit 3; then FUN_140406a90 updates the base.

## Changes

- `enemy::traps::motion_effect` (new): the list (`add`, `remove`, `listed`) and traps 1:270 / 1:271 (they used to be
  forwarded as services nobody handled). `Sysobj::motion_effect_off`. `Object::carry_out_motion_effects` skips a
  listed frame-trigger-1 effect (no `MotionEffect`, no trigger 0x10).
- `spell_fx`: an element started bound to a battle actor (`Anchor::Actor`) with flags 0x21 remembers the actor's
  motion serial (`actor_scan`); when the actor's motion changes it ends as its flags say (`drive_fx::MotionEnd`, now
  `pub(super)`), logged as `spell_effect_motion_end`.
- `drive_fx`: `map_black_switch` (the latch); the map's live elements are hidden at the black turn and shown at the
  turn back (`Running::hidden`; a hidden element is stepped, not drawn), logged as `map_fx_black`.
- `collision::World::attack_ray_class` (the attack ray for any class). `area::attack_line` (new):
  `MapWorld::attack_line` (meshes, then the map, with the mesh's token), `collider_normal`, `collider_surface`;
  `MapWorld::attack_hit` (the Keyblade's wall test) goes through it.
- `enemy::env::Env::line_hit_collider`, `collider_normal`, `collider_surface`; 6:51 writes the collider into the
  record (+0x18), 6:52 and 6:55 read the mesh's polygon when it names one. The script brain's and the free-point
  search's envs answer bit-16 queries with `attack_line` and the mask's low 16 bits as the class (it was class 4
  always).
- `boss::Overlay`: its Tag records below 100 (`tags`, `pass_tags`); tag 1 and tag 2 pick Sora or the dead boss as the
  base and take its matrix again; before a tag the overlay keeps its kind's base. Logged as `overlay_tag`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (`cargo-test.txt`), `cargo build --locked --release -p main` | PASS |
| Unit tests (generated data): `an_id_takes_the_last_free_slot_once_and_leaves_its_first_slot`, `the_traps_switch_the_objects_own_list`, `a_switched_off_motion_effect_starts_nothing`, `only_a_bound_motion_element_of_a_battle_actor_ends_with_its_motion`, `the_map_effects_stop_once_at_black_and_restart_once_after`, `the_attack_ray_meets_an_object_mesh_before_the_map_and_reads_its_polygon`, `a_switched_off_or_collapsed_mesh_is_not_tried`, `an_overlays_callback_tags_pick_its_base_once_each_as_its_frame_passes_them` | PASS |
| `--sephiroth-tour` (`boss-seph-01.json`), 2400 ticks, HP 30 at tick 400; release before (`seph-before`, the build of the T620 tree), after (`seph-after`) and final (`seph-final`, with the base's matrix taken again at each tag) | PASS: exit 0 each, about 56 s. Before and after: the same 6 hits on him and 4 on made objects at the same ticks, death at tick 869–870, mission clear at 1057. After: one boss element (element 53, flags 0x10061, started at tick 461) ends with his next motion at tick 467 (`spell_effect_motion_end`); the boss overlay passes tag 1 at frame 0 and tag 2 at frame 25, the clear overlay tag 1 at frame 0 (`overlay_tag`), so the boss overlay's first 25 event frames are now based on Sora (base heading 0.62, Sora's) where they were on the dead boss (-2.26). Final: the run started 10 ticks later on a loaded machine (128 hitches against 9) and the boss took another action at tick 449, so element 53 was not started; hits, death (880), the three tags at the same event frames and the clear (1067) follow the same order |
| The motion's switched-off list in a run | NOT RUN: Sephiroth's script does not call 1:270 / 1:271; no tour of the three models that do |
| The black tint in a run | NOT RUN: no toured area turns its tint black |
| The attack ray against an object mesh in a run | NOT RUN: no tour has a script attack-ray query or a Keyblade swing reach a placed object mesh; unit-tested only |
| Against the installed game | NOT RUN |

`docs/progress/coverage.json` is unchanged: no function became a complete, qualified decompilation and nothing was
compared with the installed game.

## Uncertainty

- [I] Before the first tag 1 / 2 (or in an overlay without one) the overlay keeps the base its kind had (Sora for the
  start and clear overlays, the dead boss for the boss overlay). Tag 0's screen request (FUN_140156ce0) is not done.
  The overlays outside the mission (game over, Mickey, chests, object cameras) do not read their tags yet.
- [I] An element of a battle actor that is no longer scanned is left to the owner's own cleanup; the executable's
  flags 0x200 / 0x400 branch for a gone or hidden object is not done. Elements bound to Sora, members, the summon or
  rivals in `spell_fx` do not yet end with their object's motion (Sora's own Drive and kit elements already do, in
  `drive_fx`).
- The black stop hides the map elements only. Their sounds are not muted, and the group-object and map-part flags of
  FUN_1401625f0 / FUN_140162460 are not traced or done; the full-screen-layer callers are not done.
- A bit-16 query now uses its own class where it used class 4 for every mask; a script passing another class sees
  other polygons. The masks the installed scripts pass with bit 16 were not counted.
- With the list full, the executable writes one word before it; here the id is dropped.

## Verdict

PASS for the change: the motion's effect list, the actor elements' motion end, the black-tint stop of the map elements,
the attack ray through object meshes with the record's collider, and the overlays' callback tags follow the
executable in unit tests; the Sephiroth tour shows the motion end and the tags and is otherwise unchanged. Nothing is
compared with the installed game.

## Next

#156: the F_* gimmicks as spawned objects; tag 0's screen request and the tags of the other camera events; the black
stop's other flags and the effect sounds' mute; a run that puts an attack ray on an object mesh (the Groundshaker).
