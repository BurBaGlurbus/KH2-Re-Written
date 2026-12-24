# T561 — World map: object effects on their bones and places, the ship's push against worlds, the dash's limit

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project chat ("fix all the world map effects some things aren't
in the right places and some effects are there or broken, gummy ship is able to pass through worlds and has infinite
dash"), handed over by the project's coordinator session. Gate: development of the world map program only; no final
gate is inferred. Prerequisites: T171–T179, T212, T214, T268, T328, T351 (the world map), T260 (body push), T296
(effect binding flags). Build identity: local `main` after `04361fb6`, package 0.1.2; private release builds in a
separate target folder, then the release launcher with the `skate3` feature. Source: the selected Steam KH2FM build,
validated each run; the install was only read. Ghidra 12.1.4 headless (plain `analyzeHeadless -readOnly`, no MCP) on
the world map project of T171.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\wm-fx-gummi-20261110\` (decompiles
`out\d1`..`out\d7`, data dumps `out\dd1.txt`, `out\dd2.txt`, references `out\refs1..3.txt`, motion vtables `out\vt2`,
the object probe `out\probe1.txt` / `out\probe2.txt` and its tools). Earlier decompiles reused:
`research\drive-magic-20261026\g\range\` (FUN_1403b9090, FUN_1403ba970, FUN_1403ba070, FUN_14040d810,
FUN_1403b89a0, FUN_1403b64d0), `research\ghidra-kh2-a4\fx-02\` (FUN_1402c6b30, FUN_1402c58f0, FUN_1402c49d0,
FUN_1402c7300). Runs and captures: `%USERPROFILE%\kh2-wmfx-out\` (`base1` before; `run1`, `run5`, `run6` after;
`eh-base`, `eh-r3`, `eh-nofx` at The World That Never Was).

## What was wrong, and what the executable does

### The objects' effects

The rewrite placed every object element on the object's root (its position and a turn of yaw − π) and ignored the
element's bone and most binding flags.

- FUN_1402c6b30 gives an element only its own translation, rotation and scale. Nothing places an element that is
  not bound (flag bit 0 clear): it stays where its PAX puts it in the map. The world symbols' elements 1 and 3 are
  authored that way, at map coordinates beside each symbol (Twilight Town's element 3 at 4083, −60, 3811, the
  symbol at 4137, −600, 3551). The rewrite added the symbol's position and turn on top, so element 3 (held while the
  world record's flag bit 0 is set) drew at twice the distance from the map's centre (8220, −660, 7362 for Twilight
  Town). Disney Castle's, at the centre, was the only one in place.
- A bound element is placed every tick by FUN_1402c58f0 → FUN_1402c49d0 on its bone code's matrix (FUN_1403b50f0):
  the translation through the bone; the rotation with the bone's unless flag 4 (position only); the element's own
  scale unless flag 0x100 keeps the bone's; flag 2 binds only until the start wait has passed. A bound element waits
  0.1 tick more (`DAT_1406239f8`). The cursor's elements are all on bone 2 (its engine flames, dash and warp
  effects), the symbols' 0, 2, 4 and 5 on bone 2, The World That Never Was's 4..8 on bone 4. In the rewrite the
  Kingdom Hearts heart (that world's element 8, flags 7, bone 4) drew under the castle; on bone 4 it hangs above it.
- FUN_1402c7300 ends an element its motion held (flag 0x20) by its flags: 0x80 releases it, 0x40 fades it over its
  fade frames, neither leaves it. The rewrite released all of them; Beast's Castle's, Olympus's, Atlantica's,
  Space Paranoids' element 5 and The World That Never Was's 4, 5 and 7 fade.

### The ship and the worlds

- Each object's movement (FUN_1403b89a0 → FUN_1403b9090) runs FUN_14040ad70 against every other object with push
  shapes (obj+0xa00: the model's kind-1 collision entries in the default groups, FUN_1403b6310 → FUN_14040a9e0),
  when neither has obj+0x120 bit 1 (hidden) or +0x9b8 bit 12 set (FUN_1403ba970). The world map's objects carry
  them: the cursor a sphere of radius 45 (weight 100, objentry +0x50); each world symbol a cylinder of radius 700 to
  1600 and half height 5000 or 10000, The World That Never Was a sphere of 3900, each Gummi route ship a cylinder of
  300; all of weight 0, so the cursor gives all of the separation back (`player::body_push`, ported in T260). The
  rewrite never ran this on the world map, so the ship flew through the worlds.
- ActionWarp's enter (FUN_140563950) sets obj+0x120 bit 1 and its exit (FUN_140563940) clears it: the ship is not
  drawn and takes no push while it warps.

### The dash

- FUN_1405639e0 leaves ActionDash when FUN_1403c7e70 holds and the command manager's +0xc bit 0 is clear.
  FUN_1403c7e70 compares the clock with the motion's vtable +0x30, which is the loop start, (return − start) · 60 / fps
  (FUN_1401da670, `DAT_140623bd4` = 60), not the motion's end. Motion 0x9a runs frames 0..60 at 30 fps and loops from
  20, so a dash lasts 40 ticks, not 120. +0xc bit 0 is set each tick from the pad's held bit 8, the back button
  (FUN_1403b2340; cleared every tick by FUN_1403d7f00; the pad's +0 is held, +8 pressed, FUN_14039c4c0): holding the
  button keeps the dash going, as in the executable.
- The deck's press (FUN_1403b1f10 → FUN_1403b21d0) asks the manager's vtable +0x20 (FUN_1403b1e90 → FUN_1403b6950 →
  FUN_1403ba070) whether the cursor takes the command. Commands 0x246 and 0x247 (flags 0x111) are taken only in a free
  window: ranges 0..2 (obj+0x18c bits 2..4), with flag 0x100 range 0xe, with flag 0x80 clear range 0xb or 0x32, never
  in range 0x28 (FUN_14040d810's bits). The ship's motions 0 and 0x99 lie in ranges 0 and 1 throughout; the dash
  (ranges 0x29 and 0x2f) and the warp (range 0x16) in none. The rewrite took the press in any motion, so tapping the
  button restarted the dash before it ended, without limit.

## Changes

- `main/src/world_map/effects.rs`: unbound object elements keep their own transform; bound ones follow their bone
  with flags 2, 4 and 0x100 and the 0.1-tick wait; motion-held elements end by 0x80 / 0x40 (`MotionEnd`).
- `main/src/world_map.rs`: the drawn pose's bone matrices (`PosedBones`) give the bone codes' matrices
  (`bone_matrix`); the cursor's push (`cursor_push`, `push_body`) adds to its displacement before the map's
  collision; the warp hides the ship and turns its push off; the dash ends at the loop start
  (`cursor::dash_over`); the deck's press goes through `cursor::takes_command` with the motion's active ranges
  (`active_ranges`), and a refused press is logged. Tour aid `KH2RW_WM_FX_SKIP=<pax>:<element>,...|all`.
- `game/world_map/src/cursor.rs`: `dash_over`, `takes_command`.

## Checks

| Check | Result |
| --- | --- |
| `cargo test --locked` (1603 passed, 0 failed), `cargo build --locked`, smoke `--frames 180` | PASS |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | FAIL on `main` before this change, in `test_room/magic_tour.rs` (T560: one line rustfmt rewraps, one `manual_is_multiple_of`); not this task's file, left as it is. With that file patched in the working tree only, clippy PASS; this task's files are rustfmt-clean |
| Unit tests: a bound element on its bone (flags 4, 0x100), the motion ends, the dash's end and hold, the free windows, a symbol holding the cursor off | PASS |
| `wm --all-worlds --autoplay` before (`base1`) and after (`run6`) | PASS: the symbols' element 3 now start at their PAX places (Twilight Town 4083, −60, 3811); the cursor's elements start on bone 2; a tapped dash runs ticks 370..410 (was 370..490); the cursor is pushed off Twilight Town's cylinder at its arrival (tick 1, 377 units) and when it dashes into it (tick 371); the warp hides it and it is pushed out to the cylinder's edge on the tick after (tick 830) |
| `wm --at 0,11000` at The World That Never Was (`eh-base`, `eh-r3`) | PASS: the heart (element 8) hangs above the castle on bone 4; the dash into the world's sphere is pushed back (tick 374) |
| `KH2RW_WM_FX_SKIP=all` at the same place (`eh-nofx`) | The large cyan and white glow cards there remain with no object effect running: they are map geometry, not effects (see Open) |
| A held dash and the deck refusing a press mid-dash with the hand-held controller | NOT RUN (unit tests only; the unattended script presses for two ticks) |
| Side by side with the installed game | NOT RUN: no save on this PC reaches the world map |

## Uncertainty

- [I] Bound elements started before the object's first drawn pose start on its root and follow the bone from the
  next tick; their flag-2 wait counts from that first placement.
- [I] The symbols' held elements are started through FUN_1403b6630, whose owner argument the decompile hides; they
  are treated as the symbol's, like FUN_1403b6670's.
- [I] Flags 8 / 0x10 (the element's colour from the owner's light, FUN_1402c6910 / FUN_1402c6780) and 0x400 (end when
  the owner hides) are not applied; the cursor's elements 0..3 use flag 8 and element 4 flag 0x400.
- [I] FUN_1403ba070's command windows (bits 17 / 21 with +0x638), flag 2's state test and FUN_1403abb20 are not
  applied; no world map motion or command uses them.
- The warp ends at the target's TARGET centre, inside the symbol's push cylinder, so the ship reappears at the
  cylinder's edge, outside the landing sphere. That is what the traced routines give; it is not compared with the
  game, and the warp's end point on the root (T212's [I] for bone 2's TARGET shapes) also matters here.
- The push runs once per tick on the position before the move; the executable's order of objects in its list is
  not kept (the symbols do not move, so it does not matter on this map).

## Open

- The large translucent cyan and white cards around The World That Never Was and east of Twilight Town are map
  geometry (they stay with every object effect off). Whether their look is right (texture region or blending) is
  not checked here.
- The deck's draw while a press is refused (no sound in the executable) and a held-dash run with the controller.

## Verdict

PASS for the change (effects placed and bound as the executable does, the ship held off the worlds, the dash's limit
and refusal), on unit tests and unattended runs. No side-by-side with the game.

## Next

A side-by-side once a save reaches the world map; the map's glow cards.
