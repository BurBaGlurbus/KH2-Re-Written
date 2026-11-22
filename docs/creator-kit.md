# Creator Kit (design)

A tool for making new things for the game, not only replacing files: attacks, abilities, spells and animations. It is
an addition of the rewrite. The original has no such tool, and nothing here is a claim about the original.

Status: on branch `wt/creator-tool`. **Built:** attack recipes (T736); the `kh2create` command with `new`,
`add attack`, `check`, `list attacks` and `pack`, with the guide it writes into each mod (T737); the ability that
unlocks an attack, `list abilities` and `preview` (T738); spell recipes, `add spell` and `list spells` (T739);
an attack's animation speed and `list animations` (T740); names in place of numbers in attack recipes (T741);
the window, `KH2RW Creator Kit.exe` (T742), laid out as a workspace with a timeline and "Test in game" (T743);
item and text recipes (T744); the window as Mythril Studio, `Mythril Studio.exe`, a mod maker (not a mod manager)
laid out with a ribbon, a sidebar, an Explorer, Properties and an Output (T744, follow-up of 2026-11-20); one
linear creation flow for thirteen kinds of thing, enemies, characters, Drives, limits, summons, maps, sounds and
cutscene plans among them (T748); new items, Keyblades and enemies, a made ability on a Keyblade, spells with their own pieces and tiers, a Drive cost (T749). **Plan:** sections marked **Plan** are not built; the build order at the end
says what comes next and why.

## Who it is for

- A person who wants a new attack without learning table layouts or hex ids.
- An AI assistant asked to "make me a spinning finisher": it must be able to do the whole job by editing text files
  and running commands whose answers it can read.

Both get the same three things: small plain files that describe a thing by name, a command that explains every
mistake in words, and a way to see the result in the game.

## How the game defines these things

Found by reading the rewrite's own code, which follows the installed game's data:

| Thing | Where it lives in the game's files | New ones need engine code? |
| --- | --- | --- |
| Which attack plays, and when | A `ptya` record in `00battle.bin`: distance and height bands to the target, ground or air, finisher or not, the animation's number, the ability that unlocks it (`source/game/player/src/ptya.rs`) | No |
| The animation | A slot of the character's motion set (`obj/P_EX100.mset`), four slots per animation number (`data::motion::motion_set_index`) | No |
| When it hits | Range trigger 10 on the same slot of the weapon's motion set: start frame, end frame, attack row id (`source/main/src/test_room/character_kit.rs`) | No |
| Damage, element, knockback | An `atkp` row in `00battle.bin` (`data::battle_tables::Attack`, written by `data::game_lists`) | No |
| The ability that unlocks it | An `item` row of type Ability in `03system.bin`, its name and help text in `msg/<language>/sys.bar` | No |
| A spell's row: cost, command, animations, effect file | `magc` in `00battle.bin`, `cmd` in `03system.bin` | No, for a variant of an existing spell |
| What a spell does once cast | Six behaviours written in code (`source/game/player/src/magic.rs`) | Yes, for a new behaviour |

So new attacks and abilities are data only. A new spell is data only while it reuses one of the six behaviours.

## A creation is a recipe

A mod made with the kit has a `create` folder beside `mod.json`:

```
my-mod/
  mod.json
  logo.png
  create/
    attacks/sky-breaker.json
    abilities/...
    magic/...
    animations/...
  CREATING.md        the guide for people and for an AI, written by `kh2create new`
```

A recipe holds no ids for the new thing. The attack recipe as built (`source/creator/src/recipe.rs`, schema in
every mod's `create/schemas/attack.schema.json`):

```json
{
  "name": "Sky Breaker",
  "for": "sora",
  "animation": "ground-finisher-1",
  "like": "ground-5",
  "when": { "air": false, "finisher": false, "distance": [0, 300] },
  "hits": [ { "frames": [23, 38], "like": "ground-finisher-1", "power": 400 } ],
  "unlock": { "ability": "Sky Breaker", "help": "A rising swing that hits hard.", "ap": 2 }
}
```

`animation`, `like` and a hit's `like` point at things the game already has, by name or by number, found with
`kh2create list attacks`. The names are the kit's own (`data::creations::attack_names`): an attack that needs an
ability is named after it (`guard-break`), the others by where they are used (`ground-5`, `air-finisher-2`). `unlock` makes a new action ability the attack needs: an item row of the ability kind modelled on the
game's first action ability, with a free ability bit (the installed game uses bits up to 198 of 256, so 57 are
left for all mods together), its name and help text added to every language's `sys.bar` under new message ids, and
its item put in the first free place of each of Sora's starting ability lists (`plrp`). Attacks of one mod that
name the same ability share it. **Plan:** element names,
animation speed, the height and angle bands, an ability given at a level or by a bonus instead of from the start,
and abilities that are not an attack's lock (stat boosts).

When the mod loads, the kit turns each recipe into the same kind of changes an OpenKH mod makes (`data::mod_files::Change`):
new rows in `ptya`, `atkp` and `item`, new messages, and new slots in the body's and the weapon's motion sets. It picks
ids that are free in the installed game, the same way every time, so a recipe never names one.

`"like"` copies every field of an existing row first; a recipe then changes only what it names. That keeps recipes
short and makes a wrong value hard to write.

## Animation

Built: `"speed"` on an attack recipe, and `kh2create list animations`.

A motion's curves are keyed in key-time units, sixtieths of a second, and the rewrite samples a pose at the tick
itself (`source/main/src/test_room/clip_poses.rs`); the frame window in the motion's header only gives the clip's
length. So an animation's speed is in its key times, not in a rate field. The kit retimes the copy it makes
(`data::creations::retime_motion`): every key time is divided by the speed, every tangent (a slope per unit of key
time) is multiplied by it, and the window's first, last and return frames are divided. The curve values at time
`t / speed` are then the original's at `t`. The triggers of the body's and the weapon's slots (hit windows, combo
windows, the frames Sora can act again) count in the same sixtieths and are divided too. A motion stored frame by
frame (a "raw" motion) has no key times, and the kit refuses to change its speed.

Built (T751): importing an animation from a 3D program. An attack recipe's `"imported_animation": { "file":
"animations/x.glb", "clip": "Swing", "bones": { "JointName": 12 } }` makes the body's copy play that clip in place
of the copied motion; the weapon's copy keeps the copied motion and the hit windows. The clip is sampled at 60 a
second (`creator::import::clip`, translations x100 from metres) and put on Sora's skeleton
(`data::clip_import::on_skeleton`): a joint named `bone_NNN` (or `NNN`, or given a bone under `bones`) drives that
bone with its change from its own rest pose on top of the bone's rest pose; bones no joint drives keep their rest
pose. The result is written as a type-one ("raw") motion, every bone's model-space matrix every frame
(`data::clip_import::raw_motion`, the layout `data::raw_motion` reads), into the copied slot. Sora's rig for
Blender, `kh2create rig <out.glb>` or the Studio's "Get Sora's rig for Blender", has one joint per bone named
`bone_000`..., in metres, skinned to small markers so Blender reads an armature; `kh2create clip <file> [n]` shows
what a clip does on Sora. A raw motion has no key times, so `speed` does not apply to an imported clip.

**Plan:** joining two animations into one, and cutting a piece out of one (a writer for the key tables);
retargeting a clip made on another skeleton by bone direction (now only a joint's change from its own rest is
copied, which is right where the bones point the same way); the Keyblade following imported arms.

## Imports (T751)

`creator::import` reads a binary glTF (`.glb`) or a `.gltf` with its buffers inside: meshes (positions, normals,
texture coordinates, joints, weights), PNG/JPEG pictures, the skin's nodes and animation clips. `.fbx`, `.blend` and
`.obj` are turned into `.glb` first by the user's own Blender run without a window (`find_blender`: Settings'
choice, PATH, the registry's `.blend` handler, `Program Files\Blender Foundation`; never bundled). `kh2create import
<file>` prints a summary.

| File | Model in the preview | Model in the game | Animation in the preview | Animation in the game |
| --- | --- | --- | --- | --- |
| `.glb` / `.gltf` | yes | Keyblade in Sora's hand (gear tour) | yes | yes (growth tour) |
| `.fbx` | yes, through Blender | same `.glb` the import wrote | converted and read (`kh2create clip`) | same path, not run on its own |
| `.blend` | yes, through Blender | same `.glb` the import wrote | yes (Studio import) | yes (growth tour) |
| `.obj` | yes, through Blender | same `.glb` the import wrote | no animation in the format | — |

A Keyblade (item) recipe's `"model": { "file": "models/x.glb", "scale": 100, "rotate": [x, y, z], "offset": [x, y,
z] }` draws the user's model in Sora's hand in place of the game's (`mods::item_model`,
`test_room/drive_room.rs`); the game's model stays loaded, hidden, for its joints. The rewrite draws the glTF
directly (`crate::imported_model`): no writer for the game's model format exists, so imported models do not reach
the original game, and a character or enemy look (a skinned model on the game's skeleton) is not imported yet.

## Live preview and asset Explorer (T751)

The step pages show a 3D preview at the right (`creator_app/preview.rs`): the game's model of the open thing posed
on its motion (an ability's animation, a spell's cast pose), the Keyblade in the hand, an imported model or clip,
hit windows on the scrub bar, a spell's effect file playing on the game's effect player (looped, started at the
model, every element at once). Drag turns, the wheel zooms, Play/Pause and the bar scrub.

The asset Explorer (palette: Asset Explorer) lists the install's things by kind with counts: My imports,
characters, enemies, weapons and objects (from `objentry`; Sora named, the rest by file name: the install has no
model name table), movesets and Sora's animations, attacks, spells, effects (named by their spell), sound banks and
battle voices, music, maps, item pictures, abilities, items, text. Search matches names and file names. The chosen
model, moveset, animation, effect or import plays in the preview; sounds and music play (the next sound of a bank
each press). "Use in this ..." fills the open thing's field (a spell's effect, an ability's animation or imported
animation, a Keyblade's game model or imported model, a sound or map recipe's file); with nothing of that kind open
it makes a new one with it; kinds no field takes say why. Not built: drag and drop onto step fields.

## Ability Builder (T757)

The owner's brief (2026-11-21): the ability maker, after the Skill Builder of another game: the live test room in
the middle, a timeline along the bottom with each node a clip on its own row, a library on the left (Animations,
Sounds, VFX, Nodes) with a search, a settings panel that slides in from the right for the chosen clip, and Play,
Pause, Loop, speed, Undo, Redo, Save and Test in game along the top. It replaces the Move step's page (T754, T755,
below: the same recipe keys, the same carriers into the game) and is a window of its own: an ability or a spell
opens straight into it (`flow::open` goes to the Move step; `shell::draw` draws `builder::draw` over the whole
window under the menu bar; the ribbon, sidebar and step bar are not shown).

- **Start question** (`Ui::FlowNew(Ability)` opens it, `builder::shape_new` applies it): checkmarks Ground attack,
  Air attack and Finisher. Ground: `when.air` false. Air: the move starts from Sora's plain air swing (`air-2`).
  Both: the ground move and an Air variant (the variant tabs of T755). Finisher: `when.finisher` true and `like`
  the game's own finisher of that kind (`ground-finisher-1`, `air-finisher-1`).
- **Top bar**: Back (to the test room view), the ability's name and kind (a click opens its own settings in the
  panel: the old Basics, Stats and Animation rows and its conditions), Play/Pause, Loop, 0.25x / 0.5x / 1x, Undo,
  Redo, Save (every change is already written; it says so), Test in game (Play; Stop while the game runs).
- **Library**: four tabs and a search over names, lines and groups (`builder::items`, kept between frames).
  Animations: Sora's 80 (`builder::animation_name`: an attack's animation takes its attack's name and goes under
  Attacks, Finishers or Air attacks; a spell's cast is named from the magic table's three cast motions (T758:
  ground, finisher, air) under Magic casts; the motion numbers the rewrite's code names, and the ones named from
  how they look in the preview (flinches, knock-downs, getting up), go under Movement, Reactions or Abilities). A
  dragged or clicked animation becomes the move's animation. Sounds: the banks, under Swing and hit, Battle,
  Enemies, UI. Nodes: hitboxes, projectiles, move and dash, states (I-frames, Combo window, Cancel window), camera,
  game moves.
- **Presets** (T760, the library's fifth tab, `creator_app/presets.rs`). **Ready-made moves**: Quick slash, Heavy
  slash, Rising uppercut, Spin sweep, Dash strike, Fire burst, Ice shot, Thunder slam, Counter, and for the air
  Air slash, Air spin, Diving strike. One is laid over the open move in a single change (`builder::apply_move`: its
  animation, hits, effects, sounds, pushes, states and camera take the place of the move's own; the name, ability
  and conditions stay; Undo brings the old move back). **Ready-made pieces**: Fire burst, Ice burst, Thunder
  strike, Dash in, Launcher, Heavy impact, Combo link: a few clips that belong together, added at the playhead
  and chosen. Each is made of the recipe entries a person would add by hand (Sora's animations by their numbers,
  the spells' effect files, the Keyblade's whoosh), so everything in one can be changed.
- **Small things** (T760): `<` and `>` step the playhead a frame and the top bar says where it is (frame and
  seconds); `-` and `+` beside Fit zoom the timeline about the playhead; a right-click on a row opens the clip's
  menu (Duplicate, Switch off or on, Delete); a frame row's name carries its time in seconds; Keys lists the
  builder's keys; Esc sends the settings panel away; Reset view puts the room's camera back; an empty timeline says
  what to drag where.
- **Animation clips** (T762). A move may hold its own mix of animations, `"animations": [{ "animation": 151 or
  { "set", "number" }, "frames": [first, last], "from": 6, "speed": 1.5, "fade_in": 6, "fade_out": 4 }]`: each
  plays where its frames say, from a point of its own, at a speed of its own, after or on top of the ones before
  it, fading in over what is under it and out at its end; where none plays the last pose holds. The first press on
  the move's animation clip makes it the mix's first clip (`builder::to_mix`, one change), and from then on its
  ends cut it (the start edge also moves where it begins in itself) and its middle moves it. An animation clicked
  in the library goes after the last one, overlapping it by a 6-frame fade in; one dropped goes where it is
  dropped. Each clip has its own settings: Animation, First and Last frame, Starts at, Speed, Fade in, Fade out,
  and what every clip has (name, colour, switched off, duplicate, delete). The move's base animation, clicked,
  shows its own settings (not the whole ability's). In the game (`data::motion_mix`, `data::creations::mixed`) the
  mix is sampled at 60 frames a second, bone by bone (parent-relative translation and scale in a line, rotation
  along the shorter arc), into one raw motion in the copied slot, its triggers kept; the Keyblade is held in the
  hand for its length. The preview plays the same mix. A raw motion carries no root motion: what an animation
  itself moves Sora by is lost in a mix. An imported animation cannot be cut or mixed yet.
- **Menu bar, flying, box choosing, frame rate** (T763). The menu bar (File, Edit, View, Help) is over the builder
  too; Edit holds Undo, Redo, Cut, Copy, Paste, Duplicate, Delete and Select All for the chosen clips. W A S D move
  the stage's camera at any time (Q and E down and up, Shift faster; `preview::View::pan`, Reset view puts it back);
  Ctrl with a letter keeps its shortcut. A press on an empty part of the rows held and dragged draws a box: the clips
  it touches are chosen (added to the choice with Ctrl or Shift; `Drag::Marquee`); a press without a drag still
  puts the playhead there and clears the choice. **Sound while scrubbing** (Settings, View menu; `Store::scrub_sound`)
  plays the sounds the playhead passes while it is dragged.
- **Keys, choosing and scrubbing** (T761, `builder::keys`, `choose`, `choose_row`, `nudge`). While the builder
  is open the arrows, Enter and Delete are its own (before, a held arrow also stepped the settings panel's row,
  and Enter with the panel away pressed a row that was not on screen). Space plays; Left and Right step the
  playhead (Shift: ten frames; Alt: the chosen clips move instead), held arrows repeat; Up and Down choose the row
  above or below; Home and End; Delete; Ctrl+A, Ctrl+D, Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+S; M switches the chosen clips
  off or on; L loop, F fit, 1 2 3 the speeds, + and - zoom; Esc sends the panel away. A click chooses a clip (on
  the clip or its row's name), Ctrl adds or takes one, Shift takes the run of rows from the last chosen; a click
  moves nothing (a drag starts after three pixels); an empty part of a row clears the choice. A press on the
  ruler scrubs and keeps the choice. The settings panel waits while anything is held, so the timeline and the
  room keep their size under a drag (before, choosing a clip by pressing it slid the panel in and the clip jumped
  from under the mouse).
- **Animations of Sora's other bodies** (T759). The Drive forms (Valor, Wisdom, Master, Final, Antiform) and KH1
  Sora (Limit Form) have Sora's own skeleton, bone for bone (228 bones, the same parents: probed on the installed
  models), so their animations play on him as they are. The library lists each set's motions under its form
  (`GameData::borrowed`, `creator::game::set_motions`); one becomes the move's animation as `"animation": { "set":
  "obj/P_EX100_BTLF.mset", "number": 12 }`. In the game the new motion slot is that set's motion copied as it is
  (`data::creations::copy_motion_from`) and the Keyblade is held in the hand for its length, as under an imported
  clip. Roxas (229 bones), Riku (238) and the party members have other skeletons: their animations need fitting
  bone by bone, which is not built.
- **VFX: every effect of the game, by look** (T758, `creator_app/fx_index.rs`). The game names no effect and
  gives it no kind: an effect is a numbered part of an effect file (each object's `obj/NAME.a.us`, each spell's
  `magic/NAME.mag`; 884 of the 1,936 files asked for hold effects on the owner's install, 10,202 parts). Each part
  is run for 48 ticks (up to 150 when nothing shows) on the game's own effect player without drawing it, and what it
  would have drawn decides its group: the colour of its sprites times their pictures' mean colour (red and orange
  Fire, yellow Thunder, green Wind, cyan and pale blue Ice, deep blue Magic, purple Dark), white that is added to
  the picture (Light; Sparks when an emitter throws it or its sprites are small), grey that is blended (Smoke), a
  lightning program (Thunder), a tail, ribbon or swing-trail program (Trails), models alone by their colour (else
  Shapes), nothing at all (Unseen). A spell's own file takes its spell's group. The sorting runs once in the
  background on a few threads (about two and a half minutes in a debug build) while the tab shows how far it is,
  and is kept in `fx-index.json` beside the Studio's settings (file names and numbers only). An entry is named
  after whose file it is (the game's own name tables: "Fat Bandit 6") and is added as that file's one part.
- **Timeline**: a row for each clip, in the recipe's order (animation, hits, effects, sounds, movement, states,
  camera); its name on the left chooses it, an eye switches it off. The wheel scrolls the rows when there are more
  than fit (Shift: time; Ctrl: zoom). Dragging, trimming, snapping, the ruler and the playhead are T754's.
- **Settings panel**: slides in for the chosen clip (or the ability's own settings) and away on an empty row or
  its X; the middle gives it its room as it comes. Every clip has **This clip**: Name (`label`), Colour tag
  (`colour`: yellow, pink, rose, green, blue, amber, cyan, violet), Switch it off (`off`), Duplicate, Delete.
- **Switched off** (`"off": true` on an effect, sound, movement, state or camera clip): the recipe reader leaves
  the clip out (`creator::recipe`, so the check and the game agree) and the preview skips it. A hit cannot be
  switched off yet: other clips name hits by their place.
- **The room**: the stage's floor is the test room's own arena (`visual::room::arena`).

Not built yet (the brief's later parts, in the order agreed): the animations of Roxas, Riku and the others fitted to Sora,
effect files that belong to no object or spell (events, maps), sound categories beyond their banks, hover previews, My Library for
imports, blend in and out, random pitch, effect colour, opacity and keyframes with 3D handles, the new states (lock
movement and turning, gravity off, super armor, stun, air or ground only), hit reactions and knockback, hit several
times, screen flash, hit stop, Branch, MP or Drive cost, Loop, Teleport, Grab, Counter, the On hit section, and the
Simple / Advanced switch.

## Move builder (T754)

An ability's or a spell's Move step (`creator_app/builder.rs`) replaces its Effects, Animation and Hitboxes steps.
A move is a timeline of parts, as in skill builders of other games (Animation, Wait, Hitbox, Sound, Velocity,
Visual...): here the waits are the gaps between the parts' first frames, and the same move shows two ways.

- **Stage** (middle): the live preview grown into a stage: Sora with his Keyblade, the Shadow as a target dummy
  ahead of him, a floor grid, seen from his side; drag turns, the wheel zooms; it plays at the playhead.
  Hitboxes are see-through spheres and ovals (filled while they hit), with a side and a top handle to resize and a
  body to drag; effects are marks where they start, and play there. A dragged shape follows the mouse 1:1 in the
  plane facing the camera and snaps to a bone, the Keyblade hand or the blade tip (Alt: no snap).
- **Timeline** (under it): tracks Animation, Hitboxes, Effects, Sounds, Movement, Rules, Camera (T755), each in its own colour (its
  chip, clips, stage shapes, inspector header). Ruler in seconds (60 frames each), playhead, Play (Space), Loop,
  1x / half / quarter speed, Fit, Ctrl+wheel zoom about the mouse, wheel scroll. Clips move (body) and trim
  (ends) with snapping to frames, other clips' edges, the playhead and 0 (a short guide shows the snap; Alt: none);
  past the start a clip resists and settles back. Ctrl or Shift adds to the choice; Delete, Ctrl+D, Ctrl+C and
  Ctrl+V, arrows (one frame), Home and End. The animation clip's end sets its speed.
- **Presets** (left): Effects (Sora's own set, the Keyblade's, every spell effect file), Sounds (the install's
  banks and the Keyblade's own bank 500), Hits (Keyblade swing, sphere at the tip, sphere in front, ring around,
  tall pillar), Moves (dash forward, hop up, step back, cannot be hurt, next press, can act). Drag one onto the
  stage (on a bone, the blade tip or the floor) or onto a lane; a click adds it at the playhead.
- **Inspector** (right): the chosen clip's settings, and a line saying whether its track reaches the game (green)
  or is preview only (amber, why). With nothing chosen: the whole move (an ability's animation and speed, a
  spell's looks, moves, sounds and numbers).
- **Nodes** (in place of the timeline): the move as cards in order of their first frame, Wait pills between.
- **Copy code / Paste code**: the move's recipe keys (`creator::moves`, `KH2MOVE1.` and URL-safe base64 JSON);
  Ctrl+V of a code pastes it too. The ability it needs and its cost stay with the mod.

What reaches the game (recipe keys in `create/attacks`):

| Part | Recipe | Carrier | Status |
| --- | --- | --- | --- |
| Animation, speed, imported clip | `animation`, `speed`, `imported_animation` | copied motion slots | game (T736-T753) |
| Keyblade hit | `hits[].frames`, `like`, `power`, `element` | weapon range trigger 10 and a copied `atkp` row | game |
| Sphere / oval hit | `hits[].shape` (`at`, `offset`, `radius`, `height`) | the rewrite's move runner tests it with the hit's row | rewrite test room |
| Sound | `sounds[]` (`bank`, `sound`, `frames`) | body frame trigger 8 `[bank, sound]` | game; plays where the bank is loaded |
| Rule window | `rules[]` (`kind`, `frames`) | body range triggers 27, 11, 1 | game |
| Effect | `effects[]` (`file`, `element`, `frames`, `at`, `offset`, `scale`, `tint`) | the move runner (`fx_styled`) | rewrite test room |
| Push | `movement[]` (`frames`, `push`) | the move runner (`Player::push`, eased out) | rewrite test room |
| Sound volume, trim, fades | `sounds[].volume`, `start` (s cut), `fade_in`, `fade_out` (frames), `cut` (stop at the clip's end) | the move runner plays a shaped sound itself (mixer gain and fades, start cut from the clip); a plain one stays trigger 8 | rewrite test room (T755) |
| Effect that follows | `effects[].stay` (`true`: stays where it started; default follows) | the move runner moves it every tick (drive_fx `Bullet` anchor) | rewrite test room and preview (T755) |
| Projectile | `hits[].shape.travel` (`speed` units a frame, `direction`, `homing` radians a frame); effect `at: "hit N"` rides it | the move runner (`data::creations::Travel::step`), its window its life; it keeps flying after the motion ends | rewrite test room and preview (T755) |
| Hits on other enemies | (any shaped hit or projectile) | `enemy_battle_hits` takes the runner's volumes | rewrite test room: the room's Shadow and every gallery enemy (T755) |
| Camera | `camera[]` (`kind` look / shake, `strength`, `frames`) | `Game::move_camera` in the test room's follow camera | rewrite test room and preview (T755) |
| Variant conditions | `when.air`, `finisher`, `distance`, `target` | the copied `ptya` record (flags, band, kind 1) | game |
| Variant conditions | `when.drive_form`, `drive_at_least`, `hp_below`, `mp_at_least` | `data::creations::Gate`, checked before Sora's tick (`ptya::State::blocked`) | rewrite test room (T755) |
| Button held | `when.held` | none: the attack command starts on the press | preview only |
| Game attack as a building block | the Moves tab's Sora attacks: the recipe's `animation` and `hits` become that attack's | copied motion and rows | game (from the first frame only: one motion per attack) |
| A spell's timeline | spell recipe `hits`, `effects`, `sounds`, `movement`, `rules`, `camera`, `programs` | the move runner from the cast's start, in place of the copied spell's program (hits with the spell's own copy of its program's first row) | rewrite test room (T755) |
| Game spell as a building block | spell recipe `programs[]` (`like`, `tier`, `frames`) | `magic_room` starts that spell's own program at its frame | rewrite test room (T755) |
| A spell's Next press / Can act rules | spell `rules[]` | none: a cast has no combo window of its own | preview only |

Not built: box hitboxes (the game's attack test takes spheres and ovals only; not in the palette), a held-button
condition, a game attack placed later than frame 0 of an ability (one motion per attack).

### Variants (T755)

An ability's Move step has tabs above the timeline: Ground (the recipe the others are variants of), Air and named
variants, with **+ Air** and **+ Variant**. Each variant is an attack recipe of its own (`variant_of`: the first
recipe's file name, `variant`: its tab name), so each is a record of its own in the game, tried just before the
attack it goes ahead of (`like`): a ground combo hit is replaced by going ahead of `ground-5` (Sora's plain swing,
chosen always), an air one by `air-2`. The combo's length stays Sora's. The inspector (nothing chosen) lists the
conditions under "When it is used", each saying where it reaches.

### Script tokens added in T755

`key:<ctrl+|shift+|alt+>name` presses a key through the window's own keyboard messages; `wheel:<place>/<lines>[/ctrl]`
turns the wheel there; `build:variant:air|new|open:<n>`, `build:when:<key>:<json>`, `build:pastecode`;
`timescale:<x>` (or `KH2RW_STUDIO_TIME_SCALE`) slows the Studio clock (script steps stay in real time, and each
`shot:` logs the Studio time it was asked at).

## A new spell

The game's files hold six spells and its code runs six programs, one per magic type; the numbers row (`magi`) is
picked by tier, finisher and Drive form and shared by all six, each program reading its own fields. A created spell
(`create/magic/<name>.json`, reader in `source/creator/src/recipe.rs`) is:

```json
{ "name": "Dark Fire", "like": "fire", "tier": 1, "cost": 20, "power": 200, "numbers": { "duration": 60 } }
```

- a `magc` record that is a copy of the named tier's with the next magic type (6 and up), no element item (so it is
  owned as it is) and its own command;
- a command row that is a copy of that tier's command with its own id, magic type, MP cost and name message;
- a copy of each attack row the copied spell's program hits with (Fire 502; Blizzard 248; Thunder 249, 250, 251;
  Cure 708, 709; Magnet 658, 976; Reflect 573, 574, 576, 578, 667, 668, 669), with the power scaled;
- its name in every language's `sys.bar`.

Two facts have no place in the game's tables and stay in memory (`mods::created_spells`): which of the six programs
the new type runs, and its changes to the numbers row. The rewrite's spell code was given room for this
(`source/main/src/test_room/magic_room.rs`, marked as rewrite design): the Magic list shows created types after the
six, a cast of one runs its base's program with the row changed, and its volumes and heals use its own attack
rows. The six programs themselves (`source/game/player/src/magic.rs`) are untouched.

The numbers a recipe can name are the ones whose meaning the spell programs make plain: Fire's radius, height and
duration; Blizzard's turn, life, speed, radius and recoil; Thunder's ground reach, radius, column height and radius,
wait and duration; Magnet's lift, grow, hold, shrink and radius; Reflect's radius. `kh2create list spells` prints
them with the installed values.

**Plan:** a new look (its own effect file), new behaviours as data, a place on the shortcut menu and in Customize,
a spell earned through an item, Donald's spells.

## The window: `Mythril Studio.exe`

Its own program beside the launcher (`source/main/src/creator_app.rs` and `creator_app/`), built by
`build-creator-tools.bat`. It was `KH2RW Creator Kit.exe` until T744 and `Mythril Workshop.exe` in T744 itself.

**It is a mod maker, not a mod manager or installer.** It makes the user's own mod projects, tests the open one in
the game and exports it as a `.kh2mod`. It does not install other people's mods, turn mods on or off, order them,
keep profiles or restore points: the game's own Mods screen turns mods on and off (docs/mods.md). The `.kh2mod`
format is unchanged.

It edits the same recipe files the command and the game read, so nothing made in it is out of reach of a text editor
or an assistant. It works offline and only for this rewrite's own mod loader, on Windows first. About says it is an
unofficial fan project, not affiliated with Square Enix or Disney.

**Art.** Mythril Studio's logo (the owner's own picture, 2026-11-22: crossed crystal tools over the name;
`source/main/assets/mythril-studio-logo.png`, built into the program) is on Home and at the top of the sidebar. The app logo (the owner's crystal tools without the name; `assets/mythril-studio.ico`, 16
to 256 px, and `assets/mythril-studio-icon.png`) is the icon of `Mythril Studio.exe` (`source/main/build.rs` writes
it as a Windows resource linked into the `KH2RWCreatorKit` program only) and of its window's title bar and taskbar
button (`creator_app::window_icon`, through winit on the main thread). The
title painting on the landing page is read from the user's own install while the Studio runs (the title screen's PC
pictures after `menu/us/title.2ld`: picture 4's painting and picture 3's sketch with their white paper taken out;
`creator_app/art.rs`). None of the game's is in the repository or written to disk. Without the install the landing
page keeps its drawn night sky.

### The layout

One linear path in the middle, few panels around it:

```
+---------------------------------------------------------------------------------+
| Home  View  Help                                    Project name  [Search...]   |
| [New][Open][Files] | [Add a thing][Things] | [Undo][Redo][History] | [Play][Stop]  |
+-------------+-------------------------------------------------------------------+
| KH2 logo    |  New Ability                                  All things  [Play]  |
| MOD STUDIO  |  Abilities · a new ability and its move                           |
|             |  (1 Basics) > 2 Stats > 3 Effects > 4 Animation > 5 Hitboxes >     |
| Home        |  6 Test > 7 Publish                                               |
| New Project |  -------------------------------------------------------------    |
| Open        |  Basics   What it is and what it is called.                       |
| Recent      |  v Works in the game                                              |
| Settings    |  | Move's name     New Ability                                   |  |
| About       |  | Ability name    New Ability                                   |  |
| ----------- |  | AP cost         2                                    [-] [+]  |  |
| Things      |                                                                   |
|  New Ability|  [Show more (3)]   help of the row under the cursor              |
|  Add another|  v Ready: the installed game's files take it                      |
|  Publish    |  [Back]                 Step 1 of 7                  [Next: Stats] |
+-------------+-------------------------------------------------------------------+
| Game found · Auto-saved                                    Ctrl+K · F5 play     |
+---------------------------------------------------------------------------------+
```

- **Ribbon**, three tabs. Home: Project (New, Open, Files), Make (**Add**, Test room, Things), Edit (Undo, Redo, History),
  Test (Play, Stop, Check), Publish, Settings. View: Panels (Explorer, Properties, Output, Reset), Editor (Classic
  editor, Game assets), Display (Smaller and Larger text, Raw data, Less motion). Help: Tutorials, Docs, Plugins,
  About.
- **Sidebar**: the logo, Home, New Project, Open Project, Recent Projects, Settings, About; with a project open,
  Test room, its things, Add and Publish.
- **Add** (T756): a menu of everything that can be made, for now **Items** (a second menu by kind: Field item,
  Keyblade, Staff, Shield, Armor, Accessory, each a new item started from one of the game's of that kind: Potion,
  Kingdom Key, Mage's Staff, Knight's Shield, Elven Bandanna, Ability Ring), **Abilities** and **Magic**. A choice
  makes the thing and opens its steps. The older picker of all thirteen kinds stays under the
  palette ("Add a thing").
- **Centre**: the landing page, the Projects page, the creation flow (below), the asset browser, Publish's full
  page, Settings, or the plain pages (Tutorials, Plugins, About).
- **Explorer, Properties, Output** start hidden and come back from View; the Output opens itself on an error. The
  Properties show the same rows as the step on screen. Which are shown is kept in `kh2-mod-studio.json` (an older
  file has them hidden once, `flow_layout`).
- **Status bar**: whether the game was found, "Auto-saved" (it flashes once on each save), and the running game.
- **Quickstart** (T756, the first run; a Studio set up before it shows it once): three questions on one card.
  **Your game**: the Steam installs found by themselves, or Browse; Next runs the launcher's own check that the
  files are the original build (the Studio never writes them), then reads the game's packages ahead with the
  launcher's own preload (`crate::preload`: once through, into the system's file cache, within the PC's memory) and
  goes on; a second Next goes on while they are still being read (a line and a bar at the card's top right, then at
  Home's bottom and in the status bar). Later starts read them ahead again in the background unless the launcher's
  Preload setting was switched off. **Projects**: the folder projects are saved in, offered as `Mythril
  Studio\Projects` in the user's Documents (where the shell says Documents is). **Exports**: the folder exported
  projects are written to, offered as `Mythril Studio\Exports` there. The two folders are kept in
  `kh2-mod-studio.json` (`projects_dir`, `exports_dir`) and can be changed in Settings; the game's folder stays in
  the launcher's own settings, where the launcher and the Studio both read it. The card rises in, each step slides
  in from its side, and the line between two steps fills as the first is passed (none of it with reduced motion).

### The universal creation flow

Every kind of thing goes the same way: **choose a type** ("What do you want to make?", a card per kind), **fill in
each step** in order, **test**, then **publish**. Learning one kind teaches all of them.

- **The steps**: Basics, Stats, Effects, Animation, Test, Publish; abilities and magic have one Move step (the move
  builder, above) in place of Effects, Animation and Hitboxes. A step bar shows them all; Back and Next walk them;
  a click on the bar jumps.
- **Show more**: each step shows the few rows a beginner needs; "Show more (n)" adds every detailed control of that
  step, the recipe file itself last. The rows are the same controls the classic editor's Properties show: Enter or a
  click changes a row, minus and plus (or Left and Right) step a number, Delete puts back the game's own where a
  row allows it.
- **Play** stays on every step (Stop and Reload while the game runs). Test is a page of its own: Play in the test
  room, Play from title, Check the project, and the log.
- **Publish** is the export checklist on one page (title, description, cover, tags, version and its note) and
  Export .kh2mod; Show more opens the full Publish page. Publishing means writing a file; nothing is uploaded.
- **Honest steps**: each step says whether what it sets *works in the game* (seen in a test), *goes into the game's
  files* (the loader applies it and the Studio's check builds it against the install, not watched in play yet), is
  *not in the game yet* (and why), or has *nothing to set* for that kind.
- **Smart starts**: a new thing is a copy of a sensible original of the game, so only what is meant changes.
- A project holds any number of things: the list of things in the mod, with Add another, each opening its own flow.

| Kind | New from scratch | Seen in the game | What a step sets | Still blocked, and why |
| --- | --- | --- | --- | --- |
| Abilities | yes: a new ability and its move | yes (T736-T740) | names, help, AP; when it is used; each hit's power and the hit it copies; animation and speed; hit frames on a timeline | – |
| Magic | yes: a new Magic menu entry | yes: cast with another spell's pose and effect file at its tier 3 cost (T749) | name, the spell it behaves like; MP cost and power, per tier (Grow in tiers); its effect file, cast animations and voice from any of the game's spells; reach and size | a new spell program: it runs one of the six (an effect file made for another program may look different) |
| Keyblades | yes: a new item of its own, or a change to one of the game's | yes: a new Keyblade equipped with its own Strength and a made ability (T749) | name, description, model (another Keyblade's); Strength, Magic, AP; the ability it gives, one of the game's or one this project's Abilities make; icon, picture, treasure box | its own model (needs model import); its own swings (made as Abilities) |
| Items & potions | yes: a new item of its own, or a change | made and stocked in the test room; a use not watched | name, description; a potion's effect amount; prices; the command it runs; icon, picture, treasure box | an animation or sound of its own (none in the item tables) |
| Enemies & bosses | yes: a row of its own based on a game enemy, or a change | yes: a Shadow at its new row's HP (T748, T749) | which enemy it is based on; HP, level, EXP, damage cap and floor, more HP bars; weaknesses, drops | its own moves and attack patterns (its AI script and motion files have no writer); the game's own scripts bind their own rows, so a new enemy fights where a test of the mod puts it |
| Characters & forms | no: changes a starting record | yes: Sora's starting HP and MP (T748) | which record; HP, MP, Strength, Magic, Defense, AP, slots; what it starts with | a new character (needs a model, motions, an AI and a party slot) |
| Drives | no: changes a form | yes: Limit Form entered at a recipe's Drive cost (T749) | which form; its Drive cost; each level's EXP and growth level; each level's ability | a form's own moves (a form with two weapons needs hit windows on both weapon motion sets; the attack writer handles one) |
| Limits | no: changes a limit's command | yes: Comet started at a recipe's cost (T749) | name, which limit; cost, gauge time, priority | its damage (which attack rows each limit's program hits with is not mapped) |
| Summons | no: changes a summon's team attack command | its team attack ran with the mod on; the cost is not logged | name, which summon; cost, time, priority | its damage, as limits |
| Maps | your `.map` in place of a room's | not tried with a real file | which room, your file | editing a map (needs the model and collision writers) |
| Music & sound effects | your `.scd` in place of a track or bank | not tried with a real file | which track or bank, your file | making the file (the Studio has no SCD encoder) |
| Cutscenes | no: a plan kept with the project | – | name, where, what happens | everything: the rewrite reads event scripts but has no writer for them, their cameras or their motion lists |
| Menus & text | no: changes the game's words | yes: "Attack" read "Strike" in the command menu (T749) | every text changed, + Change another text | other languages and message files than English `sys.bar` |

What a mod holds for these, all of it read past by a loader that does not know it (`.kh2mod` is unchanged):

- `create/enemies`, `create/characters`, `create/drives`, `create/limits`, `create/summons`: a *table recipe*,
  `{ "name", "list", "records", "game", "texts", "also" }`. `records` is a copy of the game's record (every field by
  OpenKH's name) with the changes in place; `game` the game's own, for Before and Delete; `texts` the name's
  message, when it changes; `also` changes to other tables made with it (a Drive's form command). The game makes
  each into the `listpatch` an OpenKH mod would carry (`tables::list_edit`). A new enemy adds `"new": true` and
  `"base"` (the row it is based on); its record has an `Id` of its own.
- Item recipes' `entry`: changes to the item's own record (`Items` of the `item` list). `"new": true` makes a new
  item instead (`data::creations::ItemCreation`): the next free item id after the mods' other new items and
  abilities, a count place in the save that no row of the installed table names (34 are free for all mods
  together), its own numbers row and messages. `"ability_made"` names an ability an attack recipe of the same mod
  makes. Absent: the item is the game's.
- Spell recipes' `looks_like`, `moves_like`, `sounds_like` (`{ "like", "tier" }`) and `tiers`
  (`[{ "tier", "cost", "power" }]`). A spell with tiers casts the tier the spell it is like has reached.
- `create/maps` and `create/sounds`: `{ "name", "replaces", "file" }`; the file itself is under `files/` at the
  game's path, the ordinary replacement every mod can make.
- `create/cutscenes`: `{ "name", "where", "notes" }`, the creator's own plan.

The test room takes a mod's new things when a test asks for them (`KH2RW_EQUIP_CREATED`, which Play sets): its new
abilities turned on, nine of each new item in stock, every new Keyblade owned like the room's other equipment, and
an enemy whose script binds a new enemy's base row fighting with the new row (`mods::enemy_stand_in`).

### The classic editor

View > Classic editor puts back the many-panel editor of T743/T744 (Explorer, Properties, Before and After, the
attack timeline), working on the same recipes.

### Home (T756)

A window of its own (no ribbon, sidebar or panels), filled edge to edge (T765): the logo large at the top with
**Tutorials**, **Documentation** and **Community** as buttons on the right of its band, **Start from** tiles (Attack, Spell,
Keyblade tweak, Menu text: a new project from that template) under the three choices, and the recent projects as a
grid of cards (cover, name, when edited, how many parts) over the rest, sharing the height, with a **New project**
card after them while there is room. Its parts: **Create blank project** (asks its name, then opens it
in the test room), **Open project** (a folder dialog; a folder with a `mod.json`), **Settings**, and the **Recent
projects**: the ones opened last from any folder (kept in `kh2-mod-studio.json`, `recent`), then the rest of the
projects folder, newest first. Tutorials, Documentation and Community are a line of links at the
bottom.

### The test room view (T756)

A project's own view, when none of its things is open: the game's test room in 3D as Play starts it, drawn with the
game's own data read from the install (`creator_app/room_view.rs`): the arena the room's config builds
(`visual::room::arena`, 4500 half size, 800 walls, 300 tiles), Sora at the room's spawn, Donald and Goofy beside
him and the Shadow 250 ahead, each standing as its first motion starts. The test is always this room and its
enemy always the Shadow; started by the Studio's Play its HP fills again when it runs out, so it is never defeated
(`KH2RW_ENDLESS_SHADOW`, `Shadow::endless`; it fights as any Shadow). It is rendered off-screen like the step
pages' preview (its own camera and layer) and only when something changed.

- **Flying**: drag (either button) to look around, W A S D to move, Q and E down and up, Shift faster, the wheel
  moves ahead. The camera stays inside the arena.
- **Who is here when testing begins**: a panel lists Sora, Donald, Goofy and the Shadow; a click on one in the room
  or in the list selects it. Donald and Goofy each have a switch. It is kept in the project's `mod.json`
  (`"test_room": {"donald": false, "goofy": true}`, which the game reads past) and given to the game by Play as its
  `KH2RW_PARTY` list (`test_room::party_names`; a list with no name when both are out). Undo takes a switch back.
- **Play in the test room** and **Add to the project** are on the panel. Things (ribbon) shows the old list of the
  project's things in its place. The panel closes with its X and comes back from its **Test room** button (T763).

### Menu bar and frame rate (T763)

A menu bar runs along the very top of every page but Home and the quickstart (`shell::menu_bar`, `Ui::Menu`,
`actions::open_menu`): **File** (New Project Ctrl+N, Open Project Ctrl+O, Recent Projects, All Projects, Home, Save,
Show Project Files, Publish / Export, Settings, Exit), **Edit** (Undo, Redo, History, the builder's clip commands,
Add, Search), **View** (Sidebar, Explorer, Properties, Output, Reset Layout, Test Room, Things, Game Assets, Classic
Editor, Sound While Scrubbing, 3D View Frame Rate, text size, Less Motion, Raw Data) and **Help** (Keys, Tutorials,
Documentation, Community, Plugins, About). A drop-down opens under its word; the words stay live while one is open.
The sidebar's list of places (Home, New, Open, Recent, Settings, About) moved into File; the sidebar keeps the logo
and the open project's parts, and folds away with its X (View, Sidebar brings it back; `Store::sidebar_hidden`).
The ribbon's View and Help tabs are the menus now.

**3D view frame rate** (Settings, View menu; `Store::view_fps`, 0 = the display's): whatever moves (the 3D views,
the mouse, easing) runs at the display's refresh rate (`bevy::window::Monitor::refresh_rate_millihertz`, the highest
of the monitors) or the rate chosen (30 to 360); the preview renders at the same rate (`preview::set_rate`). At rest
the window still waits at 30.

### Projects

**A project is one `.msp` file; a mod export is a `.kh2mod`** (the owner's rule, T764). A `.msp` is a ZIP of the
project (`mod.json`, `create/`, its own files), named as the project ("Downward Verdict.msp"). While it is open the
Studio works in an unpacked copy under the state folder's `.projects/<path hash>/<name>/` (`creator_app/project_file.rs`;
the copy's `.msp-source.json` names its file, the file's size and time when they last matched, and the newest change
then), so the pages, checks, Play and Export keep working on a folder; the copy is written back into the `.msp` 0.3 s
after each saved change, every 3 s for changes made another way, and when the window closes or File > Exit is chosen.
A `.msp` changed elsewhere is unpacked again when it is next listed or opened; a copy with changes not yet written (the
Studio stopped) is kept and written. A project folder made before `.msp` files gets its `.msp` beside it the first time
the projects are listed or it is opened; the folder itself is left as it was (it can be deleted by hand).

The user's own projects: every `.msp` of the projects folder, newest first, as cards with the cover (`mod.json`'s
`logo`), the name, when it was last edited and how many parts it holds. **Open** (File > Open Project, Ctrl+O, picks a
`.msp`), **Duplicate** (a copy named "<name> copy", a `.msp` of its own), **Rename** (the name in `mod.json`; the file
keeps its name) and **Delete** (after a question; the `.msp` is moved to the projects folder's
`.deleted-projects/<time>/`, not erased). **New Project** offers the templates: Blank, Attack, Spell, Keyblade tweak,
Menu text; a project is named and saved at once as its `.msp`. The recent list keeps `.msp` paths.

### The classic editor's centre

What the selected part is, its check against the game, and a live preview.

- **Before / After** (an attack's timeline with only the animation's own windows, or with your hits; an item's name
  and numbers as the game has them, or as yours; a text's old words or new ones), **Undo / Redo** (Ctrl+Z, Ctrl+Y)
  and **History** (every save of the session, newest first; a click goes back to before it).
- **Moveset editor** (attack recipes): the animation, its speed and its hits on a timeline whose bars are dragged.
- **Keyblade and item editor** (`create/items/<name>.json`): any item with numbers (Keyblades, staffs, shields,
  armor, accessories): its name, description, Strength, Magic, AP and ability. The recipe keeps the game's own
  values (`game`), so only what is set changes; Delete puts one back. The game reads it as the change an OpenKH
  `listpatch` of `item` (`Stats`) makes to `03system.bin`, and its texts as a `kh2msg` change to `msg/us/sys.bar`
  (`source/creator/src/tables.rs`, `source/main/src/mods/creator.rs`).
- **Text and menu editor** (`create/text/<name>.json`): any text of `msg/us/sys.bar` (item and ability names,
  descriptions, menu words), found by searching all of them; each keeps the game's own words beside it. English
  only: the other languages' files keep theirs.
- **Asset browser**: the game's attacks, animations, spells, abilities, items and texts, searched and previewed in
  words; "Add to project" makes a part of the open project from one.

### Play

Play (F5) starts the game in the test room (the arena with an enemy) with only the open project on, as "Test in
game" did: the project is copied to a temporary mods folder and the game is pointed at it, so the user's own
`mods.json` and other mods are not touched. From title starts it from the title the same way. A card offers Reload
changes, Stop and the Output; a game that closes on an error opens a card with its last word.

### Publish (export)

A checklist (title, description, author, cover, screenshots, tags, version and its one-line note, what it needs,
private or public) beside the mod's page as a player would see it, updating as it is typed. **Export .kh2mod** stays
gray until the list is done and says what is left; New version asks for a one-line note and raises the version. The
file goes to the exports folder (the quickstart's; `exported` in the projects folder unless another was chosen). A project file that is the
game's own, unchanged, is refused: a mod holds only its maker's changes. Share links and a web page are not built;
both visibility choices export a file.

The page's fields that the game does not read (`tags`, `screenshots`, `changelog`, `dependencies`, `visibility`)
are kept in `mod.json`, which the game reads past ("Anything else in the file is ignored", docs/mods.md).

### Not in the game yet

Every step that cannot reach the game says so where it is shown; the table above gathers them. **Plugins**: there
is no plugin system yet, and the Plugins page says so; no network hub.

### Look and feel

Dark charcoal panels with thin borders and small corners, one blue for Play, New Project and Export and for
selection and focus, status always as a mark and a word. Hover and switches ease in 150 to 250 ms; a save flashes
once. Motion follows Windows' animation setting, or Less motion. Sound is off by default (a chime on export).
Every place works from the keyboard: Tab and Shift+Tab move a visible focus ring, Enter or Space press, Esc leaves;
text can be made larger (90 to 130%).

What the Studio keeps besides the projects, beside `mods.json`: `kh2-mod-studio.json` (settings, the panels, the
last project; an earlier `mythril-workshop.json` is read once when there is no new file).

## The command: `kh2create`

A small program with no window (`source/creator`). `build-creator-tools.bat` builds it with the window and
leaves `kh2create.exe` beside `KH2RW Launcher.exe`; `cargo build -p creator` builds it alone:

| Command | What it does | Built |
| --- | --- | --- |
| `kh2create new <folder>` | Makes a mod folder with `mod.json`, a logo, an example attack, the schema and `CREATING.md` | yes |
| `kh2create add attack <name>`, `add spell <name>` | Writes a filled-in starter recipe | yes (`animation`: plan) |
| `kh2create check [folder]` | Reads every recipe and says what is wrong, with the file, the field and what was expected; when it finds the installed game it also builds each recipe against it | yes |
| `kh2create list attacks` | Sora's existing attacks in the order the game tries them, with their animation, hit frames, damage row and power, and the ability each needs by name | yes |
| `kh2create list animations` | Every animation of Sora's set that the Keyblade's set has too, with its length in sixtieths of a second and the attacks that play it | yes |
| `kh2create list abilities` | The game's abilities with name, kind, AP cost and help text | yes |
| `kh2create list spells` | Each of the six spells at each tier with its name, MP cost, attack rows and the numbers a new spell can change | yes (`effects`, `sounds`: plan) |
| `kh2create pack [folder]` | Writes the `.kh2mod` | yes |
| `kh2create preview [folder]` | Checks the mod, then starts the game with a copy of it as the only mod, turned on, and the abilities it creates turned on in the test rooms. Arguments after `--` go to the game, for an unattended run the command waits for | yes (straight into a test room with an enemy: plan) |

`check`, `list` and the others take `--json` and then print one JSON object, so a program can read the answer.
`check` exits with 0 when the mod is good and 1 when it is not. It finds the game through the launcher's own
settings, binds and checks it as every program of the rewrite does, and only reads it.

## Made for an AI

- `CREATING.md` in every new mod is the whole manual in one file: the recipe fields, the commands, and the loop
  "edit, `check`, `preview`". An assistant pointed at the folder needs nothing else.
- Each recipe kind has a JSON Schema in `create/schemas/`, so editors and assistants complete and validate fields.
- `check --json` gives each problem as `{file, field, problem, expected, hint}`.
- `list --json` is how an assistant finds real names instead of guessing them.
- Nothing in a mod is ever run, so an assistant cannot make a mod that harms the player's computer.

## Build order

One list, in the order the pieces depend on each other; there is no separate "later".

1. **Built: the recipe loader, the checker and the step flow.** Every kind rides on them.
2. **Built: abilities, magic, items and Keyblades, menus and text**, with new items, new Keyblades and an ability a
   mod makes given to one (T749).
3. **Built: the kinds that are one table record**: enemies (new rows too), characters and forms, Drives (levels and
   gauge cost), limits and summons; maps and sounds as files.
4. **Built: a spell's own effect file, cast animations, voice and tiers, from the game's own** (T749).
5. **A writer for the motion format** (key tables), then joining and cutting animations, then glTF import from
   Blender with the skeleton matched. Needed by 6 and 7.
6. **Model import** (the model format's writer, textures), on top of 5: Keyblade models, characters' looks.
7. **Moves**: a Drive form's attacks (hit windows on both weapons' motion sets), enemies' attack patterns (the AI's
   attack table and its motions), on top of 5.
8. **Damage maps**: which attack rows each limit and summon program hits with, then their power.
9. **New spell programs** as data (projectile, ring, area, pull, heal, shield), on top of 4.
10. **Maps** beyond a whole file (collision and placement editing, on 6), and **cutscenes** (a writer for event
    scripts and their camera and motion lists, on 5 and 6).

## Open questions

- Each Keyblade has its own motion set for hit timing. A new attack must be added to every one of them, so the kit
  needs the list of weapon models from the object table.
- New items take count places of the save that no installed row names; whether the original executable ever writes
  those places has not been checked. Two mods' new enemies may pick the same row: the later one's wins.
- New abilities take bits above the highest one an item row of the installed game uses. Whether the game's code
  reads any of those bits without an item row has not been checked against the executable.
- A created ability reaches the player through Sora's starting lists, so a story save made before the mod was turned
  on does not gain it. The sandbox's grant does give it.
- The kit numbers its items, bits, messages, commands and magic types from the installed game alone. An OpenKH mod
  that adds its own row under the same number would clash.
- The Magic list was seen with seven rows. How many more fit on the screen has not been tried.
- A created spell cannot be put on the shortcut menu: Customize lists the spells by their six element items.
- Animations have numbers, not names. `list animations` needs names people can use; the plan is to name them by the
  attack records that use them ("ground combo 1", "air finisher") and by number otherwise.
