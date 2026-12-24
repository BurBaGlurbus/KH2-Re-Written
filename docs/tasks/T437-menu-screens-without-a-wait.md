# T437 — Menu screens open without a wait

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("going into the abilities or items menu doesn't go in it immediately, there's a delay then it shows up ... make sure all menus are responsive and fast like the original"). Gate: P30 performance engineering and camp fidelity; no gameplay gate moves. Prerequisites: T073–T088 (the camp), T255/T267 (badges), the layout player (`data::sprite_sequence`). Build: branch `perf/menu-open` from local `main` `53fb83e`, rebased onto `fadfcb1` (T434) and then `5c54619` (T435), package 0.1.2, release builds for the runs. Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-menu-open-out\` (`before.jsonl` / `after.jsonl` run logs, their captures `before-cap` / `after-cap`, `hops.py`, `hops.txt`, `checks.txt`); the decompiled player routines are in the private research folder `menu-open-20261107`.

## Run

The room's own unattended camp script (`room <steam> <manifest> <config> --autoplay <dir> --log <run> --frames 5300`, `KH2RW_MENU_TIMING=1`): it opens the camp five times and walks Status and its pages, Config, Items into Equip and its pick lists, Abilities with its list, popup and the SQUARE hops to Items and back, Party, and Customize with its list and popup. A hop is the time from the frame a screen starts closing to the frame the next screen's entry runs (its rows and panel then play their open animations, unchanged).

## Cause

Every hop from the top level took 9 frames: the original's close (rows 7 frames, the party status block 8) and the frame it notices them gone (camp-04 §1.2). Every hop that closes the grey info panel (`STATUS_PANEL`, groups 140/141/142) took 62 frames, about 1.05 s with nothing new on screen: Status into its pages, Abilities' characters into a list or to Items, Items into Equip or to Abilities, Customize into its list, and backing out of each to the top.

camp.2ld's panel close group G142 fades over frames 0–7 and carries a loop end of 60. The layout player took the loop end as the group's end whenever it was set, so the panel, invisible after frame 7, stayed alive for 61 frames, and each screen waits for it before it commits. The executable's group set (FUN_140192050) takes the latest animation end and lowers it to the loop end only when the loop end is earlier [O]; a later loop end never lengthens a group.

No other cost was found: with the camp open, menu frames cost under 0.4 ms, and every tick-to-tick gap over 20 ms in the runs is one of the tour's screenshot ticks. Item pictures are read when asked, 15 frames after the cursor rests, as the original does; none of those reads showed as a long frame.

## Changes

| Change | Where |
|---|---|
| `Player::end`: the latest animation end, lowered to the loop end when that is set and earlier (FUN_140192050) | `source/data/src/sprite_sequence.rs` |
| New unit test `a_loop_end_only_shortens_a_group` (synthetic sequence: a loop end after the animation leaves the end alone; one before it cuts the group short) | `source/data/src/sprite_sequence.rs` |
| `KH2RW_MENU_TIMING`: each camp tick logs a `camp_timing` record (state, substate, buttons, wall-clock ms, the menu's cost). Off by default | `source/main/src/test_room.rs` |

The player is shared by every layout. Of the layouts scanned (camp.2ld, the journal book, the journal curtain, the title), G142 is the only group whose loop end is past its animations, so no other screen's timing changes. The save, shop, world-map, file and Gummi layouts and the `.2d` HUD sequences were not scanned.

## Results

| Hop | Before | After |
|---|---|---|
| Top level → Items, Abilities, Customize, Party, Status, Config | 9 frames (150 ms) | 9 frames (150 ms) |
| Abilities characters → ability list | 62 frames (1,057 ms) | 9 frames (150 ms) |
| Abilities characters → Items (SQUARE) | 62 frames (1,084 ms) | 9 frames (150 ms) |
| Items → Abilities (SQUARE) | 62 frames (1,055 ms) | 9 frames (150 ms) |
| Items → Equip | 41 frames (736 ms), cut short by the script's next press | 9 frames (150 ms) |
| Customize characters → list | 62 frames (1,050 ms) | 9 frames (150 ms) |
| Status list → stat pages | 62 frames (1,053 ms) | 9 frames (149 ms) |
| Status, Items, Abilities, Customize → top level | 62 frames (1,033–1,049 ms) | 9 frames (150–157 ms) |
| Equip ↔ pick lists, ability popup, Customize popup, Party, Config | 9 frames | 9 frames |

The capture at tick 3,660, 50 frames after Sora is picked on the Abilities screen, shows the empty camp before the change and the ability list with its help after it.

## Checks

| Check | Verdict |
|---|---|
| Hop times, before against after (table above) | PASS |
| Captures: the screens after a hop draw as before, sooner | PASS by eye for the Abilities list (tick 3,660); the runs' later captures are not comparable frame for frame, as the script's presses now land on the screens they were written for sooner |
| Layout scan for other groups whose loop end is past their animations | PASS for camp.2ld, the journal book and curtain and the title (only camp G142); the other layouts NOT RUN |
| New unit test `a_loop_end_only_shortens_a_group` | PASS |
| `cargo fmt --all --check` | PASS (after `cargo fmt` wrapped one line) |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS (on both bases) |
| `cargo test --locked` | PASS: 1,309 passed on `a0f3f55`; 1,314 passed, 0 failed, 1 ignored on `fadfcb1` |
| `cargo build --locked` | PASS |
| `cargo run -p main --locked -- --frames 180` | PASS |
| Release launcher with Skate 3 (`tools\Build-Launcher.ps1 -Skate3`) on local `main` | run after the fast-forward, outside this record |
| Journal, save point, shop and world-map camp hops | NOT RUN (the world map's camp is the same menu and the same player) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- The 9-frame hop itself (8 frames of close, then the commit) is the executable's (camp-04 §1.2) and is kept; "immediately" in the report is read as the 1-second waits, which the original does not have.
- The rule comes from the decompiled group set; the frame counts were not compared against a capture of the installed game.
- A screen's own wait also checks sprites this rewrite may not hold (the original's MenuObj); not looked at, since every hop now matches the close length.

## Verdict

PASS: every camp screen change now takes the original's 9 frames (about 150 ms), where the ones that closed the info panel took 62 (about a second). Nothing else on the menus' path costs more than a frame.

## Next

None required. If a hop still feels slow in play, run the room with `KH2RW_MENU_TIMING=1` and compare its `camp_timing` records with this table.
