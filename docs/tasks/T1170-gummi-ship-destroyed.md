# T1170 — The Gummi ship destroyed: the orbit camera, the white-out and the game-over list (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: the Gummi flight's failure; no gate moves. Prerequisites: the flight
(T438, T900-T903), the after-clear list (T369-T376), T1168. Build identity: local `main` at `77a385a8` plus this
change, Rust 1.99.0 Windows MSVC, a release build (another thread's uncommitted edits were in the working tree; this
change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was
only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_1401ff340, FUN_1401ff4f0, FUN_1401fe240, FUN_1401ffdd0,
  FUN_1401ffe50, FUN_140225e30, FUN_1401e1ba0 (the battle phases), FUN_140211160, FUN_140211260, FUN_1401e26c0,
  FUN_1401e3940, FUN_1401e24c0, FUN_1401e2810, FUN_1401e2c40, FUN_140141270, FUN_140141320, FUN_14013f850,
  FUN_14013f900, FUN_140142080, FUN_1401e8140, FUN_1401e8300, FUN_14020f220, FUN_14020f3b0, FUN_14020f4f0,
  FUN_14020f580, FUN_14020f630, FUN_140212020, FUN_140212450, FUN_1401e2210, FUN_1401e21f0, FUN_1401e1630,
  FUN_1401e17d0, FUN_140151770, FUN_140150ca0, FUN_1402e4680, FUN_1402f0450, FUN_1402f0a20, and the tables at
  0x1405b1510, 0x1405ba170, 0x1405ba9f8, 0x1405baa00 and 0x1405baa78;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\gd1` .. `gd3` (`gummi.sh`) and `gl1` .. `gl3` (`wm.sh`,
  `gummi-menu.sav`, `KH2RW_GUMMI_KEYS`).

## What was left

The flight ended the moment the ship's HP ran out and handed nothing back ("[Not built] The failure's screens").

## What the game does

- A hit that empties the HP (FUN_1401ff340 / FUN_1401ff4f0) sets the ship's flag 0x10; while it is set, later hits do
  nothing. The ship's update (FUN_1401fe240) then plays the explosion effect, breaks the parts and takes state 4 (or
  state 5, coming back, while the HP's +0x40 is above 0).
- The flight's manager (FUN_1401e1ba0) sees state 4 in phase 8 and goes to phase 10 instead of the goal's 0xe: it
  closes the HUD (FUN_140211820) and runs FUN_140211160 until it returns 0:
  - state 0: the camera's mode 4 (FUN_1401e26c0, FUN_1401e3940);
  - state 1, after 60 ticks: the music fades (FUN_140212020(6), 600 of the engine's units; built in T1172), the sound
    0x1e0 changes (FUN_140212450) and the screen fades to white over 60 ticks (FUN_14020f580);
  - state 2, after 60 more: fader entry 1 with length 0 and colour 0 (its opacity is 0 / 0 and draws nothing);
  - state 3, after 70 more: done. The mode becomes 0x34 (FUN_1401e2210).
- Mode 4's camera (FUN_1401e2810) runs after the rail camera, which holds its turn and distance while the ship is
  destroyed. It turns the eye about the look point, in the rail's frame, by a Y turn of 1 to 1.5 degrees a tick and a
  Z turn of 0.1 to 0.5 degrees a tick, each with a random sign (four draws of DAT_140783ca0). It also moves the eye
  out by 1 a tick. Past 200 out, or a Z turn past 50 degrees, that rate falls by 0.9 each tick.
- Modes 0x34 and 0x35 open the same three-row list (FUN_1402f0a20, `gm_ps.2ld`). 0x34 uses the texts 0x37d1..0x37d3
  (Continue, Gummi Menu, World Map). Row 1 restarts the same flight through the exit callback: FUN_1401e21f0 for 0x34,
  FUN_1401e17d0 for 0x35, both reaching FUN_1401e1630.

## Changes

- `gummi::goal::Failure`: FUN_140211160's states and waits, stepping `Orbit`, `FadeOut` and `Menu`.
- `gummi::rail::Orbit`: FUN_1401e3940 / FUN_1401e2810. `Camera::held` holds the rail camera's turn and distance.
- `gummi::ship::Ship::hit`: a destroyed ship takes no more hits.
- `gummi_flight::fx`: the destruction starts element 2 of the battle container on the ship's matrix, as the hit
  starts element 1 (FUN_1401fe240: FUN_1402c6e00(container, 2, start, 1, 0, 0)).
- `gummi_flight`: a destroyed ship runs the sequence. The HUD closes, the camera holds and orbits, and the screen
  fades to white. No goal can start. At the end the flight hands back to the world map with a ninth result field: 1
  means failed.
- `world_map`: a failed flight opens the game-over list (`gummi_list::Kind::GameOver`) instead of the result panel.
  Row 1 of either list starts the same flight again (it went back to the map before); rows 2 and 3 work as before.
- Tour aid `KH2RW_GUMMI_DESTROY=<tick>`: the ship takes a hit of its whole HP on that tick.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p gummi -p main --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `gd3`: route 1-1 unattended, `KH2RW_GUMMI_DESTROY=1000`, captures 990..1200 | PASS. Destroyed at 1000 (HP 0, kind 4), HUD closed, `Orbit` 1000, `FadeOut` 1061, `Menu` 1194. The captures show the camera turned off the rail view at 1030, the white-out under way at 1080, and white at 1130 and 1180 |
| `gd4`: the same, captures 1002..1030 | PASS. Elements 1 (the hit) and 2 start at 1000 at the ship's place; the captures show the destruction's lightning burst there |
| `gd2`: the same at tick 400 | No hit: the unattended dodge's invincibility runs then (the hit is turned away, as for any hit) |
| `gl1`: the map with `--gummi-result 1:1:0:0:0:0:0:0:1`, decide | PASS. The game-over list opens at tick 1 with Continue / Gummi Menu / World Map; result 1 logs `gummi_flight_start` again (route 1, level 1) |
| `gl2` / `gl3`: down down decide, down decide | PASS. Result 3 closes the list; result 2 opens the Gummi menu |
| The flight → map → flight chain outside an unattended run | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The game shows the list over the flight's white screen. Here the world map's process shows it over the list's own
  black backdrop.
- The parts' break (FUN_1401fa630), the music's fade and the sound 0x1e0 change are not built. The flight draws no
  ship model, so element 2's base is the ship's place on the rail frame's axes, without its roll or bank, as the
  hit's.
- State 5 (the ship comes back, FUN_140211450 / FUN_140211930) is not modelled: what the HP's +0x40 counts was not
  traced.
- The stage keeps moving along the rail during the sequence. None of FUN_1401ffdd0's callers stops it, but the
  stage's own update was not read for this.
- After a failure nothing is saved. FUN_1402098e0 fills the result block (score, route, level), but no write to the save
  was traced for mode 0x34.

## Verdict

PASS at run level for the sequence and the list; the chain outside an unattended run NOT RUN.

## Next

#142: state 5's return; the flight's music.
