# T1351: Which missing script services the game calls; the prize ratio and the shown reaction command (#210)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #210; enemy and mission script services (T262, T700). |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | `enemy::trap_table` (828 slots), `enemy::traps`. |
| **Build/source identity** | local main after a2ce85a2; installed Steam KH2FM PC exe and its packages, selected source validated by the census run. |

## What was found

- **The PC's trap tables.** Each table is 16-byte entries (routine address, flag word). Every table's flag words match
  `trap_table.rs` slot for slot: tables 0, 1, 2, 4, 6, 7, 8 and 10 were checked, with no mismatch. The 99 slots with
  no handler were each read out to their routine. The addresses are kept with the private evidence.
- **The census** (`cargo run -p data --release --example trap_census -- <Steam-root> <manifest> [--names] [t:i ...]`):
  - It reads every record of the selected source and takes each BAR's type 3 entries (bdscript). It sweeps their code
    linearly, so act callbacks passed as numbers count too.
  - Of the 99, only 26 are called by any installed script. The other 73 are never called.
  - Among the 26:
    - The magic scripts (`fire`, `blizzard`, `thunder`, `cure`, `magnet`, `reflect` and their `1` copies) call 1:138,
      1:139, 2:30, 2:66, 2:94, 0:100 and 1:343. The rewrite plays the spells itself (T132), not through these
      scripts.
    - The skateboard (`F_TT010`, `N_EX690/740_SKATE_R`) calls 1:302 and 6:32 to 6:48. The rewrite rides the board
      itself (#173), and `enemy_battle` keeps F_TT010 out of the script world.
    - The ending's `es_staffroll` and `es_ura_movie` call 0:101 and 0:103. `main::ending` makes their choice of signal
      7 or 8 itself.
    - The rest are run by the script world: 1:226 (six Land of Dragons missions), 1:249 (four of them), 1:325 (the
      skate missions and tt06's Olette scripts), 1:337 (hb13_ms902 and three tutorials), 1:45 (wi00_rtn), 1:199
      (f_he110_control), 1:297 (f_tr010), 1:321 (tt04_ms107) and 1:352 (tr02_ms102_free).

## What changed

- 1:249 `status_set_prize_ratio` (FUN_1404308c0):
  - It stores its word as the prize ratio's base (`DAT_142a11418`).
  - FUN_1403aba40 adds every party member's Jackpot to that base. `party_room::prize_rates` now starts from it.
  - FUN_1403abab0 sets it back to 1.0, here on the area change, with the no-game-over flag.
- 1:297 `player_get_rc` (FUN_14042ff10):
  - It returns the reaction command the object's controller shows (`*(obj+0xdd0)+0xb42`, the shown candidate's
    command).
  - The room's reaction slot hands it to `enemy::world::set_shown_rc` every tick.
- 1:352 `area_set_return_tr` (FUN_14042e560), added in a second commit:
  - A jump of kind 3 goes back to the place as it was entered (FUN_1403aa470's copy at DAT_140717038), when that
    place's first program is below 0x33.
  - In Space Paranoids it comes back at entrance 0x32, or at 0x37 from area 5 with program 0x15 or area 8 with 0x16.
  - `world::return_tr` uses the current place for the copy, since the two are the same until the next place begins.
- 1:337 `command_set_side_b` (FUN_140430170), added in a third commit:
  - Sora's command menu shows its second deck (+0xbd4 = 6, FUN_1403b2800(mgr, 6, 0)) with its submenu closed
    (FUN_1403b20f0(mgr, 0)). Neither plays a sound.
  - The service reaches `reaction_command::State::side_b` from enemy scripts and from mission scripts, and the room's
    menu tick calls `CommandMenu::show_second_deck`. A room with no second deck keeps the first.
  - [I] The deck's cursor (FUN_1403b1b80 with the deck's +0x74) is kept when it fits, else the first row.
- `data/examples/trap_census.rs`: the census above.

## Checks

- `cargo clippy -p enemy -p main --lib --no-deps --locked`: no findings in the changed code. The 4 warnings in other
  files are other work's.
- `cargo clippy -p data --example trap_census --no-deps`: no findings in the example.
- The census ran over the installed source in 90 s.
- Story sweep steps in Land of Dragons and Space Paranoids: NOT RUN.

## Uncertainty

- [I] 1:297 answers Sora's shown command for any object, because only Sora has the slot here.

## Verdict

PASS at build level for the two services and the census; the rest of #210's called slots remain open.

## Next

1:226 (Land of Dragons' prize scatter, FUN_140414220's three prize descriptors), 1:321, 1:45, 1:199 and 1:325.
