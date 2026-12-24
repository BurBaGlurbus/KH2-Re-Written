# T1297: the wrapping gun's own command-menu art (#195)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #195 (Christmas Town, nm10's turret) |
| **Owner** | issues pass 2026-12-14 |
| **Prerequisites** | T1289 (the gun's Shoot row) |
| **Build/source identity** | local main after cdc782ab; KH2FM Steam PC exe, selected source validated at every run |

## Why

T1289 left out the gun's `comd` art. Its sequence has 23 groups, and the room's normal deck path indexed group 86 of it and panicked.

## What the executable does

- FUN_1403db140(gun, 10) → FUN_1403b2a90 → FUN_1404065a0 sets sheet mode 10 (PLAYER_COMMAND +0xab0). FUN_14015de90 then gives the menu the gun archive's `comd` image and sequence (BAR types 0x18 / 0x19).
- FUN_1403b2a90 pushes the special deck (+0x728) as the deck shown. FUN_140403f10 puts its one row there: command 0x19b, selector 4.
- FUN_14015e800 draws a deck whose kind is in FUN_1403b1780's set (mask 0x7e420), or a shown deck of kind 0xE, on the list path, FUN_14015df90. That path draws:
  - the header on group 8;
  - each row on the group table 0x140718330 + 0x14 picks by selector: 8, 10, 12, 11, 9 (read from the exe).
  - The selector-4 row is on group 9 and carries glyph 0xda.
- All of these fit in the gun sequence's 23 groups. The normal path's style triples (78..88 in battle) do not, which is why the earlier run panicked.

## What changed

- `field_command_menu::SHEET_MODE_10`: a list mode for sheet mode 10 on the special deck. It uses the list rows (LIST_ROW) and pen 0xe2 (`list_pen`). It is kept apart from the world map's deck, which is kind 10 itself.
- `room_simulate`: while Sora is the gun, the deck is a list deck in that mode.
- `room_hud`: the menu wears the gun's (objentry 968) `comd` art with that list deck.
- `nm_gun.rs` doc updated.

## Evidence

- Run `gun5` (private, `kh2-issues-out/pass-20261214/runs`): `KH2RW_TOUR_GUN=200,10 step.sh gun5 839 1200 --capture-at 400,700`. `menu_object_skin` reports object 968 worn at tick 36. No panic. At 700 the deck shows the gun's own art: the "BUTTON" header and the Shoot row with its button glyph.
- `cargo build -p main --release --locked`: PASS. rustfmt --check on the touched files: PASS.

## Uncertainty

- The special deck's kind (0xE) is taken from the limits' list decks, which draw on the same deck. Its constructor was not read.
- No comparison with footage of the game was made.

## Verdict

PASS at build and unattended-run level; a comparison with the game NOT RUN.

## Next

#195: the camera class that reads the gun's +0xe08 / +0xe18.
