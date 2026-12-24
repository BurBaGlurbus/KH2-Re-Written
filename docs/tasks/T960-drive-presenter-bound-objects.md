# T960 — The Drive presenter's elements keep their object (#156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T960 |
| **Gate** | G-EFFECT, no gate advanced |
| **Owner** | Claude (effects and crowds thread, 2026-11-27) |
| **Prerequisites** | T624, T645, T843, T885 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/effects-crowds` off local main `5a0a5b3d` |

## What the original does

From T645's reading (kept in `test_room/bound_object.rs`): an element started with an object keeps it in its record (FUN_1402c6b30, +0x50). Each tick FUN_1402c58f0 runs:
- the bind step (FUN_1402c5f70, flag 1, not yet let go): a gone or withdrawn object (FUN_1403ba720) lets the element go, and it stays where it was; otherwise the element takes the object's hidden bit (+0xc bit 23) and its stop (+0xc bit 22);
- the end: with flag 0x20 the element ends when the object's next motion starts (FUN_1403c7300's mark); a let-go element with flag 0x200 ends; with flag 0x400 it ends when the object is gone or in motion range 0x27. FUN_1402c7300 ends it once: flag 0x80 releases the loop, 0x40 fades it;
- its sound is muted while the element is hidden or stopped.

`spell_fx` has followed these rules since T645. The Drive presenter (`test_room/drive_fx.rs`), which draws Sora's object effects, the battle actors' motion-trigger elements, the members' victim elements and the hit sparks, only had the flag 0x20 end for Sora.

## Changes

- `drive_fx::Running` keeps the element's object and a `bound_object::Bound` for it (`object`), with the element's flags and fade frames. Objects are Sora, another Sora, a battle actor and a party member (`is_object`).
- `object_held` reads the object each tick as `spell_fx::Frames::held` does: Sora and the other Soras by their motion, a battle actor through `Game::actor_held`, a member by its controller's start count (none while a Drive form or a summon has it).
- `draw_running` steps the record every tick: a let-go element no longer follows; the end releases or fades it; a hidden object's element is not drawn; a stopped object's element holds its start wait (`Instance::held`); the element's sound is muted while either holds. The old Sora-only motion end is replaced by the record's.
- A BindOnlyStart element (flag 2) bound to an actor or a member now follows only until its start wait has passed, as Sora's already did.
- New log lines: `drive_effect_motion_end`, `drive_effect_object_end`, `drive_effect_let_go`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main -p effect --all-targets --locked -- -D warnings`, `cargo build --locked --release -p main` | PASS |
| hb08 area fight (`area-hb08-01.json`, `KH2RW_AREA_ENEMIES=1`, `--enemy-combat-tour`, 1300 frames), base build vs this build | PASS (no regression): both exit at the tour's end; 29 and 29 Drive presenter elements started. No element in the run binds a battle actor, so the new paths did not fire |
| hb08 Drive tour (`KH2RW_TOUR_DRIVE=1,4 KH2RW_TOUR_DRIVE_FILL=1`, 1500 frames), base vs this build | PASS (no regression): 130 / 138 elements (tour timing), three form changes each. No element had flag 0x20, and Sora is never let go, so no end lines fired |
| An actor- or member-bound element ending with its object's motion, let go when its object leaves, or held while it is stopped | NOT RUN (no unattended run starts one) |
| Side by side with the installed game | NOT RUN |

Run outputs: `%USERPROFILE%\kh2-issues-out\effects-t960\run1.sh`, `run2.sh`, `hb08-*`, `drive-*` with their `.jsonl` logs.

## Uncertainty

- [I] The room enemy's death element, the hit sparks placed at a contact, the map's elements, the weapon trails and the Wisdom bullets are not taken as kept objects. The original's record for each was not read.
- [I] Sora and the other Soras are never hidden, stopped or in range 0x27 here, as in `spell_fx`.

## Verdict

PASS at build level, with no change on the paths the runs reached. The new object paths are NOT RUN.

## Next

A run that hits a party member while its victim element plays, and a battle actor whose motion trigger starts a flag 0x20 element.
