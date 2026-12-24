# T645 — Spell effects follow the object they were started with (its motion, gone, hidden, stopped), the camera events' Tag callback with tag 0's fade, the map's effects hidden with their sounds muted

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #156 (the enemy script engine's
remaining gaps). Gate: development of the enemy script engine, effects and camera events in the test room; no final
gate is inferred. Prerequisites: T624 (motion effect list, actor elements' motion end, the black-tint stop, the
overlays' tags 1 and 2), T206 / T209 (boss framework, overlays), T296 (element motion end), T132 (spell effects),
T171-T179 / T561 (world map events and effects), T610 (motion sounds). Build identity: detached worktree from local
`main` `e237e1c0`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255), validated each run;
the install was only read. Plain Ghidra 12.1.4 headless on T598's read-only project copy (`ghidra-kh2-t598`), no MCP.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t645\`
(`t645-notes.md`; decompiles `out\d1`..`out\d5`, disassembly `out\a1`, references `out\r1.txt`, `out\r2.txt`, operand
searches `out\f18c.txt`, `out\f124*.txt`, `out\f125.txt`, `out\or124.txt`; logs `logs\`). Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t645\` (`magic-a`, `phit-a`, `seph-a`, `seph-low`, each
with its `.jsonl`, `.out.txt`, `.err.txt`; `runs.txt`, `run-tours.ps1`; `camera-event-tags.txt`; `cargo-test.txt`,
`clippy.txt`, `build-release.txt`; the build in `bin-after`).

## What the executable does

- **An element keeps the object it was started with.** FUN_1402c6b30 stores the object (its sixth argument) at +0x50
  of every element record it makes, bound (flag 1) or not; +0x70 keeps the record's state (bit 0 bound, bit 4 let go,
  bit 5 ended once). A bound element with flag 0x20 joins that object's motion list (FUN_1403c8000).
- **The bind step** (FUN_1402c5f70, each tick while the element is bound and not let go; skipped once a BindOnlyStart
  element has started): when the object is gone or withdrawn (FUN_1403ba720: out of the object list DAT_142a171c8, or
  +0x120 & 0x10080000) the element is let go (+0x70 bit 4) and no longer follows; otherwise it takes the object's
  stop (FUN_1403baad0 -> FUN_1402be1c0, +0xc bit 22) and hidden bit (+0x124 bit 7 -> FUN_1402bebb0 / FUN_1402bea70,
  +0xc bit 23) and its bone matrix.
- **The end** (FUN_1402c58f0's tail, any element with an object): let go with flag 0x200, it ends; otherwise it ends
  when its object's next motion marked it (+0xc bit 25, FUN_1403c7300), or with flag 0x400 when the object is gone or
  withdrawn, its motion is in range 0x27 (+0x18c bit 29) or +0x124 bit 10 is set. FUN_1402c7300 ends it once: flag
  0x80 its loop (FUN_1402be8f0), 0x40 a fade (FUN_1402be6a0), else it stays. +0x124 bit 10 is set only by one class's
  method (FUN_1403ef610, OR 0x700; its pair FUN_1403ef620 clears it), next to the weapon object's code.
- **The element's sound** (FUN_1402c58f0): a playing request follows the element (FUN_1401deee0) while the element
  is drawn and not stopped (FUN_1402be840, FUN_1402be7b0); otherwise it is muted for the frame (FUN_1401df020: request
  +0x28 bit 3, which the next move clears).
- **Tag 0.** FUN_1403ac630's tag 0 calls FUN_140156ce0(FUN_140156dc0(), 0xf, 0) when the current camera event
  record's word has bit 3: the screen fades out to black over n = 15 (FUN_140156d00: 30 units). Only FUN_1403fb000's
  third argument sets that bit, and of its five callers only FUN_1403a41e0 (the mission's end) passes one: for the
  kind-2 overlay when an area entry answers the end's code, the code is not 0x10 or 0x9c and the mission record's +4
  has bit 0x40.
- **Which camera events carry tags** (the `camera_event_tags` census over 00battle.bin, every object's archive, the
  area archives and the mission BARs): the game over's death event (tag 1 at frame 0), B_EX170_LAST's entry 11 (tag
  2), F_BB100's entry 0a (tag 0 at frame 65, an object camera, so without bit 3), and the missions' overlays (tag 1
  at frame 0 in the start overlays; tag 0 at frame 13 or 65 or tag 2 at frame 25 or 22 in the kind-2 overlays). No
  chest, Mickey or area event carries one.
- **The full-screen layer** is the world map's event widgets (DAT_140bf2ac8 +0x50, worldmap::ObjWidget): the first
  widget runs FUN_1401625f0 (FUN_14038ee70, op 0x102) and the last one going runs FUN_140162460 (FUN_14038f1f0 for op
  0x10d, FUN_14038f150 for op 0x112 and the event's end), the same pair the field's black tint runs.

## Changes

- `test_room::bound_object` (new): `Held` (what an element reads of its object: motion key, hidden, stopped, range
  0x27), `Bound` (the record's side: motion list, let go, ended, hidden, stopped) and `Bound::step`, the bind step and
  the end with their flags, and the frame's mute.
- `spell_fx`: every element started with an object (`pax_start_bind`'s anchor) keeps a `Bound`. Sora (his action
  start and action), party members (their motion controller's start count; withdrawn while a form or the summon
  holds them), the summon (its script's motion serial, class hide, stops and range 0x27), battle actors (the same,
  from `Game::actor_held`, which `enemy_motion_fx::scan` fills and `forget_actor` / the cleanup clear) and the other
  Soras (their own action) now end the element at their next motion; a gone object lets the element go (it stays
  where it was; flag 0x200 ends it); flag 0x400 ends it with a gone object or range 0x27; a hidden object's element is
  not drawn; the sound of a hidden or stopped object's element is muted. Logged as `spell_effect_motion_end`,
  `spell_effect_object_end`, `spell_effect_let_go`. This replaces T624's actor-only motion end.
- `audio::Mixer::mute`: a voice plays on silent until unmuted. `Game::sound_mute`: requests muted this frame, applied
  before the follows (which unmute).
- `drive_fx`: a hidden element's followed sound (the map's elements at a black tint) is muted instead of followed.
- `world_map::effects`: `Effects::hide_map` hides the map's elements (stepped, not drawn) and mutes their sounds while
  the event's widgets are up, and shows them again when the last goes (`effects_tick` against `Scene::shown`); logged as
  `map_fx_hidden`.
- `boss`: `tag_call` (FUN_1403ac630's choice), `Overlay::screen_request` (the record's bit 3) set on the kind-2
  overlay by `end_mission` as FUN_1403a41e0 does; tag 0 with it fades the screen to black over n = 15 (logged
  `overlay_screen_fade`). `Overlay::follow` (Mickey's events) passes its tags through the same callback: tag 1
  re-bases on Sora, tag 2 on the dead boss, or leaves the base where it is with none.
- `data` example `camera_event_tags`: the census above.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (`cargo-test.txt`, 36 test binaries, none failed), `cargo build --locked --release -p main` | PASS |
| Unit tests (generated data): `a_bound_listed_element_ends_once_with_its_objects_next_motion`, `a_gone_object_lets_its_element_go_and_0x200_ends_it`, `flag_0x400_ends_with_a_gone_object_or_a_cut_motion_bound_or_not`, `a_hidden_or_stopped_object_hides_its_bound_element_and_mutes_it`, `every_object_an_element_is_bound_to_reads_its_own_motion`, `a_muted_voice_plays_on_silent_and_sounds_again`, `tag_0_fades_only_with_the_records_bit_3`, `an_objects_event_follows_its_object_until_a_tag_rebases_it`, and T624's overlay tag test | PASS |
| `camera_event_tags` census over the install | PASS: 137 tag lines; findings above |
| Release `--magic-tour` (`magic-a`, arena-07, 275 s, exit 0) | PASS: 503 spell elements; one Keyblade glow of Blizzard (flags 0x2a1, bound to Sora) started at tick 9867 in the cast and ended at tick 9903 as Sora's attack started at 9902 (`spell_effect_motion_end`, Release). The other listed glows ended through their scripts before Sora's next action. No element was let go |
| Release `--party-hit-tour` (`phit-a`, 160 s, exit 0) | PASS: 93 party hits; no spell element of the run is bound to a member with flag 0x20, so nothing ended by a member's motion; no element let go |
| Release `--sephiroth-tour` (`seph-a`, default 7200 ticks, 129 s, exit 0) | PASS: five of his elements (anchor Actor(1), flags with 0x20 and 0x40) end with his next motion (ticks 1099, 4024, 5625, 5717, 7200) |
| Release `--sephiroth-tour` with `KH2RW_SEPH_TOUR_END=2400`, `KH2RW_SEPH_TOUR_LOW=400` (`seph-low`, 57 s) against T624's `seph-after` / `seph-final` | PASS: the same as T624's `seph-after`: hits on him at 465..869, the element ending with his motion at 467, death and the end (code 0x10, so no screen request) at 870, tags 1 / 2 / 1 at 870 / 919 / 1015, the clear at 1057 |
| The world map's hidden map elements and their muted sounds in a run | NOT RUN: no tour opens a world map event with widgets |
| Tag 0's fade in a run | NOT RUN: no tour ends a mission whose end an area entry answers with the record's bit 0x40 |
| A hidden, stopped or gone object's element in a run | NOT RUN: none happened in the runs above |
| Against the installed game | NOT RUN |

`docs/progress/coverage.json` is unchanged: no function became a complete, qualified decompilation and nothing was
compared with the installed game.

## Uncertainty

- [I] A script's class hide (1:133 / 1:134) is taken as +0x124 bit 7; the class method it calls (vtable +0x80) was not
  read. The summon's and actors' hidden bit comes from it.
- [I] Sora and the other Soras are never hidden, stopped or in range 0x27 for this rule; members are never hidden or
  stopped here. Sora's "motion" is his action start, as `drive_fx` already uses for his own elements.
- An element started without an object here (`pax_start`, no anchor) carries the script's own object in the exe; the
  flag 0x400 end does not reach it.
- The stopped bit only mutes the element's sound here; whether the element's own step pauses (+0xc bit 22) is not
  traced. FUN_1402beba0's argument (+0x7b8 & 0x140) is not traced.
- [I] Tag 0's black is let go as the end's signal goes out (the entry's event draws its own fades in the event
  player here); the exe's hand-over is through the event player's own fade (FUN_140156dc0) and was not read further.
  The fade only arms with the story's entries switched on (`story_events::enabled`), since without them nothing would
  take the black over.
- The drive presenter's elements bound to members or actors (`drive_fx`) do not take this rule yet.
- The map's group objects and map-model flags of FUN_1401625f0 / FUN_140162460 are still not traced.
- The F_* gimmicks: objentry types 8, 13 and 23 enter the catalog only for boss fights
  (`enemy_battle::fight_objects`); spawning them in field rooms needs the gimmick scripts' untranslated natives (T306's
  census) first, so it was left out of this pass.

## Verdict

PASS for the change: spell elements now take FUN_1402c5f70 / FUN_1402c58f0's rules for the object they were started
with (Sora, members, the summon, battle actors, other Soras), the map elements' sounds are muted while hidden in the
field and on the world map, and tag 0 follows FUN_1403ac630 with the record bit FUN_1403a41e0 sets; unit tests and the
census cover them, the magic and Sephiroth tours show the motion end for Sora and an actor and are otherwise unchanged.
The F_* gimmicks were not taken on (not contained in this pass). Nothing is compared with the installed game.

## Next

#156: the F_* gimmicks as spawned objects in the field; the drive presenter's bound elements; the black stop's group
and map-model flags; a run that puts an attack ray on an object mesh (the Groundshaker).
