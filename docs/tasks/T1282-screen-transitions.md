# T1282: Screen transitions as the game picks them

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1282 |
| **Gate** | P11 field presentation (area changes) |
| **Owner** | Claude for burba |
| **Prerequisites** | exit-01 (the 'mapj' iris and the jump modes), T1279 (cutscene first, one window) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at f6cd96a6 plus this change |

## burba's reports

1. "In the original game the screen transitions were I think random or used
   different images for going into rooms or different worlds ... use
   Ghidra to find that original function ... and make it 1:1."
2. "When going to another room, in the original PC version the game stops
   at the frame you enter the room and the transition happens, and during
   the transition you should be able to move immediately."

## What the exe does

- Not random: no random number is read anywhere in the jump and its
  presentation (FUN_140152990, FUN_140156520, FUN_1401561b0, FUN_14015f770,
  FUN_14015f690, FUN_14015f560, FUN_14015f5f0, FUN_140152a90,
  FUN_140152680, FUN_140152cd0).
- The picture is the world's. A door inside a world closes the 'mapj'
  sequence of the world's own `field2d/<lang>/<world>0field.2dd`
  (FUN_140157b70 -> FUN_140153e50, table entry 2). Every world has the same
  sequence and its own picture: a keyhole (Twilight Town, Destiny Islands,
  the world map's set and the zz/es sets), a crown (Hollow Bastion), a rose (Beast's Castle), Olympus' cloud and bolt,
  Agrabah's lamp, the Land of Dragons' emblem, the honey pot, Simba,
  Atlantica's notes, Mickey's head (Disney Castle), Timeless River's
  circle, the pumpkin, the skull and bones (Port Royal), Space Paranoids'
  rings and the heart (The World That Never Was). The rewrite already read
  'mapj' from the world's own archive.
- The jump's caller chooses the mode (FUN_140152990's second argument ->
  FUN_140156520): exits and raw jumps pass "world changed" (0 = the iris,
  1 = a 30-frame fade to black and from black); area entries pass their
  record's fade word (0 iris, 1 black, 2 white, 3 none, bit 14 = no
  leave); the world map, warps, menus and minigames pass 1.
- Every mode captures the frame the jump starts on (FUN_140156720 ->
  FUN_140153430) and draws that still picture (FUN_1401567a0 while
  DAT_140abade0 is 1) until the next area appears. The pad is off from the
  jump (FUN_14039b640) and is turned back on as the next area starts
  (FUN_140152cd0 -> FUN_1401504d0 -> FUN_14039b6d0), before the opening
  (FUN_1401561b0): Sora moves while the iris opens or the fade comes up.
- Mode 3 leaves no fade at all: the area loads under the still frame and
  the arrival (FUN_1401563b0) shows it twice more, then the new area.
- An event's start has its own screen (03system `evtp`, read by
  FUN_1403ac750 / FUN_1403acfe0): a black or white fade of the row's time,
  or for event mode 4 the same 'mapj' iris close.

## Changes

- `room_area`: `Transition::holds_field` / `field_held` / `area_held`:
  from the jump until the next area is in, the field stands still.
  `camp_menu::field_running` skips the field meanwhile and a second
  `area_tick` (run while held, before the field set) carries the leave on,
  so the iris and the fade play over the frozen last frame. The camp does
  not open while held.
- The arrival drops queued presses (FUN_14039b6d0) and the pad is no
  longer zeroed during the opening (`field_presses`), and the camera
  follows again: Sora can move as soon as the new area shows.
- An exit to another world (areas 100 and 101) leaves with mode 1 (black
  out over 30, in from black over 30) instead of the iris.
- A jump word of mode 3 leaves with no fade and arrives with none
  (`Leave::Still`); it was played as black before.

## Checks

- rustfmt on the six changed files: PASS (no new diffs; HEAD's own
  unformatted lines are left as they were).
- `cargo clippy -p main --all-targets --locked --no-deps -- -D warnings` on
  HEAD plus this change alone: one error, `field_after_step` has 8
  arguments (room_simulate.rs, already in HEAD); nothing from this change.
  The full `--all-targets` run stops earlier on two lints in
  `data/src/worlds.rs`, also already in HEAD.
- `cargo build --locked --release -p main` (working tree): PASS.
- Unit tests: none cover this (the suite is trimmed, T706); none run.
- Unattended run, `area-tt06-walk` (tt06 -> tt03 -> tt37, explore walk),
  `KH2RW_FRAME_SHOTS=<dir>:2`, `KH2RW_NO_TEST_SHADOW=1`: the room stands
  still on the frame the exit was touched while the keyhole closes, black,
  then the keyhole opens on tt03 with Sora already running in it; the
  second exit came at tick 159 (241 before the change, when Sora was held
  through the opening). Frames kept outside the checkout.

## Uncertainty

- [U] Whether the old field keeps stepping under the captured picture in
  the exe (it is not visible); here it stands still, sounds included.
- [U] Whether the field HUD is part of the captured picture; here the HUD
  stands still with the field under the iris.
- [I] Mode 3's two extra still frames are the next tick's end of the
  opening here.
- Not built: the event start screens from `evtp` (mode 4's iris, the
  black and white fades of 2 to 30 frames). The hand-over to an event
  still uses the host's 30-frame fade (T1279).

## Verdict

PASS at build and unattended-run level for same-world doors (Twilight
Town). NOT RUN: an exit to another world (areas 100/101), a mode-3 jump,
the other worlds' emblems in a run, and a person's play.

## Next task

The event start screens from `evtp` (the iris for mode-4 events, the
fade lengths), before the hand-over.
