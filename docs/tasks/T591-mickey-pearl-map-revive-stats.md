# T591 — King Mickey: Pearl ends on the map, the revive on Sora, Mickey's own numbers

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #187. Gate: development of the
test room's Mickey turn; no final gate is inferred. Prerequisites: T483, T501, T572. Build identity: detached
worktree from local `main` `6147db12`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255),
validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t591\`
(`t591-notes.md`; decompiles `out\d1`..`out\d7`; `out\refs1.txt`, `out\matrix.txt`, `out\str.txt`; `data\` with
file_dump extracts of `obj/P_EX200.mset`, `00objentry.bin` and `00battle.bin`). Plain Ghidra 12.1.4 headless on a
private read-only project copy (`ghidra-kh2-t591`), no MCP. Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t591\`.

## What the executable does

- **Pearl on the map.** Pearl's attack is a YS::ATTACK_MAGIC (FUN_1404371b0), which sets flags bit 8, so hitting an
  actor does not stop its map test. Its update (FUN_1404376b0) runs FUN_1403d0bb0 whenever the attack moved more than
  two units since the last frame (bit 2, FUN_140437a80): the segment from the last position to this one against the
  map's attack polygons (FUN_140171090 class 4). ATKP 1151 has flags bit 0 and no reach. A contact (FUN_1403d1960)
  sets the wall bit, or the floor bit on surface class 1, and starts the hit element of the attack's container
  (the owner's, Mickey's) for that surface: element 4 of his PAX. The next frame the flight sees `attack_is_hit_bg`
  (FUN_140432420), kills the orb's effect at once (no fade), and the thread ends.
- **Pearl is never reflected.** FUN_1403d2140 sets an attack's reflected bit (9, read by FUN_1404325c0) only when
  its row's RefactSelf (+0x13) is not 2. Both rows of ATKP 1151 have 2. The clash table DAT_1405c5e98 lets a type-1
  attack clash only with type 3 (a super guard).
- **Hit on its own target.** The hit callback (L894) gets the struck object; the room now passes it.
- **The revive.** 30 frames after motion 0xc0's trigger 6, Mickey's program starts element 7 of his container bound
  to Sora (`obj_effect_start_bind_other`, 1:149 -> FUN_1403b6670), then FUN_140416100: controls back to Sora
  (FUN_1403bd2e0), Sora plays Mickey's motion slot 0xfd with blend 0 (FUN_1403c6cc0), then motion 0
  (FUN_1403c8310), FUN_1403db2f0 starts event "10" of Mickey's P_EX200.a.us with Sora, and FUN_1403a5650(10) fills
  every party record's HP and MP. P_EX200.mset uses variants (FUN_1403c7c50): slot 0xfd is its entry 0xfd x 4,
  which holds clips for Sora's rig ("0010") and his Keyblade ("0011").
- **Mickey's numbers.** FUN_1403c1d90 builds them from his record like any party record: Strength, Magic and Defence
  are the LVUP row of character 4 at the record's level (FUN_1403ed2e0) plus the record's bonus bytes (+9..+0xb),
  then each weapon, armour and accessory's stat row (FUN_1403c1190).

## Changes

- `player::pearl`: `MOVE_STEP`, `map_segment`, `met_map`, `on_map`; module doc for the map and reflect rules; a
  unit test.
- `test_room::wall_hit`: `map_contact`, FUN_1403d0bb0's test shared by the Keyblade and Pearl; `Row` and `row` are
  public. `EffectRequest::Wall` takes a `container` (Mickey's PAX for Pearl).
- `test_room::magic_room`: `struck` / `last_struck`, the struck object of each spell hit (room enemy or gallery
  actor), filled where the hits land (`test_room.rs`, `enemy_battle_hits.rs`).
- `test_room::mickey`: an orb bounces when the struck object is its target; an orb that meets the map plays the
  map-hit element and ends next tick. At the revive: element 7 on Sora, full HP and MP for Sora and the members, and
  Sora's stand-up from Mickey's slot 0xfd once his own kit is back. Mickey's Strength, Magic, Defence and resists
  stand in Sora's while he plays.
- `test_room::boss`: capture slots are found through FUN_1403c7c50's variant pick, and King Mickey's set
  (character 4) is read for captures; the area's Mickey object (memt slot 10) is registered.
- `data::battle_tables::character_level`: FUN_1403ed2e0 in full, with a unit test. `drive_room::FormSources` keeps
  Mickey's LVUP rows and his new-game record.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` (`test-591.txt` in the run folder) | PASS (the `frame_limit` test passed in the full run) |
| New unit tests: `pearl` map segment, `character_level` fallbacks and level hold | PASS |
| al03 Volcanic/Blizzard Lord tour, 3400 frames (`run4.jsonl`: `mickey-al03.json`, `--boss-fight`, `KH2RW_TOUR_DEFEAT=240`, `KH2RW_TOUR_MICKEY=1`, `KH2RW_ENEMY_BOSSES=1`) | PASS: orbs bounce on struck targets (`pearl_bounce`); four orbs meet the map (three walls, one floor; `pearl_map_hit`), element 4's sound plays at each contact, and they end the next tick (`pearl_map_end`); Mickey comes with HP 60 and Str 4 / Mag 7 / Def 4 (Sora's were 5 / 7 / 2); at the revive (tick 2993) element 7 starts on Sora with its sound, MP back to 100; Sora plays the stand-up clip from tick 3059 to about 3340, then Idle |
| A reflect ending the orb | NOT RUN: by the data it cannot happen |
| The look of the map spark, element 7 and the stand-up against the game | NOT RUN |

## Uncertainty and what is not built

- The room's no-save start has no record for Mickey; it now uses his plrp new-game row (HP 60, MP 100, level 1),
  as it does for Donald and Goofy [test-room choice]. With a story save his own record is used.
- Pearl's damage to the lords did not change in the tour: Mickey's Magic (7) equals the room Sora's.
- The stand-up starts when the room's base kit is rebuilt (about 65 ticks after the hand-back), not on the frame.
- Element 7 keeps playing across the body swap (its flag 0x200); whether Mickey's leaving (vt+0x38,
  FUN_1404151e0) ends it is [U]. No clank on the map: Mickey is no weapon object (obj+0x6c8 bit 6) [I].
- Not built: event "10" of P_EX200.a.us (FUN_1403db2f0), Mickey's own abilities, KO'd friends' state after the
  revive, Sora's body in slot 0xfc while Mickey plays (the room has one body), the list-style deck art.
- Hits count for the bounce only when the room counted them (a recorded repeat hit does not) [I].

## Verdict

PASS for the change: Pearl ends on the map and bounces by the struck object; the revive starts element 7, refills
HP and MP and plays Sora's stand-up; Mickey's own numbers apply; no hand play and no side-by-side with the game.

## Next

Event "10" at the revive; Sora's body in slot 0xfc; the deck art.
