# T1299 — Zexion's capture takes Sora, so his book comes (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1299 |
| **Gate** | G-BOSS, no gate advanced |
| **Owner** | Claude (issues pass 2026-12-14, round 3) |
| **Prerequisites** | T1063 (enemy reaction commands), T448 (boss decks) |
| **Build/source identity** | Steam KH2FM, build 15194255; rewrite on local `main` |

Private evidence (outside the checkout): the pass's script listings of B_EX370 and B_EX410 (`tmpex`), the object rows printed by `objentry_row`, and the run logs `zx3`..`zx12` in the pass's run folder.

## Found

- Zexion (B_EX370, hb34) reaches his book (`atk_dic_start`) only from `rvg_normal` while his vision word (AI +40) is set. `start_illusion` sets that word, 60 frames after its start. His capture orb (B_EX410, entry 2430) starts the illusion by shouting `start_illusion` when it holds its target.
- `atk_capture` makes an orb only for a target that passes his check at word 14110: it must exist, not be dead, not be invulnerable, not be held already, and its `obj_part` (1:213, the entry's +0x4c) must be 1, 2 or 3. The orb gets that id as unit argument 1. Its `atk_kadowakasu` then finds the target again with `obj_search_by_part` (1:210).
- In the object table, every Sora entry (P_EX100 and its forms and world outfits) has +0x4c = 1, Donald 2, Goofy 3 and Roxas 14.
- The orb holds its target with `obj_motion_capture(orb, target, 255)`: slot 255 of the orb's own set.

## Cause

Three gaps in the rewrite stopped the chain:

1. Sora's stand-in in the enemy scripts had character id 0. Zexion's check failed, so he never made an orb.
2. `obj_search_by_part` did not look at Sora. The orb found no target and left at once.
3. Captures of Sora are collected in the maker's brain. The host looked slot 255 up in Zexion's set, not the orb's, so the hold never played.

## Changes

- `enemy::Env::player_part` gives Sora's character id (1 by default). Sora's stand-in takes it each time a script reads him.
- `obj_search_by_part` finds Sora first when the id is his. The player object heads the engine's object list.
- The room host reads the id from the body on screen (`DriveRoom::shown_character`, the entry's +0x4c). Summons pass it too.
- A capture of Sora by an object the script made is kept with that object's entry (`take_made_captures`). The host plays it from the captor's own captures.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --release --locked` | PASS |
| `rustfmt --check` on the touched files | PASS |
| `cargo clippy -p enemy --locked -- -D warnings` | PASS |
| `zx3`..`zx8` (before): hb34, `KH2RW_AREA_ENEMIES=1 KH2RW_ENEMY_BOSSES=1`, `--enemy-combat-tour`, up to 5400 frames | No orb was made; only `atk_capture`, `atk_capture_all`, `mode_revenge_boss`, walks and back steps. |
| `zx12` (after): the same set-up, Sora HP 999, `KH2RW_RC_PRESS=*`, 2400 frames | PASS. The orb catches Sora at 386, but the capture is not yet in his kit. The kit is rebuilt with the orb's captures. The orb catches him again at 876 and the hold plays (slot 255, in the kit). `start_illusion`, `atk_fly_target` and `atk_dic_start` follow (1067). Reaction 714 "Turn" is offered at 1126 and taken. The book's deck rows come up (Phantasm, Plan, Enigma, Mystery, Grab, Riches, Horror, Spirit) and two are executed (773 at 1281, 767 at 1821). |
| A comparison with the installed game | NOT RUN |

## Uncertainty

- [R] The first catch in a room comes before the kit holds the orb's capture, so that hold does not play. The orb is not an area spawn, so its captures are read only once it appears.
- [U] The tour takes "Turn" every ten frames, so the deck rows change on every take. A hand-played fight is NOT RUN.
- [I] The player object is taken to head the engine's list, as Sora's object is made first. No list walk was traced for this.

## Verdict

PASS at build and unattended-run level. Zexion's book and its deck are reached and taken in a run.

## Next

#190's other items: B_EX400's Merge, B_EX420's deck, the eh19 chain after 561, Riku's side at the final Xemnas, camera 3 and the area-change capture.
