# T1203 — The Gummi pause menu's Advice Log (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator ("work on issues"). Gate: the Gummi
flight (#142, #164); no gate moves. Prerequisites: T1199 (the pause menu). Build identity: local `main` at
`5e0c4ccc` plus this change, Rust 1.99.0 Windows MSVC, a release build (other threads' uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles and data dumps (read-only project copy, `research\issues-20261207\out\p27` and later):
  FUN_1402ef830 (decide on row 2), FUN_1402ef430 (the page), FUN_1402f1af0 (page text and picture request),
  FUN_1402ef1d0 (the picture sprite), FUN_1402f0e20 (the page list), DAT_1405baa84 ("%02d");
- `gumibattle/advice.bin`, `gm_ps.2ld` SEQD 0 and the `advice_%03d.imz` pictures read with `file_dump`;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261207\runs\ad1` .. `ad3` (`gummi.sh`, route 1-1).

## What the game does

- Decide on Advice Log (FUN_1402ef830) opens two windows on `gm_ps.2ld` SEQD 0: 0x755d on group 7 -> 8 with message
  0x4903 (the button help line), and 0x755e on group 10 -> 11 with message 0x4906 followed by the page's number as
  "%02d".
- The pages (FUN_1402f0e20): `gumibattle/advice.bin` has a count at +4 and 0x40-byte records from +8 (+0 id, +4 kind,
  +0x14 page number). A record is listed if its kind is 0 or its id's bit is set in DAT_1409ba868; one record per
  page number, sorted rising. In the installed file the kind-0 records are ids 0..9, pages 1..10.
- FUN_1402ef430 each frame: up -5 pages, down +5, left -1, right +1, each with se000 #1. Past the start it goes to
  the last page (or the first, when not already there); past the end to the last page (or the first, when already on
  the last). The page text changes, the old picture closes on group 3 and the new one is asked for
  (FUN_1402f1af0). Cancel plays #4 and closes the windows on 9 / 0xc and the picture on 3, then the list takes
  input again. A press of 0xf8 while the windows open sets them to their idle groups at once.
- The picture `gumibattle/advice/<lang>/advice_%03d.imz` (a 512x512 IMGD) is shown by FUN_1402ef1d0 as sprite
  0x755f on SEQD 0 group 1 -> 2.

## Changes

- `visual::gummi_pause`: `advice_pages` (the list), and the Advice Log on the pause menu: windows, page turning,
  cancel, the picture's sprite. `PauseMenu::picture_wanted` / `picture_loaded` let the caller supply the texture.
- `gummi_flight::pause`: loads `advice.bin`, the two texts and each listed page's picture (the remaster picture when
  there is one, else the IMGD), decodes the picture the page asks for and puts it in one 2D-layer slot
  (`Sheet::Image(PICTURE_SHEET)`), freeing the previous image. Log event `gummi_advice_picture`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p visual -p main --no-deps --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| release build | PASS |
| `ad3`: route 1-1, opening skipped at 150, pause at 300, down twice, decide, right, cancel, up to Continue, decide | PASS. Page 0 then page 1 decoded (1024x1024 remaster pictures); the capture shows "HP Gauge" with "No.02" and the help line; cancel returns to the list and Continue resumes the flight |
| `ad1`, `ad2` | not used: the pause tick fell inside the opening, so the menu never opened |
| The page against the installed game | NOT RUN |

## Uncertainty

- [I] The pause list stays drawn behind the page; whether FUN_1402ef830 hides or dims it was not read, and the list
  shows through the picture's transparent parts.
- [I] Up and down move five pages and left and right one, as read from the pad bits' logical names (0x10, 0x20,
  0x40, 0x80) in this menu mode.

## Not built

- HelpText.bin's button glyphs (0x7560) before ": Flip pages" and ": Back": no installed file of that name was found.
- DAT_1409ba868's advice bits are not saved, so only the kind-0 pages (ten) are listed.

## Verdict

PASS at run level for the Advice Log page inside the flight; the comparison with the installed game NOT RUN.

## Next

#164: the button glyphs; the advice bits in the save; carrying the pause settings between flights.
