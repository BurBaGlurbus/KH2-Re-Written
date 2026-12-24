# T857 — Gummi flight: calls 3:93–95, 3:98, 3:106, 3:114, 3:135, 3:166, 3:167; objects 524, 1401, 1402 run (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T857 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 27) |
| **Prerequisites** | T855 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125w` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r27d` (the nine wrappers and their routines);
- `r27e`, `r27f`, `r27g.txt` (the gummi sound banks: FUN_1401dc5b0 → FUN_1401e0880 over the 27-slot table DAT_1407282f0, FUN_1401dd510, FUN_1401de150).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g34-r1l1`, `g34-r1l2`, `g34-r1l3`, `g34-r2l1` (`.out` / `.err`).

## What the original does

| Call | Function | What |
| --- | --- | --- |
| 3:93 / 3:94 | FUN_140228320 / FUN_140228390 → FUN_1401f6890 | a record (the object, kind 1 / 0, a value, a place, a value) on the list DAT_140aee728, 64 at most |
| 3:95 | FUN_140228400 → FUN_140214cc0 | byte +6 of the object's `enemyparam.bin` record (obj+0x448) |
| 3:98 | FUN_140228a30 → FUN_1401ffdb0 | the ship's +0x140c bit 1 |
| 3:106 | FUN_140228c60 → FUN_1401fd7e0 | the ship knocked back along a way (unless in state 5): its push (+0x458), state 5, invincibility |
| 3:114 | FUN_140228570 → FUN_1402144f0 | unless obj+0x470 bit 11, the enemy's score goes to the result (DAT_140af7140) and the ship (FUN_1401ff7f0) |
| 3:135 | FUN_140228670 → FUN_140214570 | unless bit 11, the record's +0xd prizes of kind 0 and +0xe of kind 2 (FUN_14020d560); a ship share moves some from the first to the second (FUN_140225e20 / FUN_140226080) |
| 3:166 | FUN_1402288a0 → FUN_1402146a0 | with obj+0x21c set, a prize table's drop (FUN_140208240), else 3:135's |
| 3:167 | FUN_1402288c0 → FUN_140214d20 | obj+0x21c != 0 |

**The sounds (3:172).** FUN_1401de150 takes `bank × 1000 + id`. The bank is looked up in the flight's own 27-slot table (DAT_1407282f0, FUN_1401e0880), and the voice comes from a pool of 25 (FUN_1401dd510). The flight has a sound system of its own, apart from the field's.

## Changes

- `data::gummi_table::EnemyParam::raw`: the whole 64-byte record.
- `gummi::script`:
  - the nine calls;
  - `State::marks`;
  - `Frame::record` (obj+0x448);
  - `Event::ShipKnock`, `Reward` and `Prizes`.
- `gummi_flight`:
  - gives each script its object's enemyparam record;
  - logs the new events (`gummi_ship_knock`, `gummi_enemy_reward`, `gummi_enemy_prizes`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p data -p gummi -p enemy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1-1 (`g34-r1l1`) | PASS: no object is short of calls any more; 12 types run (524 too: 22 starts); 635 starts; no fault |
| Routes 1-2, 1-3, 2-1 | PASS: 524 (17 / 39 / 10 starts), 1401 (1-3), 1402 (1-2, 2-1) run; no fault. Still short there: 1405 (21 calls), and 523 / 1399 (route 2-1, 10 calls) |
| 3:106 / 3:114 / 3:135 in a run | NOT RUN: none was called in these four stages (0 records) |
| 3:172's sounds played | NOT RUN: the flight has no sound system; they are logged |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] 3:93 / 3:94's list, 3:98's ship bit and obj+0x21c: their readers and writers are not traced. 3:98 and 3:167 answer 0, and 3:166 drops nothing.
- [U] 3:106's knock is logged; the ship is not moved by it.
- [U] 3:135's ship share is not read. 3:114's score is logged, not added to the result.

## Verdict

PASS for the slice: three more types run, and route 1-1 has none left short of calls. The sounds are not played.

## Next

#142:
- the flight's sound system (banks by number, 3:172, the ship's own sounds);
- 1405's 21 calls, and 523 / 1399's 10;
- the score and prizes into the result.
