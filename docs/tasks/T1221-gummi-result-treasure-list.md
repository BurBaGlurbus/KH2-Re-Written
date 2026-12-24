# T1221 — The Gummi result's Treasure List box and the found marks (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1221
- Gate: the Gummi result panel; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass: "keep working on github issues until they are all closed")
- Prerequisites: T1206 (the Treasure List), T1219, T1220
- Build/source identity: local `main` at `5f247095` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g3`
  (FUN_140238500), `g21` (FUN_14023c290, FUN_14023c080, FUN_1402087e0, FUN_1402076c0, FUN_1402338e0), `g22`
  (FUN_1401ffe40), `g23` (FUN_1402378a0, FUN_140211b40 / b20); run
  `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\t142e*`

## What the game does

- gb::MENU_RESULT (FUN_1402378a0) sets +0x1c4 from the pad's Decide bit at the start of each frame and clears it at
  its end. State 5 runs the columns and the prize hand-out (FUN_140239580); once +0x1c5 is set, state 8 runs both
  again and FUN_140238500 every frame.
- FUN_140238500 makes the box once: group 0x5c then 0x5d, 0x55 right, with Triangle's glyph and message 0x184b.
  It plays 0xf3731 unless the ship idles (FUN_1401ffe40: ship +0x5d8 == 1), which it does only in the opening's
  window. When a prize went on the found list at the goal (FUN_1402076c0, DAT_140af4265) it adds the 0x7a part,
  0x55 right. Triangle opens the list (FUN_140211b40 -> FUN_14023c500) or closes it (FUN_140211b20 ->
  FUN_14023b780), toggled by +0x169.
- The list's panels (FUN_14023c290 the treasures, FUN_14023c080 the rank prizes) count a row as obtained when the
  save has its bit (FUN_1402087c0) or it is on the found list (FUN_1402087e0). An obtained row shows the 0x74 mark and
  its name. A found row also carries the 0x79 mark at its text place. On the prize panel that mark takes the slot of
  the NEXT marker (0x7b), which goes to the lowest prize neither saved nor found.
- FUN_1402338e0, which ends the hand-out, is "the item window's state is not 0".

## Built

- `visual::gummi_treasure::Entry` has `found`. The list counts found rows as obtained and lays the 0x79 marks.
- `ResultPanel::show_treasure_box`: the box, sound 0xf3731 and the 0x7a part.
- The world map's result builds its Treasure List from treasure.bin, item.bin, `gumi.bar`, the loaded save's bits
  and `--gummi-found`. Once the hand-out ends, the box comes up and Triangle opens or closes the list. Up and down
  scroll it.
- The hand-out now ends only when the item window is fully closed (FUN_1402338e0).
- Decide is read on the frame it is pressed, as +0x1c4 is.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p visual -p main --all-targets --no-deps -D warnings` | PASS |
| `t142e`: world map, `--gummi-result 1:1:0:12794:2:40:3:1:0`, `--gummi-found 6,317,319`, the test save; Triangle at 700, Down at 830, Decide at 1040 | PASS. Prize 0's notice at 512; the hand-out ended at 651, once its window had closed (120 frames and the close), and the box came up then with `prize_found: true`. Triangle at 700 opened the list. Decide at 1040 closed the result, and the after-clear menu followed |
| Captures | PASS. At 815 the box reads Triangle's glyph and "Treasure List" under the 0x7a "COMPLETION BONUS!" part. The treasure panel lists Gravity/G (the first clear's prize), Thunder/G and Blizzard/G checked and named, each with the blinking 0x79 "OBTAINED" tag, and the rest as "?". The bonus panel shows the six rank prizes checked from the test save. At 860, after Down, the list has scrolled one row and the tags moved with their rows |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [U] The 0x79 tag draws over the row's left edge and its check mark. It sits at the row's text place as the exe
  passes it to FUN_1401f3f10, so the group's own offset puts it there. Not compared with a capture of the game.
- [I] Decide on the result closes it with the list open, and the list goes with it.
- The found list here came from the command line; a real flight's hand-over is not run (unattended flights don't
  hand back).

## Verdict

PASS at run level for state 8's box, the 0x7a part, the list with found rows and their marks, and the hand-out's
end. #142 stays open.

## Next

The ship's comeback in the opening (state 5); giving the found items (the Gummi inventory).
