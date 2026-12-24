# T1384: a mod's enemies that the enemy loader refused (Mirage Arena Addon)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | mods (OpenKH compatibility); no gameplay gate advanced. |
| **Owner** | Claude (thread "Mirage Arena hub", for burba). |
| **Prerequisites** | T731-T752 (OpenKH mods), T1383 (host API 1.8, mod spawns' serial range). |
| **Build/source identity** | local main after 1644651a; the selected install of 1.5+2.5 validated at each run (`source-manifest-02.json`). The mod tested: Kité's Mirage Arena Addon, a public OpenKH mod (GitHub Kite2810/Mirage-Arena-Addon-KH2FM_PC_Global at b218fe1), kept outside the checkout in private scratch storage. None of its files are in Git. |

## What changed

burba asked the multiplayer mod's Mirage Arena (T1383, mod MP-006) to use the addon. Its enemies are KH2 objects made from BBS and DDD ones. Spawned with the addon on, three were refused as they loaded:

1. **Meow Wow** (`M_MEOWWOWS`): "native clock outside admitted profile (start 0, fps 50, return 19, length 19)". The motion's loop point (19 frames at 50 fps = 22.8 ticks) lies past its length, counted in its own frames. Every installed motion loops on a whole tick inside its length, so that check is now made by holding the loop point there (`enemy_battle.rs`, `loop_top` rounded and capped at the length). A motion with no length, an unbounded one or a non-finite clock is still refused.
2. **Noheart** (`B_NOHEART`): "collision shape 8 bone outside skeleton". No installed object names a bone past its skeleton; such a shape of a mod's is left out as one of no size is (`enemy_combat.rs::collision_shapes`).
3. **Behemoth** (`B_BEHEMOTH`): "evaluation skeleton/frame mismatch" while the root path of each clip was read. Its motions are for another skeleton (the mod checker's note too). The root is read with `motion_eval::evaluate_shared` over the model's bones, which is `evaluate` itself when the skeletons match and otherwise poses the bones the motion fits (as the field's posing already does for mod motions, T750).

Installed objects take the same paths as before: all three relaxations are of conditions no installed file meets.

## Evidence (private, outside the checkout)

Scratch runs under `%SystemDrive%\kh2-codemods-scratch\arena\runs\`: `t3` (before: Meow Wow and Noheart refused), `t4` (after the first two: Behemoth refused), `t5` (after all three: Behemoth, Hareraiser, Wild Bruiser, Axe Flapper armed), `t6` and `t8` (the mod's Unversed and Boss practices from its menu: Flood, Scrapper and Twilight Thorn armed and fighting). Logs `room2.jsonl` (`enemy_battle_enabled`, `enemy_battle_rejected`), captures beside them.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt` (the two files) | PASS |
| `cargo build --locked --release -p main` | PASS |
| `cargo clippy -p main --all-targets --locked -- -D warnings` | only the known findings in other files (reaction_command.rs, world_map/made.rs, boss.rs) |
| Addon's enemies spawned in a game (runs above): 12 of its 12 present models load and fight | PASS |
| An installed enemy unchanged | NOT RUN separately; the Heartless waves in `t6`'s sibling runs (T1383 `a7`) used the same paths before the change, and the relaxed conditions are never met by installed files (not measured over the whole roster) |

## Uncertainty

- The capped loop point is a guess at what the addon's author meant; the original game's behaviour for such a motion is not known.
- Behemoth's poses beyond the shared bones are the bind pose; how it looks was seen only in two captures.
- Five models the addon's object list names (M_YM, M_BSS, M_TRIPLEWRECKER, B_PRISONER, B_ARMORED_VEN) are not in its repo and were not tried.

## Verdict

PASS for the three load refusals; NOT RUN for a roster-wide check of installed enemies.

## Next

The addon's playable characters (P_EXROX, P_EXVAN, P_EXVEN) as party bodies; its Roxas motion set (forward curve joint outside skeleton) is still a mod-checker gap.
