# T1199 — The Gummi flight's pause menu (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator ("work on issues"). Gate: the Gummi
flight (#142, #164's checklist row "Pause menu (0x33, 9 rows on gm_ps.2ld)"); no gate moves. Prerequisites: T1173
(the opening), the three-row lists of `visual::gummi_list`. Build identity: local `main` at `af9b97cb` plus this
change, Rust 1.99.0 Windows MSVC, a release build (other threads' uncommitted edits were in the working tree; this
change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was
only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles and data dumps (read-only project copy, `research\issues-20261207\out\p7` .. `p26`):
  FUN_1401e2110, FUN_1401e2080, FUN_1401e1630, FUN_1402f0e20, FUN_1402f1740, FUN_1402f1c50, FUN_1402ef830,
  FUN_1402f9440, FUN_1402f8650, FUN_1402eb740, FUN_1402eb8b0, FUN_1401ffe80, FUN_1401fd040 and the guns' readers,
  FUN_140192e00/e40/e60, FUN_14016b2a0; the tables at 0x1405baa08 .. 0x1405baa68;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261207\runs\pa0`, `pa1` and `pa2` (`gummi.sh`, route 1-1).

## What the game does

- FUN_1401e2110: Start (logical 0x2) while the ship plays (+0x5d8 == 2) lowers the stream to 0x1800 of 0x3fff
  (FUN_1405374a0), copies the settings DAT_1409ba860 bits 0..2 into the menu's bytes 0..2, sets the result byte to
  0xff and enters mode 0x33.
- FUN_1402f0e20 / FUN_1402f1740: `gm_ps.2ld` SEQD 1. A backdrop (group 0) and nine rows on the list framework:
  Continue 0x36fb, Retry 0x36fc, Advice Log 0x48fc, Rapid Fire 0x36fd, Vibration 0x48fd, Y Axis 0x3700, Camera
  0x3703, Gummi Menu 0x3706, World Map 0x3707. Idle groups 0x0e..0x16, selected 0x02..0x0a (0x1405baa08).
- The four setting rows (result byte 0xff in 0x1405baa68, not Advice Log) each get two choices on group 0x1b,
  attached to the row at its group's (LightPositionX, TextPositionY) + k × TextPositionX (FUN_140192e40/e60/e00,
  FUN_14016b2a0). Texts 0x1405baa58: Semi-Auto / Full Auto, ON / OFF, Normal / Reverse, Normal / Reverse.
- FUN_1402f1c50: the chosen one is on group 0x1c (yellow text), the other on 0x1b (grey). Below mission level 3
  (FUN_140151ae0) the Camera row's both are 0x1b and the cursor skips the row (FUN_1402f8f00 mask 0x40).
- FUN_1402ef830 on FUN_1402f9440's answer: left or right (fresh press, flags 0xc set on the setting rows only)
  flips the row's setting; decide on rows 0, 1, 7, 8 closes with 0, 1, 2, 3 (0x1405baa68); cancel closes with 0.
  Sounds from se000 (FUN_1402eb740 through 0x1405ba694): open #3, move #1, decide #2, cancel #4, refused #5.
- FUN_1401e2080 (the close): the bytes back into DAT_1409ba860; 1 restarts the flight (FUN_1401e1630); 0 sets the
  stream back to 0x3fff; 2 and 3 leave through the mode system as the 0x34 / 0x35 lists' do.
- The settings: bit 0 makes the guns (FUN_1401fd040, fd720, fe410, fe6c0, ff100) read the held buttons (pad word 0)
  instead of the presses (word 2). Bit 1 makes FUN_1401ffe80 take the move direction's y as the stick's times -1.
  Bit 2 swaps the shoulder bits (0x8000 / 0x10000) of the camera view switch (FUN_1401fe860, FUN_1401fefc0).

## Changes

- `visual::gummi_pause`: the menu (rows, choices, skip, input, sounds, `Settings`, `Choice`).
- `gummi::ship::Ship::y_reverse`: FUN_1401ffe80's reversed y.
- `gummi_flight`:
  - `pause` loads the menu and its texts (gumi.bar, else sys.bar). Start while the ship plays opens it. The flight
    holds while it is up (its tick, effects and HUD do not step) and the stream is set to 0x1800/0x3fff and back.
  - se000 is read with the flight's banks (bank 0) for the menu's sounds.
  - Rapid Fire's Full Auto fires on the held button.
  - Retry, Gummi Menu and World Map end the flight and hand back 2, 3 or 4 in the result's last field.
  - tour aids: `KH2RW_GUMMI_PAUSE=<tick>` presses Start then; `KH2RW_GUMMI_PAUSE_KEYS=<frame>:<hex bits>,...` presses
    in the menu. A capture due during the pause waits 40 frames.
- `world_map::gummi_run`: 2 starts the same flight again, 3 opens the Gummi menu, 4 stays on the world map. None of
  them opens the result panel.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p gummi -p visual -p main --no-deps --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS (without `--no-deps`, other threads' uncommitted `creator` edits fail clippy) |
| release build | PASS |
| `pa1`: route 1-1, pause at tick 300, cursor down to Rapid Fire, Full Auto, down to Y Axis, Reverse, down (Camera skipped) to Gummi Menu, up, decide on Y Axis, cancel | PASS. Log shows each step; sounds 3, 1, 5, 4 found and played; the stream at 0.375 and back to 1; the capture shows the menu with Full Auto, ON and Reverse yellow, Camera grey and the hand on Gummi Menu; the flight resumes at 301 |
| `pa2`: pause at 300, up (wraps to World Map), decide | PASS. `WorldMap` closes the menu and the flight ends |
| World map hand-back of 2 / 3 / 4 (Retry, Gummi Menu, World Map) | NOT RUN (unattended flights do not hand back) |
| The menu against the installed game | NOT RUN |

## Uncertainty

- [I] Up and down move as the list framework's other menus do here (repeat while held, wrap only on a fresh press);
  the skip inside FUN_1402f78d0 / FUN_1402f7a00 was not read line by line.
- [I] Choices take Text defaults with centred text and the group's colour; FUN_140300620's own text flags were not
  read.
- The stream's change is made at once; whether FUN_1405374a0 ramps is not read.
- Logical 0x100 (-4, Continue) cannot come apart from decide in pad mode 2, so it is not handled on its own.

## Not built

- The Advice Log page (FUN_1402ef430: sprites 0x755d / 0x755e, message 0x4903). Decide on it does nothing.
- The camera view switch, so Camera's setting is only kept. No rumble output, so Vibration is only kept.
- The settings live as long as the flight. They are not saved, and a Retry through the world map starts from the
  defaults.

## Verdict

PASS at run level for the menu, its settings, the stream and the quit choices inside the flight; the world map
hand-back and the comparison with the installed game NOT RUN.

## Next

#164 / #142: the Advice Log page; carrying the settings between flights (DAT_1409ba860 in the save).
