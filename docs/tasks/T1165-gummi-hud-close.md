# T1165 — The Gummi flight's HUD closes at the goal (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("keep working through github issues").
Gate: the Gummi flight HUD only; no gate moves. Prerequisites: T903 (the flight HUD), T1131 (MENU_RANK), T901 (the
goal sequence). Build identity: local `main` at `a6903c1d` plus this change, Rust 1.99.0 Windows MSVC, a release build
(another thread's uncommitted edits were in the working tree; this change touches none of their files). Source: the
selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): the flight's task FUN_1401e1ba0, FUN_140211820, FUN_140211870,
  FUN_1402118b0, FUN_140211930, FUN_140211b80, FUN_140211bd0, FUN_140233dc0, FUN_140234bc0, MENU_MEDAL's
  FUN_140233eb0, MENU_SCORE's FUN_140234e50, MENU_GAUGE's FUN_140235a10, MENU_RANK's FUN_140232f30 and
  FUN_140232eb0, the sprite's FUN_1401f38f0, FUN_1401f33e0, FUN_1401f3080, FUN_1401f3d60, the constant DAT_1405b5738;
- for the issue's other open item: the callers of FUN_1401f0160 (the rail's matrix list), with the classes named from
  their vtables' type descriptors;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\hc1`, `hc2` (`gummi.sh`, route 1-1 autoplay).

## What was left

T903 listed the HUD's close (state 3) as not built: the medal gauge, the score and the HP gauge stayed on screen
through the clear sequence.

## What the game does

- The flight's task (FUN_1401e1ba0) goes to phase 0xe when the rail reaches its goal (FUN_1401e8c80). That phase
  starts the goal event (FUN_1402104b0) and closes the HUD (FUN_140211820): MEDAL, SCORE, GAUGE, RANK and the object
  at DAT_14072c580 are set to state 3. The ship's loss (phase 10) closes it the same way.
- In state 3, MEDAL, SCORE and GAUGE run no frame. Once, they give every part a fade (FUN_1401f38f0(part, 20.0)):
  +0x1c4 = the part's alpha (+0x1c0, the one FUN_1401f3d60 last set) / 20.
- Each tick a fading part's alpha falls by that step, to 0, and its colour is (1, 1, 1, alpha) (FUN_1401f33e0,
  FUN_1401f3080). Its animation keeps playing.
- MENU_RANK's state 3 releases its parts at once (FUN_140232eb0).

## Changes

- `visual::gummi_hud::FlightHud::close`: the rank's parts are killed; every other part gets a twentieth of its alpha
  as its fade a tick. Once closed, `tick` only plays the parts and fades them.
- `gummi_flight::hud`: the HUD is closed on the tick the goal is reached (logged `gummi_hud_close`).

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p visual --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `hc2`: route 1-1 autoplay, goal at tick 8817, captures 8810 / 8822 / 8828 / 8840 | PASS. At 8810 the HUD is up (the medal and score dimmed, the ship in their corner); at 8822 and 8828 the gauge and the dimmed parts are fading; by 8840 the HUD is gone |
| The ship's loss closing the HUD | NOT RUN: the rewrite ends the flight at once when the ship is destroyed (its failure screens are not built) |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The object at DAT_14072c580 (closed with the others) is not built, so it is not closed here.
- The rewrite's HUD reads the flight after its tick, so the close lands on the goal's tick; the game's order within
  that frame was not compared.

## Found for the issue's other open item

The other users of the rail's matrix list (FUN_1401f0160) are the ship's own weapons gb::PLAYER_SEARCHING and
gb::PLAYER_HOMING (scale 2.0 for kind 0x47, else 1.0), a ship effect started by FUN_1401fe060 / FUN_1401fe860 /
FUN_1401ff630, and FUN_140228fc0. The rewrite's ship fires only its basic gun, so none of them is reached yet.

## Verdict

PASS for the change: the HUD fades out over 20 ticks at the goal.

## Next

#142: the ship's other weapons (PLAYER_SEARCHING, PLAYER_HOMING) with the Garage's parts; MENU_ITEM; the gauge's
remaining parts.
