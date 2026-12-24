# T755 — Move builder round 2: spells in the test room, following effects, projectiles, variants, game moves, sounds, camera, real-input checks, design pass

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. Ask (owner, through the coordinator): the ability, attack and magic builder in the style
of another game's skill builder (3D space, preset effects dragged to points, hitboxes, sounds, a video-editor
timeline) with the design-engineering rules for motion; close nine gaps left by T754 in order, each committed in a
working state, and label what cannot reach the game. Gate: none advanced; rewrite design (the original has no such
tool). Prerequisites: T754. Build identity: branch `wip/creation-flow` from `b8bedcdd`, package 0.1.2, Rust 1.99.0.
Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: the session's scratch folder `r7/` (Studio scripts `spell1`, `follow`, `shot`,
`variants`, `gamemove`, `gameatk`, `camera`, `keys`, `wheel`, `layout`, `slow`, `slow2`, `slow3` with their pictures
and logs; the scratch mods dirs `game-*` and `mods-*`; `clip.ps1`, `keys-copied-code.txt`, `keys-pasted-code.txt`;
`idle.ps1`, `idle-cpu.txt`, `idle-gpu.txt`) and the test-room output folder (`spell1`, `follow1`, `shot1`, `var1`,
`var2`, `gamemove1`, `gal1`, `cam1`: captures, `.jsonl` logs, `.err`).

## Changes (commits 9ccbb1b9..6de55246)

1. **A spell's timeline in the game.** A spell recipe may hold `hits`, `effects`, `sounds`, `movement`, `rules`,
   `camera` and `programs`. When it has any, `magic_room::request` starts the move runner's run of it from the
   cast's start (`move_runner::cast`) and neither the copied program's cast effect nor its release runs. Hits use
   the spell's own copy of its program's first attack row (a hit without a shape is a sphere in front); sounds are
   played by the runner (the cast motion is shared); cannot-be-hurt windows set Sora's invulnerability; pushes as
   for attacks. Spells without a timeline cast as before.
2. **Effects follow their anchor.** `effects[].stay: true` keeps the old behaviour; by default the runner moves the
   effect every tick (a drive_fx `Bullet` anchor whose place is `move_runner::point`), and the Studio preview places
   it every frame. Inspector row "While it plays".
3. **Projectiles.** `hits[].shape.travel { speed, direction, homing }`: `data::creations::Travel::step` (shared by
   runner and stage) flies the volume a frame at a time over its window, turning toward the locked target (else the
   room's enemy); an attack's flying hits keep flying after its motion ends (runner "tails"). An effect `at: "hit N"`
   rides it. Presets Projectile and Homing shot; the stage draws the path (line, dots every 6 frames, arrow);
   inspector rows Speed, Direction, Homing. The runner's attack keys moved to `0x6d << 56` (they shared the spells'
   `1 << 62`).
4. **Attack variants.** Tabs above the timeline (Ground, Air, named) with + Air / + Variant; each variant is its own
   recipe (`variant_of`, `variant`). Conditions: `when.air`, `finisher`, `distance`, `target` (record kind 1) reach
   the game's record; `drive_form`, `drive_at_least`, `hp_below`, `mp_at_least` become `data::creations::Gate`,
   which the runner checks before Sora's tick and `ptya::State::blocked` (`Player::blocked_records`) holds back;
   `held` is preview only. "Goes ahead of" explains replacing a ground (`ground-5`) or air (`air-2`) combo hit.
5. **Game moves.** The Moves tab lists Sora's attacks (an ability takes that attack's animation and Keyblade hits,
   each a copy of its row, from frame 0) and the game's spells (a spell gets a `programs` clip on the Animation lane;
   `magic_room::tick` starts that program with its tier's record and row at the clip's frame).
6. **Sounds and hits.** A sound with `volume`, `start`, `fade_in`, `fade_out` or `cut` is played by the runner
   through the mixer's gain and fades (start cut from the decoded clip, stop faded at the clip's end); the Studio
   preview plays the same shaping. `enemy_battle_hits` takes the runner's volumes and a flying hit's direction, so
   shaped hits and projectiles hit gallery enemies. No box shape (the game's test takes spheres and ovals only).
7. **Camera track.** `camera[] { kind: look | shake, strength }` (`MoveCamera::at`: look eased in/out over 8
   frames, shake fading over its window); the runner sums them into `Game::move_camera`, the test room's follow
   camera turns toward the locked target and shakes; the preview does the same with the dummy. Seventh track.
8. **Real input in scripts.** `key:` writes the OS's own keyboard messages, `wheel:` a wheel turn with the mouse
   held at a builder place; `build:pastecode` presses Paste code (the Windows clipboard through PowerShell, as the
   button does).
9. **Design pass.** After a key press eases and tweens jump to their end (nothing keyboard-triggered animates) until
   the mouse moves or presses; the toast enters in 220 ms on cubic-bezier(0.23,1,0.32,1) with an 8 px rise and fade,
   leaves in 150 ms, and only fades with reduced motion; lanes shrink (28 to 18 px) so seven tracks fit at 1280x720;
   overlapping clips share a lane in rows; a narrow window's short palette drops its hint; Copy code says so in a
   toast; a debug time scale (`KH2RW_STUDIO_TIME_SCALE`, `timescale:`) slows the Studio clock with script steps kept
   in real time.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`; `cargo clippy -p main -p creator -p data -p player --all-targets --locked -- -D warnings` after each commit (one commit, abaf49b4, was made before its clippy finding `manual_is_multiple_of` was fixed; the fix is in 297b0d89) | PASS |
| Tests: `recipe::a_spell_timeline_reads_and_old_spells_have_none` (with follow/stay and programs), `recipe::attack_conditions_read_as_record_kind_and_gates`, `creations::a_flying_hit_flies_and_homes`, `creations::camera_windows_ease_and_fade`, `creations::move_sounds_and_rules_become_body_triggers` | PASS |
| 1. Magic tour, `KH2RW_TOUR_CREATED=1` (`spell1`): cast of created spell 6 at tick 100 with `timeline: true`; `move_spell_cast`; rule invulnerable at frame 0; FIRE_2 effect at the hand at tick 104; pushes ticks 110-121; `spell_release` 120 with no program; sphere volume row 2066 at tick 124 hit the Shadow (`hit`, 124); sound 500053 as `move_se` at 124; `move_spell_end` 155 | PASS |
| 2. Growth tour (`follow1`): FIRE_1 element 0 on the hand, `follow: true`; `move_follow` places every 8 ticks moving with the hand (e.g. (-48,105,270) at 408, (-141,188,269) at 416, (-157,50,292) at 424); Studio stage at frames 12/30/44 | PASS |
| 3. Growth tour (`shot1`): homing hit (speed 8, homing 0.2) turned from Sora's facing back to the Shadow and hit it with row 2067 at tick 432; flew on after the motion ended to frame 90; the riding effect followed; straight projectile flew its line | PASS |
| 4. Growth tour (`var1`): base Ground at 400 (motion 212), Air variant (`like air-2`) at 575 in the air (motion 210), "Variant 2" with `hp_below 30` held back (`move_gates` blocked [61], HP 20/20); `var2` with `mp_at_least 50` (MP 100): the variant was chosen at 400 (motion 211) | PASS |
| 5. Magic tour (`gamemove1`): Thunder tier 1 program started at frame 30 of the created spell's timeline (`move_program` 130, `program_start` 131, THUNDER_1 effects and sound 127 seen, the bolt in capture 1); an ability given `ground-1` took its animation and hit (recipe) | PASS (the bolt's hit on the Shadow not seen in 230 ticks) |
| 6. Enemy combat tour (`gal1`, three gallery actors): ring volume row 2067 hit actor 1 at 779 and actor 3 at 902; shaped sound gain 0.5, start 0.05 s, fade in 6, faded out at its clip end (`move_sound_fade_out` 795, 915) | PASS (two gallery types and the room's Shadow; each enemy type one by one NOT RUN) |
| 7. Growth tour (`cam1`): `move_camera` look 0.16 → 1.0 → 0, shake (8.5, 6.7) at 420 fading; capture at 414 centred on the Shadow; Studio stage at frames 2/14/22 | PASS |
| 8. Studio `keys` and `wheel`: Ctrl+D 1→2 effects, Ctrl+C/Ctrl+V → 3, Delete → 2, Home → frame 0, Right x3 → 3, End → 48, Space plays, Ctrl+wheel zoomed about the mouse (span ~60 → ~33), wheel scrolled; Copy code put `KH2MOVE1.…` on the Windows clipboard (`keys-copied-code.txt`), a changed code set there by PowerShell was taken by Paste code (the recipe gained the push [0,0,333]) | PASS |
| 9. Quarter speed and slower (`slow3`, scale 0.05): the toast seen part way in (faded, lower) and settled; layout at 1280x720 and 1100x760 (`layout`) | PASS; the toast's exit was not caught in a picture (timing), checked in code |
| Idle (debug build, 1600x900, `idle.ps1`, CPU per core-share, GPU engine sum for the pid): home 0.05% CPU / 0.12% GPU (a second home-only run; the first run's home window, which began right after start-up, read 0.24% / 0.12%); Move stage paused 0.03% / 0.17%; Move stage playing 4.7% / 4.3% (T754: home 0.08% / 0.02%, paused 0.14% / 0.03%, playing 4.2% / 2.3%) | PASS for CPU near zero at rest; GPU at rest a little higher than T754's reading (0.1-0.2%), playing GPU higher (4.3% against 2.3%), cause not traced |
| Sounds heard by a person; Windows' own reduce-motion setting toggled by hand | NOT RUN |

## Uncertainty and what is not built

- Button held as a condition: preview only (the attack command starts on the press). Box hitboxes: not in the
  palette (the game's attack test takes spheres and ovals). A game attack placed later than an ability's frame 0:
  not possible (one motion per attack); the drop replaces the animation from its start.
- A spell's Next press and Can act rules: preview only (a cast has no combo window of its own).
- A spell's hits all use its program's first own row; per-hit power on a spell is not shown.
- Hits were tested on the room's Shadow and two gallery enemies of the default combat tour, not every type one by
  one (the code path is the shared list for all).
- Following effects ignore the element's own offset in its file (as the World anchor did).
- The Studio's tab strip reads the recipe folder each drawn frame (small; idle draws are rare).

Verdict: PASS for the checks above; NOT RUN rows stay open. Next: each enemy type through the roster tour with a
shaped move; a held-button carrier; per-hit rows for spells.

## Follow-up: "no hit timing to model on" and the Test/Play/Check sweep (2026-11-21)

Owner report: Play on a new ability (animation 67, like `ground-5`, one Keyblade hit like `upper-slash`) stopped with
"the weapon's motion has no hit timing to model on (expected ... see: kh2create list ...)". Cause:
`data::creations::retime_hits` modelled the new hit windows on the copied weapon slot's trigger table, and Sora's
weapon slot for animation 67 has none. Changes:

1. **A weapon slot without triggers takes the timeline's hits.** `retime_hits` makes a trigger table when the slot has
   none (as the body side already did); a window's attack shape is the copied slot's first old window's, else the
   shape of the swing the hit is `like` (`hit_source`, any of the weapon set's windows of that row), else the set's
   first Keyblade window. A weapon set with no motion at the animation's number (bodies 54, 133, 139) holds the
   Keyblade in the hand as the first hit's swing holds it, for the body's length (at the move's speed).
2. **Problems name their part.** `creator::kit::built_problem` maps building errors to the recipe field
   (`animation`, `speed`, `like`, `hits[i].like`, `sounds`, `imported_animation`); `timeline_problem` checks each
   effect's file is one of the game's effect files with that part, and a sound's number against its bank (plain
   `se/*.scd` files). The check reads an attack's imported animation from the mod folder
   (`recipe::imported_clip`, shared with the game's loader) so a bad import is found before Play.
3. **In the builder, at the clip.** `builder::plain` turns a problem into a plain sentence (no field paths, file
   paths, `kh2create list` hints or reader wording); the background check, Play, Reload, Check the project and
   Share's Export use it (error cards name the recipe, not its file). A problem in the open move (or one of its
   variants, which is opened) outlines its clip on the timeline with the sentence beside it, chooses the clip and puts
   the sentence at the top of the inspector, and Play stops there with a toast. Clips that play only in the preview
   are drawn fainter with the reason as their tooltip and in the inspector: a sound whose bank the test room does not
   load; a spell's Next press and Can act rules. Export now runs the project check first.
4. Smaller: `"imported_animation": null` no longer labels the Animation clip "Your own animation"; the preview's
   effect-mesh layer is set with `try_insert` (one Studio run panicked when an effect mesh was despawned in the same
   frame; seen once, not reproduced in four more runs).

| Check | Result |
| --- | --- |
| `a_weapon_slot_without_triggers_takes_the_timeline_hit` (synthetic weapon set: slot with no trigger entry + timeline hit → window 24..40, new row, shape of the `like` swing) | PASS |
| `kh2create check` on a copy of the owner's project | PASS ("The mod is good"; before: the error above) |
| Sweep, `kh2create check` against the install: all 80 pickable animations + the 37 game attacks as animation (118 recipes); 80 animations x speed 1.5 and 0.5 with every hit, sound, rule, camera, push and effect preset kind (160); 36 spell recipes (6 kinds x 3 tiers, with and without timelines); typed animation numbers 0-299 not in the picker (220) | PASS: 0 failures except a recipe with no hits (stopped, "A move needs one to eight hits") and typed numbers whose body motion is empty (217, stopped at the Animation clip); before the fix 50 of the 118 failed with this error |
| Every palette effect file (38) with no part / part 0 / part 52, every sound bank file (432) with sounds 0 / 3 / 400 (throwaway test, not committed) | PASS: all files read; parts past a file's end and sounds past a bank's end are stopped with a plain message |
| Growth tour, owner's Key Flash unchanged (`keyflash1`, `keyflash2`): motion 211 at ticks 400 and 470, sounds 500058 / shaped 500011, both effects, camera shake, push, rules; first press whiffs (Sora faces away from the Shadow in this tour); second press's Keyblade window hit the Shadow with the new row 2067 at tick 493 (`hit`, combo 2, Blow, dead); Air variant motion 210 at 575 | PASS |
| Same with the hit given a ring shape (`keyflash-ring`): volume row 2067 at 423, `hit` at 427 | PASS |
| Studio (private scratch `r8/`): the owner's project opened, Check the project → "every part reads right", no mark; a copy with effect 2 part 999 → clip outlined with "Effect 2 shows part 999, but its file has 57 parts (0 to 56). Pick another part in the inspector.", Play (F5) stops there with the clip chosen | PASS |
| Imported animations through the new check: owner's project has no import in its recipes; a bad import path checked only by reading the code path | NOT RUN |
| Full test suite (by instruction) | NOT RUN |

Verdict: PASS for the rows above; NOT RUN rows stay open. The owner's project needs no change: reopen it and press
Play.
