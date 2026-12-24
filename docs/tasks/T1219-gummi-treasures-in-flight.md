# T1219 — Gummi treasures in flight, the goal's prizes and the found list (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1219
- Gate: the Gummi flight's treasures; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass: "keep working on github issues until they are all closed")
- Prerequisites: T1206 (the Treasure List), T900-T903 (prizes, goal, result hand-over)
- Build/source identity: local `main` at `946321e0` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): Ghidra outputs under the private research folder
  `issues-pass-20261210\out\g6`, `g14`, `g18`, `g19`, `g20`; runs under
  `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\t142*` (`gummi.sh`, route 1 level 1)

## What was left

T1206 left the treasures a flight finds: the 0x79 marks of the result's Treasure List need DAT_140af5330, the list
of treasures found in the flight, and nothing in the rewrite dropped, flew or gave a treasure. Script calls 3:166 and
3:167 answered "nothing carried".

## What the game does

- An enemy's spawn slot copies a 32-byte block to obj+0x200 (FUN_1401e74b0). Its last word, obj+0x21c, is the
  treasure the enemy carries (0 none). Route 1 level 1 has eight carriers, places 1..8, one per treasure.bin row of
  that level.
- Destroyed (FUN_140214350, unless obj+0x470 bit 11) or by its script's 3:166 (FUN_1402146a0), a carrier looks up
  its row (FUN_140208240: the route less one, the level without EX, place = the carried number). If the save lacks the
  row's bit (FUN_1402087c0), a TREASURE_ITEM (FUN_140208a70) is made at its place instead of the prizes; otherwise
  the prizes drop as before. 3:167 answers whether obj+0x21c is set.
- The item (FUN_140208cd0) lives in the rail frame. State 0 starts effect element 0x29, or 0x2a when the row's flag
  has bit 0. State 1 turns its way toward the ship by at most 10 degrees a frame (FUN_140217fa0) and flies at
  15 + 25 f with size 0.7 + 1.3 f, f the distance's share of 300..1500; under 150 it is caught. State 2 pulls it 0.4
  of the way to the ship and shrinks it 0.6 each frame for 30 frames. State 3 opens the item window
  (FUN_140233820), gives the item (FUN_140209290) and puts the row on the found list (FUN_1402081e0), with sound
  0xf36d1.
- The item window (HUD +0x2a8, FUN_140233580) is SEQD 8: groups 0x11/0x12/0x10 for a treasure (0xe/0xf/0xd a rank
  prize, 0x17/0x18/0x16 the first clear's). It shows the kind icon and, 0x12 right, the name for 120 frames, then
  closes. Opening another frees the one up.
- At the goal (FUN_140207400 state 2, once): on a route's first level-1 flight (FUN_140209980) only the first
  clear's prize, FUN_1402082e0(0); otherwise prizes 0..=rank. Each one the save lacks goes on the found list and sets
  DAT_140af4265. FUN_1402082e0(n) is the row of place 0 and slot 6 - n at the level with EX's +100.
- The result's save write (FUN_140210730 state 4) calls FUN_1402080f0 first: every found row's bit is set in the save
  (+0x10f60). When every treasure.bin bit is set and the player has no item 0x58, it gives 0x58. Then the unlocks
  (FUN_140209b50) and, later, the record write (FUN_140209750) with the treasure share.

## Built

- `gummi::treasure`: the carried word, the effect element, the item's run (turn, speed, size, catch), the goal's
  prizes, the item window's groups and time.
- Script calls 3:166 (the drop, or 3:135's prizes when the save has it) and 3:167.
- The flight (`gummi_flight/treasure.rs`): the level's rows and the save's bits at load, the drop on a destroy or
  3:166, each item's frame, the found list, the pick-up sound and log, the goal's prizes. The effect follows the item
  (`fx.rs`). The item window (`visual::gummi_item_window`) opens with the item's name and icon from the list's rows.
- The hand-over passes the found bits as `--gummi-found <bit>,...`. The world map's save write sets them before the
  unlocks and the share.
- Load lines: the carriers (group, slot, place) and the level's placed treasures with their saved state.
- Tour aid `KH2RW_GUMMI_TREASURE_SHOT=<ticks>`: every so many ticks a 1e6-damage shot at each live carrier.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p visual -p main --all-targets --no-deps -D warnings` | PASS |
| Route 1-1 load: carriers and rows | PASS. Carriers in groups 105, 114, 119, 122, 132, 139, 141, 150 (places 1..8); rows places 1..8, bits 317..324, none saved |
| `t142a`: autoplay without the aid | PASS as a negative. Carriers spawned (groups 105, 119, 139, 141) but the autoplay ship did not destroy one, so nothing dropped |
| `t142b`: autoplay with `KH2RW_GUMMI_TREASURE_SHOT=30` | PASS. Four carriers were live at a shot tick (places 1, 3, 6, 7). Each dropped its treasure instead of prizes (`gummi_treasure_drop` at 3000, 4980, 6360, 6420), each flew to the ship and was found (`gummi_treasure_found` at 3404, 5078, 6456, 6523, found list 317, 319, 322, 323), the item window opened each time with the row's name, and sound 997073 (0xf36d1) was asked for each pickup |
| `t142c`: the same, with the goal's prizes, captures at 4990, 5040, 5085, 5130 | PASS. The capture at 5040 shows the treasure's glowing box on its way in. At 5085 the window's bar is up in its appear. At 5130 it reads "OBTAINED", the kind icon and "Blizzard/G". At the goal (9314, no save, so a first flight, rank 0) `gummi_goal_prizes` added the first clear's prize, bit 6: found list 317, 319, 322, 323, 6 |
| The world map's save write with `--gummi-found` | NOT RUN. Unattended flights don't hand back to the world map |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] The effect's turn is the rail frame's (as the goal's), and it is stopped when the item is done.
- [I] The found list skips a bit already on it.
- [Not built] Giving the item itself (FUN_140209290; 0x62 also gives 0x6a..0x6d), FUN_1402080f0's gift of 0x58, the
  result panel's prize notices (FUN_140239580: each found prize's window, sound 0xf372f, a 60-frame hold Decide
  skips) and its state 8 box with the 0x79 / 0x7a marks.
- The kill in `t142b` comes from the tour aid, not from shots the ship landed.

## Verdict

PASS at run level for the drop, the flight, the found list, the item window and the goal's prizes. The world map's
write of the found bits is built but not run. #142 stays open.

## Next

The result panel's prize hand-out and state 8 box in the world map, then the items themselves once the Gummi
inventory is built.
