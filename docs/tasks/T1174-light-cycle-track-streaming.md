# T1174 — The Light Cycle track's streaming points: tr02's type-9 objects come and go with Sora (#169, #156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: the Light Cycle race (#169); no gate moves. Prerequisites: the area's
spawn sets and zones (T638), the race (T840, T880). Build identity: local `main` at `8ea353ae` plus this change, Rust
1.99.0 Windows MSVC, a release build (another thread's uncommitted edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_1403fe320, FUN_1404000a0, FUN_1403ff550, FUN_1403ff820,
  FUN_1403ff240, FUN_140552480, FUN_140552720, FUN_1403a4f90, FUN_1403a50c0, FUN_1403a5230, FUN_1403a5280,
  FUN_1403ffd90, FUN_1403ffe40, FUN_1403fffb0, FUN_14041a210, FUN_14013fd20, FUN_140140200, FUN_1401a8e60,
  FUN_1403b56e0, and the floats at 0x140623c08 and 0x1405c9ef4;
- a search of the exe for every comparison of a point's kind byte with 9;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\lcs0` .. `lcs4` (`room.sh`, `minigame-tr02.json`,
  `KH2RW_AREA_ENEMIES=1`, `--autoplay`).

## What was left

The area code skipped the entities of type-9 points and made no request for their zones ("Types 2, 6 and 9 ... are not
modelled yet", with type 9 called "region ids"). Only tr02, the Light Cycle track, has such points: 428 placements of
F_TR100, F_TR110, F_TR120 and F_TR130 (objentry type 13).

## What the game does

- FUN_1403ff550, which makes a set's entities when it is activated, makes none for a type-9 point; it is the only
  place in the exe that tests a point's kind against 9 directly.
- A type-9 point's zone, while the player stands in it, runs FUN_1403fe320's case 8 (the switch is on kind − 1):
  FUN_1404000a0, then returns 1, so the point's other zones are not tested that frame.
- FUN_1404000a0 reads the point's +0x1c as a float, the reach. For each entity:
  - **Not made** (FUN_1403b41e0 finds no object with its serial) and not on the made list (FUN_1403f5900): the
    difference from the player to the entity's place (FUN_14013fd20) is near when the larger of its x and z sizes is
    below the reach. A near entity is made (FUN_1403fe590) when the normalized difference agrees with the player's
    facing (FUN_1403b56e0, FUN_140140200) by more than −0.7 (DAT_1405c9ef4).
  - **Made:** the same difference from its own place. Past the reach it goes. Within the reach but past 1000
    (DAT_140623c08), it also goes when the facing agrees by less than −0.7. It goes through its class's vt+0x38.
- A living object that goes leaves the made list (FUN_1403ffd90, called from the object base's teardown), so it can be
  made again.
- FUN_1403ff820 is not this: it hands every set's zones and its type-16 entities to the minigame manager
  (DAT_142b59840).

## Changes

- `area`: `Request::Stream` for a type-9 zone (it stops the point's other zones), and `Area::stream`, FUN_1404000a0's
  make and take-away tests (`STREAM_FACING`, `STREAM_KEEP`). The comment that called type 9 "region ids" is fixed.
- `test_room`: the streaming points share the group list (`AreaRes::groups`); `area_enemies` tells them by kind and
  makes the entities as the room's other objects (`place`), puts them on the made list, and takes the ones asked for
  away (`EnemyGallery::remove_serial`) and off the list. The log is `area_stream`.
- `enemy_battle::field_gimmick`: F_TR100, the only one of the four the race's route makes, takes part without
  `KH2RW_FIELD_GIMMICKS` (`CHECKED_GIMMICKS`). F_TR110, F_TR120 and F_TR130 still need it.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p area -p main --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| release build | PASS |
| `lcs1`: the race with `KH2RW_FIELD_GIMMICKS=F_TR100,F_TR110,F_TR120,F_TR130`, 1500 frames | PASS. Point 542's zone makes six F_TR100 at 330 (pairs 1000 either side of the track, one pair every 1000 along it), then one pair ahead and one pair behind every 20 ticks; points 542 and 543 to 725, at most 10 actors. Game over at 1199 |
| `lcs0`: the same without the variable (before `CHECKED_GIMMICKS`) | Nothing made (the room did not admit type 13); game over at 1199 as in `lcs1`, so the walls changed nothing there |
| `lcs3` / `lcs2`: captures at 420 without and with the variable | PASS. The same frame, with the track's blue panelled walls on both sides only in `lcs2` |
| `lcs4`: with `CHECKED_GIMMICKS`, no variable, capture at 420 | PASS. 14 made, 8 taken away by 405; the walls show as in `lcs2` |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The facing is Sora's yaw (FUN_1403b7470). FUN_1403b56e0 reads the object's +0x680 in one branch and the yaw from its
  matrix in the other (FUN_1403da520 picks); which one the cycle rider takes was not read.
- The walls are drawn but do not stop the cycle: whether the game's do (their collision) was not traced.
- F_TR100 has placements in tr02's other sets too; they now take part whenever the area's enemies do.
- What F_TR110, F_TR120 and F_TR130 do once made (their scripts and motions) was not traced, and the run's route made
  none of them.
- The game over at 1199 is the unattended race's own (T880); no run reached the later stretches of the track.

## Verdict

PASS at run level for streaming F_TR100 along the race's first stretch; the rest of the track NOT RUN.

## Next

#169: the walls' collision; F_TR110..F_TR130 on the later stretches.
