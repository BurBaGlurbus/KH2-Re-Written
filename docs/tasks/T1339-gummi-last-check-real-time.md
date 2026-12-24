# T1339: Gummi last check's cancel wait in real time (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #164 (follow-up list: the last check before take-off). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1257 (the last check). |
| **Build/source identity** | local main after 65f61408; installed Steam KH2FM PC exe. |

## What the executable does

FUN_14024ffb0 (gm::LASTCHECK) lets cancel work only once 2.0 seconds (DAT_140623b20) of `clock()` have passed
since the screen opened. That is real time, not frames.

## What changed

- `gummi::menu::ship::LAST_CHECK_CANCEL_SECONDS` replaces `LAST_CHECK_CANCEL_FRAMES` (120 frames).
- The last check keeps the moment it opened, and cancel is taken once 2 seconds have passed.
- FUN_140271c50, which the screen calls, stops three voice handles (DAT_140afc1b8..). The rewrite's Gummi menu plays
  no Chip and Dale voices yet, so there is nothing to stop.

## Checks

- cargo clippy -p gummi -p visual --lib --no-deps: PASS.
- A run of the last check: NOT RUN (the change only swaps the counter for a clock).
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] `clock()` on the PC build counts wall time from the process's start (the MSVC runtime). A clock that also ran
  while the game is paused would differ only for a paused menu.

## Verdict

PASS at build level; NOT RUN in a run.

## Next

The background object behind the screen (FUN_14027b450, 0x5d38 25000), and the menu voices.
