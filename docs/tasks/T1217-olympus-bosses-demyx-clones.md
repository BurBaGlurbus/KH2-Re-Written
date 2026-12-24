# T1217: Olympus' boss and clone fights end by their own missions: the defeat aid takes bosses and script-made enemies, and made enemies leave the list when gone

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1217 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1213, T1215 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 14d1a10f |

## Problem

T1211's sweep got past three Olympus fights only by forcing the mission
end:

- HE07_MS103 (Cerberus, step 232) and HE18_MS108 (Hydra, step 264).
  `KH2RW_TOUR_DEFEAT` took objentry types 3, 4 and 0x15. Cerberus
  (B_HE020) and the Hydra are type 12, which `enemy_battle::supported`
  makes as fighters, so the aid never downed them.
- HE17_MS105 (Demyx, step 255). The mission's count 0 starts at 100. Each
  signal 0x4b (DEAD_ENEMY) takes 1 off it (4:20); 0xe at zero clears it,
  and the 80-second timer's 0x4a fails it. Demyx (B_EX120, `atk_final`)
  makes up to 7 water forms (M_EX880_DANCER, objentry 1184, type 4) at a
  time with 1:218, 100 in all. His trigger 10 takes one off his
  "standing" count for each 0x4b; a form that leaves without dying
  (`water_small_leave`) also gives its place back to the 100.
  - The aid judged a fighter by its spawn record. The water forms have
    none, so it never downed them.
  - With the aid fixed, 63 forms fell and Demyx then made no more. The
    room's actor list holds 64. `reap_gone` frees only actors the area
    placed (spawn serial non-zero), so dead forms kept their places, and
    1:218 found the list full. Demyx's count of those standing never fell
    below 7, and the timer ran out (run h254e, TIMEOVER at tick 5045).

## Change

- `KH2RW_TOUR_DEFEAT` [Tour aid] (`area_enemies.rs`) judges a fighter by
  the actor's own objentry type: 3, 4, 12 and 0x15. Actors a script made
  have one too.
- `KH2RW_TOUR_DEFEAT_SPARE=<model>,..` [Tour aid]: these models stay up.
  This is for a boss whose fight ends by the enemies he makes: Demyx in
  HE17_MS105.
- `GalleryActor::script_made` (`enemy_gallery.rs`): set when another
  object's script made the actor. `reap_gone` frees such an actor when its
  object is gone, as it frees the area's own (FUN_1403bfd30 frees every
  leaving object). Inspection actors (F3) still stay.

## Steps

1. Disassembled HE17_MS105's mission script, its count and timer records,
   and B_EX120's `atk_final`, trigger 10 and `water_small_leave`.
2. Disassembled M_EX880_DANCER's `dead` and `leave` acts.
3. Read objentry types for B_HE020, B_EX120 and M_EX880_DANCER.
4. Ran the story steps unattended. Step numbers are 0-based; the census
   line is one more.

       KH2RW_STORY_STEP=231 KH2RW_TOUR_DEFEAT=300:30 ... --frames 1200    (HE07_MS103)
       KH2RW_STORY_STEP=263 KH2RW_TOUR_DEFEAT=300:30 ... --frames 1200    (HE18_MS108)
       KH2RW_STORY_STEP=254 KH2RW_TOUR_DEFEAT=300:20 KH2RW_TOUR_DEFEAT_SPARE=B_EX120 ... --frames 6000   (HE17_MS105)

## Evidence

Private run logs, outside the checkout: `kh2-story-flags-out/runs/h231*`,
`h254*` and `h263*`.

- h231z: Cerberus falls at tick 300 (signal 4, argument 351).
  HE07_MS103 ends with code 16 (bonus "Defeat Cerberus"), and story signal
  16 moves the story on.
- h263z: the Hydra falls at tick 300 (argument 352). HE18_MS108 ends with
  code 16, and story signal 16 takes the story to the world map.
- h254e (before the reaping change): 63 forms fall by tick 480, the list
  holds 64 actors, Demyx stops, and TIMEOVER comes at tick 5045.
- h254f: 100 DEAD_ENEMY signals arrive and count 0 reaches 0. COUNTMIN
  (0xe) comes at tick 602, HE17_MS105 ends with code 7 ("Defeat Demyx
  (Olympus)"), and story signal 7 moves the story on.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p main --all-targets --locked -- -D warnings` (clean worktree at 14d1a10f with this change and T1218. HEAD alone does not build: another thread's uncommitted `gummi_table.rs` was copied in for the check) | PASS |
| Story runs h231z, h263z, h254f (above) | PASS: each mission ends by its own signal, with the defeat aid |
| `cargo test` | NOT RUN (standing rule: only the tests covering a change; none covers these paths) |

## Uncertainty

- The aid downs everything at once, so these runs say nothing about the
  fights themselves: damage, the forms' attacks, or the timer's pace
  against a real player.
- Comparing these fights against the installed game is NOT RUN.
- Reaping script-made actors changes every fight with made enemies. Only
  HE17 was run.

## Verdict

PASS for HE07_MS103, HE18_MS108 and HE17_MS105 in test runs with the
defeat aid. The P11 gate is not advanced.

## Next

T1218 (Phil's training, HE00_MS104A/B). Then the other worlds' gimmick,
protect and gauge missions from T1211's list.
