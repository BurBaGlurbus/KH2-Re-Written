# T1303 — The Triangle marker on its target's TARGET shape; the party fades out for a field talk

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1303 |
| **Gate** | none moved (reaction command and field talk presentation, already in the field; no gameplay rule changes) |
| **Owner** | Claude (project thread, owner's report 2026-12-15) |
| **Prerequisites** | T211 (reaction command slot and marker), T326 (townspeople talk), T1180 (talk window look) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at the run (source manifest 02); rewrite on local `main` |

Private evidence (outside the checkout): the collision dumps of SAVE_POINT, WORLD_POINT, F_EX000, F_EX030, F_EX040 and N_TT010..040_RTN, the before/after captures and run logs, in the pass's folder `kh2-marker`.

## The report

The owner (2026-12-15), with two screenshots in Twilight Town: the green Triangle prompt over townspeople and objects always draws far above them, not where it should be; and when talking to a townsperson the camera ends up in Sora's hair (his hair fills the screen above the talk window).

## What was wrong

1. **The marker stood on the REACTION shape's centre.** The room placed the marker (`reaction_command::marker`) at the centre of the shape the search offered: for a townsperson the REACTION entry, a sphere of radius 200 whose centre is 200 above the root (N_TT010..040_RTN: offset y -200), well over the head; for a chest its REACTION entry, 150 up. The executable places it elsewhere: FUN_140408520 gives the marker FUN_1403bdde0's point, which is FUN_1403be0f0 on the target reference (the object and the REACTION entry's group, FUN_140407de0 → FUN_1403bee60): the object's first live kind-3 (TARGET) entry of that group (FUN_1403b5650), else its first live TARGET entry (FUN_1403b4f10), placed by FUN_1403c9c00 (the bone's matrix, then raised by the height offset); with none, the object's own position (FUN_1403b5b40). An attack target takes the attack's position. The townspeople's TARGET entries are a small sphere on a body bone (bone 53 or 2); the chests' (F_EX030, F_EX040) sit on the root 20 and 40 up; the save point models and F_EX000 have none, so their marker stands at the object.
2. **Sora stayed on screen in the talk camera.** The talk camera itself was as the executable has it (FUN_140175e50, flag 1: the eye `radius` from the camera shape's centre toward Sora, raised by `height`; a townsperson's kind-19 entry puts it about 110 to 120 out from the head, so a Sora standing that close is at the lens). What was missing: the talk task (FUN_140400f90) fades the three party slots of FUN_1403d5c50 out as it starts (`FUN_1403b7810(+0xa08, 1.0, 0, DAT_140623bb4 = 10)`), and slot 0 is Sora (DAT_142a105d0), so the close-up shows the townsperson alone. After the talk it waits one frame and fades them back in over 10 ticks.
3. **Examine points took the talk camera.** Execute 0x1e (F_EX000's examine rows) runs FUN_1404012c0 → FUN_140400da0, which turns Sora toward the target's point and runs the script, with no camera, dissolve, fade, or turn of the object. The room ran them as a talk (execute 0x1f).
4. A camera or marker shape on the root (bone code 0x4000, as N_TT010's camera entry, offset y -206) was taken through an identity matrix with its Y as read (Y down), so it fell below the floor.

## What changed

- `data::object_collision::target_for`: FUN_1403be0f0's shape pick (groups on by default, FUN_1403ba550's mask), with a synthetic unit test.
- The marker point per offerer (`reaction_command::mark_point`): townspeople and talk points through `Talk::mark_point` (the kind's TARGET entry on its bone as posed this tick, `FieldNpc::bone_matrix`); battle actors through `enemy_target::group_shape` on their posed TARGET shapes (the lock-on's FUN_1403be0f0 pick, now shared); chests, gates and shops through their models' TARGET entries (`ChestKind::mark`, `Gate::mark`, `TalkPoint::mark`); save points at the object. Sora's own offers, boards and attacks keep the shape's centre.
- `Talk::shape_centre`: a shape on the root or on a bone the talk does not keep takes its offset on the root with Y flipped; the talk camera uses it.
- `PartyState::talk_fade`: the talk's fade, applied to Sora's body and Keyblade (`room_camera::first_person_fade`) and to the members' bodies and weapons (`party_room::bodies`); started with the talk camera, run back one frame after the talk ends.
- Execute 0x1e talk points run without the camera, dissolve and fade, and the object keeps its heading. Sora turns toward the target's marker point (FUN_1403bdde0), as both tasks do.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main --locked` | PASS |
| `cargo clippy -p main --no-deps -- -D warnings` | No finding in this change; 4 findings in other files' uncommitted edits (not this task's) |
| Test: `marker_takes_the_target_entry_of_the_reaction_group` (new) | PASS (1 passed). The full suite NOT RUN (by the project's rule) |
| Release build (`tools\Build-Launcher.ps1`) | PASS |
| In the game, tt09 (Central Station), N_EX700_TT_GENTL_B_RTN, talk 1301: marker | PASS. Old build: the marker 200 over his feet (run log `reaction_marker` y -200). New build: on his chest bone (y -110), on screen on him |
| In the game, tt27, big chest (object 2236): marker | PASS. Old build: 150 over the chest; new build: on the lid, 40 up |
| In the game, tt09: talk | PASS. Same talk camera in both builds; the new build fades Sora out with the talk and back in over 10 ticks one frame after it ends (captured 3 and 6 ticks after the end: Sora faint, then fading in; old build: solid) |
| The owner's exact shot (camera in Sora's hair) | NOT RUN. In 8 unattended placements Sora's head stayed under the lens (eye about 134 up), so the old build never showed it; the fade that hides him is checked instead |

Runs: the room tool with `--npc-tour`, `KH2RW_NPC_TOUR_TALK=1301`, `KH2RW_TOUR_SORA_AT=<tick>:<x>:<y>:<z>:<hold>:<yaw>` (tick 500, after the area's capture kit has loaded), `KH2RW_TALK_PRESS`; the chest with `KH2RW_TOUR_VIEWS=530,0,311,1.953`. Before 400 to 500 ticks no Triangle is offered in a run: the reaction search stays off while the area's capture kit is rebuilt (`boss::captures_loading`, about 235 ticks in TT rooms).

## Uncertainty

- [I] A Gate or shop object's TARGET entry is placed on its root without a heading (the area keeps none for them); an entry on another bone of an object whose pose the room does not keep is taken on the root.
- [I] An attack's marker stands at its sphere (the attack's +0xe4 was not traced further).
- [I] The groups taken as on are each model's defaults (scripts and motions that switch a townsperson's or object's groups are not followed).
- [U] A townsperson drawn from vertices (GPU skinning off) keeps only its camera bone; a marker bone other than it is taken on the root.
- A talk point with execute 0x1f still has its REACTION entry stand in for the camera shape (the executable would take the object's position with radius and height unset).

## Verdict

PASS for the marker on townspeople and chests and for the talk's party fade, checked in the game against the old build. The owner's exact camera-in-hair shot was not reproduced unattended; no gate moved.

## Next

None planned.
