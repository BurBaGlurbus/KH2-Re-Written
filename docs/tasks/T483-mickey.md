# T483 — King Mickey after Sora's fall (#187)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba through the project coordinator (issue #187). Gate:
battle and game over (P19/P23 work); no gameplay gate moves. Build: local `main` at `420b6e73` plus
this change, built and checked in a private export of HEAD. Source: the selected Steam KH2FM build
15194255, validated at each run; the install was only read. Plain Ghidra 12.1.4, headless, read-only
project copy.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-cmk\` (`mickey-spec.md`, decompiles
`out\m1`..`out\m6`, `out\vt2`, mission flags from the `msn_flags` probe, runs `run-al03b`,
`run-al03c` and their `.jsonl` logs).

## What the executable does (translated in `player::mickey`)

- Sora's game-over task (FUN_1403fc7a0, mode 0) rolls for Mickey when the running mission's record
  (DAT_142a0ff68 + 8, u16 +4) has bit 9 and neither friend can still act: the chance is
  `max(SSTM(+0xd8) ^ appearances, SSTM(+0xdc))` against one step of the engine generator
  (DAT_140783ca0); here SSTM gives 0.8 and 0.5. The appearances are counted at save+0x3db0
  (DAT_1409ad660, 999 most; +0x3db2 is the "MICKEY APPEAR" readout's). Nine missions carry the bit:
  AL03_MS103, BB11_MS102, BB15_MS203, CA18_MS202, EH24_MS110, HE07_MS103, HE18_MS108, MU08_MS204,
  MU09_MS108.
- Mickey's object is `memt` member slot 10 (P_EX200, or P_EX220 after story flags 4227 / 16). He is
  made 200 from Sora, facing him, and takes the controls (FUN_1404158c0, FUN_1403bd2e0).
- His own update (FUN_140414eb0) offers command 0x1c7 on his deck's record 1 while his light
  (record +0x1b0 points, +0x1b1 lights, 3 most; FUN_1403c0ad0) is short, and 0x1c8 on Sora once it
  is full (with effects 10..0x15 and messages 0xbbc3 / 0xbbc4 the first time). His handler
  (FUN_140415500): 0x1c4 motion 0xc2 then 4; 0x1c7 motion 0xc1 and 120 frames of light, a point every
  SSTM +0xd4 frames of it (one a frame at most); 0x1c8 motion 0xc0 and Sora's revive (FUN_1403dd510);
  0x1c9 30 more frames. His fall (FUN_1404150e0) leads to the game over.

## What changed

- `player::mickey`: the roll, the light, the deck's command and the handler; 4 unit tests.
- `test_room/mickey.rs`: the roll at Sora's fall (before the game over starts), Mickey worn as Sora's
  body (the outfit loader reads his object on its thread), his record-1 offer and press through the
  reaction search, his own motions in his kit, the appearance counters in the save, the revive and
  the hand-back; Mickey's fall goes on to the game over. `drive_room` reads SSTM words.
- Tour aids: `KH2RW_TOUR_MICKEY=1` with `KH2RW_TOUR_DEFEAT` knocks the party out 5 ticks before the
  fall and presses Triangle every 20 ticks of Mickey's turn.

## Checks

- `cargo fmt --all --check`, `cargo clippy -p main -p player --all-targets -- -D warnings`, `cargo test
  -p player mickey`: PASS (private export of HEAD).
- Volcanic Lord and Blizzard Lord (al03, programs 130/59, mission AL03_MS103, flags 0x3b1): with the
  party standing the roll refuses and the game over runs (`run-al03`); with the party down Mickey comes
  at the fall (P_EX200, appearances 1), his face shows on the HUD and record 1 shows his light
  command; the light is full at tick 1597 and the revive at 1600 gives Sora back (`run-al03c`).

## Not built

The prompt the task opens first (pause definition 10, results 8 / 9), the party leaving the field
(FUN_140400a30), Sora's body lying in Mickey's slot 0xfc while Mickey plays (the one body is worn as
Mickey's), Mickey's own HP (he takes Sora's maximum), Pearl (0x1c4) in his deck, the light's effects and
messages, FUN_1403c7e70's motion test (taken as the light's time), and the HP Sora gets back (full here).

## Verdict

PASS for the roll, the turn and the revive in al03; PARTIAL for #187 as a whole (the items above).
