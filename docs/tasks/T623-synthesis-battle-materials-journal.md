# T623 — Synthesis: materials won in battle reach the stock, the Journal's Synthesis Notes follow a synthesis

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #165. Gate: development of the
shop in the test room; no final gate is inferred. Prerequisites: T360 (shops), T452 (synthesis), T570 (a synthesis
made in a run). Build identity: detached worktree from local `main` `165c6c8a`, package 0.1.2. Source: the selected
Steam KH2FM build (Steam build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t623\`
(`py\drops.py`, the przt / enmp / item scan that names the rows dropping synthesis materials). Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t623\` (`run.ps1`; `b1-drive-crash`, `b2`, `b3`, `b4`, `b5`,
`m1`, `m2`, `p1`..`p3`, `q1`..`q3`, each with its `.jsonl` and `cap-*`; the saves `b2.sav`, `b4-shop-close.sav`;
keys `b3-keys.txt`, `b4-keys.txt`; contact sheets `sheet-b3.png`, `sheet-b4.png`, `sheet-m2.png`; `fmt-623.txt`,
`clippy-623.txt`, `test-623.txt`).

## What the executable does (already traced, used here)

- A kill's prize routine FUN_1403dc170 rolls the przt row's three items (chance x Lucky Lucky) and drops each won item
  in its treasure box (FUN_1403f8170); Sora takes a box within 120 (FUN_1403f7df0 -> FUN_1403f8770 adds the item).
  This is the same for any enemy; the room's single test enemy already did it (`prize_room::kill`).
- The workshop hands every material in the stock to the Moogle when Synthesize opens (FUN_1402ad830), and the
  Journal's Synthesis Notes read the live save's synthesis block (FUN_1403397b0).

## Changes

- `test_room::enemy_battle_hits` (**bug fix**): an item won from a battle actor's kill (the area's enemies, crowds,
  bosses' adds) only logged `gallery_item_drop`; it now drops its box as `prize_room::kill` does, so the room's
  existing box code lands it and gives it to Sora.
- `test_room::shop_room` (**bug fix**): when a workshop closes, the camp's copy of the Synthesis Notes numbers is read
  again from the block just written (`game_save::JournalSave::synthesis`, split out of `JournalSave::read`). Before,
  the camp kept the numbers it read when the room started, so the Journal did not show a synthesis made in the same
  session.
- Tour aids: `KH2RW_TOUR_STOCK` now gives n of each material the stock lacks (a material won in battle keeps its own
  count); `KH2RW_TOUR_FIELD_JUMP=<tick>:<world>:<area>:<entrance>` makes an unattended run leave as a door to that
  place does (`game_save::jump_to_field`: the save image, stock and all, to `--save-dump`, and the run stops), so the
  next run can `--load-image` it.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS (every binary) |
| `cargo build --locked --release -p main` | PASS |
| `b2`: hb08 (`area-hb08-01.json`, `--enemy-combat-tour`, `KH2RW_AREA_ENEMIES=1`, `KH2RW_PARTY_COMBAT=1`, `KH2RW_TOUR_TAP_ATTACK=10`, `KH2RW_TOUR_FIELD_JUMP=1790:2:6:0`, `--save-dump b2.sav`) | PASS: a Shadow's kill drops a Dark Shard (item 280, przt row 2 at 4 %) at 1341; Sora takes the box at 1523 (`item_pickup`, stock 1); the run leaves at 1790 with the save |
| `b4`: `b2.sav` loaded (`area-tt06-s.json`, `--party-camp-tour`, `KH2RW_TOUR_SHOP=500:6b`, `KH2RW_TOUR_STOCK=9`, keys `b4-keys.txt`) | PASS: Free Development's Garnet Ring page lists Dark Shard need 1, stock 1 (the battle's; the other materials 9 from the aid); after Synthesize the Dark Shard stock is 0, result bit 32 (Garnet Ring) made, 16 EXP; the shop closes and writes the save; the camp's Journal, Collection, Synthesis Notes show Moogle Level 1, 60 types of materials, 29 collection lists, 1 synthesized recipe (`sheet-b4.png`) |
| `b5`: the save the workshop wrote at its close (`b4-shop-close.sav`) loaded in a new run, Journal opened | PASS: the same four Synthesis Notes lines (`cap-b5\test-room-01.png`) |
| `m2`: bb01, Sora presses Triangle at the field Moogle (`KH2RW_TOUR_SHOP_POINT=60`), then Synthesize | PASS: Monty's Moogle Shop (102, synthesize on) opens from the field; Synthesize opens on Materials / Material Log / Lists (`sheet-m2.png`). tt06's first shop point (`m1`) is the item shop 106, which has no Synthesize |
| The Moogle's level-up and a save image holding the level | Seen in T570 (`syn4`, `syn5`); not in these runs (16 EXP of 40) |
| A recipe whose every material was won in battle | NOT RUN: the recipe's other materials came from the aid (Mythril comes from chests and Free Development, not enemies) |
| Hand play; side by side with the installed game | NOT RUN |

## Found, not fixed (outside this issue)

- `b1-drive-crash`: hb08 with `KH2RW_TOUR_DRIVE=3` (Limit Form) panics in `sora_sounds` (`game.poses[&key]`, no
  entry for the pose key) right after the form change at tick 215 (`b1-drive-crash.err`).
- `q1`..`q3`, `b3`, `b4`: a save image placed at tt06 (entrances 0 to 3) loads with Sora's arrival run carrying him
  straight into the nearest exit (to tt03, tt04, tt07, tt08 within 18 to 64 ticks; tt03's entrance 2 does the same
  into tt37). This is the path a door to another world takes (`jump_to_field` then `--load-image`). In `b3` the
  workshop opened during that change of area and the camp then stayed refused; `b4` opens the workshop after the
  arrivals settle.

## Uncertainty

- The box for a battle actor's kill uses the single test enemy's code (FUN_1403f8170's random throw) [D for the
  rule, I that battle actors share it, as FUN_1403dc170 does not tell them apart].
- `KH2RW_TOUR_STOCK` and `KH2RW_TOUR_FIELD_JUMP` are tour aids, not game rules.

## Verdict

PASS for the change: battle actors' item drops now land as boxes and reach the stock, a material won in battle is
handed to the Moogle and spent by a recipe, and the Journal's Synthesis Notes follow a synthesis in the same session
and from the save the workshop wrote. No hand play and no side-by-side.

## Next

#165: a hand check by burba. The two bugs above (the Limit Form tour panic, the arrival run out of a loaded place).
