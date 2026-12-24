# T1289: the wrapping gun's deck row (#195)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #195 (Wrapping Room gun, YS::NMPLAYER), follows T1288. |
| **Owner** | issues pass 2026-12-14. |
| **Prerequisites** | T1242, T1281, T1288. |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02). Local `main` at `b0b15dfe` plus this change. |

## What changed

- `nm_gun.rs` ([`rows`], `row_colour`, `name`, `fire_name`): while Sora is
  the gun, the deck holds FUN_140403f10's one row, command 0x19b
  (FUN_1403b11d0 empties the main deck, FUN_1403b0f20 adds the row; row +5
  is its colour, 5 when a mission runs with no shots left, and +6 its
  selector, 4). The row is grey and not taken while empty (colour 5).
- 0x19b's name (message 18727) is not in the system text the command
  table's other names come from; it is read from the world's own
  (`msg/<language>/nm.bar`), as the dragon ride's Laser and Drain are.
  `reaction_command::Commands::unnamed` keeps the message of each command
  whose name was not found.
- `room_simulate.rs`: the gun's rows join the special-deck chain; the top
  deck is kept aside while they show and comes back after; the row has no
  record (the gun fires on Decide itself, as before); Decide on the deck's
  first row does not start Sora's Attack while he is the gun.

## Found, not built

- The init (FUN_140403e80) also hangs the gun archive's own `comd` image
  and sequence on the menu (FUN_1403db140(gun, 10) -> FUN_1403b2a90 ->
  FUN_14015de90). FUN_1404060e0 builds no rows for sheet mode 10. The
  sequence has 23 groups; the room's normal deck path indexes group 86 and
  panicked on it in a first run, so the art is left out until the path the
  exe draws mode 10 with is traced (FUN_14015df90 handles deck kinds 5, 0xE
  and 10; the main deck's kind was not read).

## Evidence

- Private: decompiles of FUN_1404060e0, FUN_140406390, FUN_1404065a0,
  FUN_1403b11d0, FUN_1403b0f20, FUN_14015df90, FUN_14015de90 and table
  0x140718330, in `issues-pass-20261214` (outside the checkout).
- Runs (private, `kh2-issues-out/pass-20261214/runs`), story step 839,
  `KH2RW_TOUR_GUN=200,10`, 2500 frames:
  - gun2 (with the gun's `comd` art): panic in the HUD (group 86 of 23).
  - gun4 (this change): `nm_gun_fire_name` found message 18727; the deck
    shows one row, "Shoot"; reloads at 922 and 1682, 54 shots, the presents'
    gimmick clears, no panic.

## Checks

- rustfmt --check on nm_gun.rs and reaction_command.rs: PASS.
- cargo build --release -p main --locked: PASS.
- cargo clippy -p main: fails only on the two lints in other sessions'
  uncommitted hunks (room_simulate.rs `field_after_step`,
  world_map/made.rs), as in T1288.
- Tests: none cover the deck; the run is the check.

## Uncertainty / left

- The gun's own menu art (above). The row drawn on the room's normal deck
  path is an inference [I].
- The grey row was not seen in a run (the tour reloads at 5 shots).

## Verdict

PASS at build and unattended-run level for the row and its name; the art
NOT BUILT.

## Next

Mode 10's drawing; the camera class.
