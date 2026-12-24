# T1092 — Agrabah's field carpet: a blow while riding is CARPETBLOW (#194)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T490 (the field
carpet's ride and `minigame::agrabah::carpet`'s CARPETBLOW move), the player's blow (FUN_1403d2fe0 case 4). Build
identity: local `main` at `d5f34853` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a
target folder outside the checkout (another thread's uncommitted made-cutscene edits were in the working tree; this
change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was
only read.

Private evidence (outside the checkout): T490's carpet spec and decompiles
(`research\minigames-20261107\carpet\`, FUN_140409d30, FUN_140423cd0, FUN_1404228b0, FUN_140422780); the run
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\cb1` (log, captures, `cb1-sheet.png`).

## What the game does

- A blow (reaction class 4) puts the player in a blow state chosen by FUN_140409d30. A state whose flags have bit 5
  (ACTION_CARPET, CARPETJUMP, CARPETBLOW) goes to ACTION_CARPETBLOW (0x15). The velocity is the hit's: KB1 up and
  KB2 along the hit, else `sstm` BlowUp / BlowSpeed (FUN_1403d2fe0 case 4).
- CARPETBLOW keeps the ride's hover height, floors the horizontal speed at the blow's (FUN_1404228b0), brakes and
  falls (FUN_140422780), and lands back in the ride (slot 6).
- So Sora is not knocked off the carpet: he flies with it and lands back on the ride.

## Changes

- `carpet_room::blown`: each hit Sora takes (`enemy_battle_hits`, `room_enemy`'s hits and its debug blow) is passed
  to it before the player's reaction. A class-4 hit while riding stores the blow's velocity. The carpet's next tick
  enters CARPETBLOW with it (`Rider::start_blow`), and the ride's motion plays again after the landing.
  - The log's `carpet_blow` records the velocity and the hover height.
- The carpet tour (`KH2RW_CARPET_TOUR=1`) takes the test room's debug blow at tick 420.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| al00 carpet tour (`minigame-al00.json`, `KH2RW_CARPET_TOUR=1`, captures 418, 428, 445, 500), `cb1` | PASS. The debug blow at 420 (reaction 4, the `sstm` blow) becomes `carpet_blow` at 421 with velocity (28.3, −24, −28.3) and the ride's hover height. Sora lands back on the ride at 450, and the ride motion plays at 451. The captures show him thrown with the carpet under him at 428 and 445, and riding again at 500 |
| A real enemy's blow while riding | NOT RUN: the tour's blow is the test room's debug hit |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The blow's motion is the player's hurt motion (when the body has one). CARPETBLOW's landing motion (slot 10,
  FUN_140422700: +0x180 or +0x114, plus 1) is not played; the ride's motion follows the landing.
- Getting off the field carpet: no traced code leaves ACTION_CARPET except the jump and the blow. A script or a body
  change must do it (T490). The room ends the ride when the body changes, as before.

## Verdict

PASS at run level: a blow while riding is the carpet's own blow, and Sora lands back on the ride.

## Next task

#194's `al_ca.2ld` screen (signal 0x81).
