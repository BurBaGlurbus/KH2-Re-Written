# T1356: `trap_player_lockon` (#210)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #210; enemy and mission script services (T1351, T1355). |
| **Owner** | issues pass 2026-12-16, round 2. |
| **Prerequisites** | the lock-on holder (`player::targeting::StableHolder`, `test_room::enemy_target`), the manual lock's 0x9e (T1040). |
| **Build/source identity** | local main after 2d6b92c2; installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

- 1:321 FUN_14042ff50 takes `(player, mode, target)`.
  - It builds a target handle from the target object (FUN_1403bda50, FUN_1403bee60).
  - It sets flags on the player's +0xdc0 record (FUN_1403fd5f0).
  - It calls FUN_1403dd650(player +0xdc8, mode, handle):
    - A held lock is let go first (FUN_1403dd510).
    - The mode is stored, and the target taken when it is valid.
    - Mode 2 plays se000 #7 (FUN_1401dd170(7, 0)) and raises 0x9e with the target's spawn serial.
  - The modes are the holder's states: 0 none, 1 automatic, 2 locked.
- The one caller is TT04_MS107 (Seifer). Its signal trigger, on signal 39, takes the object named by the argument
  (1:3) and sets the player's lock-on to mode 1 on it.

## What changed

- `enemy::traps::limit::player_lockon` records the mode and the target's spawn serial (`world::request_player_lock`).
- `test_room::room_simulate` gives it to `enemy_target::force` before the frame's selection. That sets the holder's
  state and target on the actor with that serial. Mode 2 then reads as a lock by hand, so it gets the same sound and
  0x9e.

## Runs

- lk1: `story-tt04-77.json`, `KH2RW_AREA_ENEMIES=1`, 1500 frames. MS107 started. No signal 39 came, so no lock-on
  request was made.
- lk2: the same, with `KH2RW_TOUR_SIGNAL=400:39:262` as a stand-in. At tick 400 the log shows
  `script_lockon mode 1 serial 87 found true`.

## Checks

- `cargo clippy -p enemy -p main --lib --no-deps --locked`: no findings in the changed code.
- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- What raises signal 39 in the installed game: not traced.
- The lock compared with the installed game: NOT RUN.

## Uncertainty

- [U] FUN_1403fd5f0's flags on +0xdc0 (+0xb3c bit 0, +0x24 bit 0 cleared, +0xc30 bit 0, +0xc40) are not modelled.

## Verdict

PASS at run level with a stand-in signal; NOT RUN against the installed game.
