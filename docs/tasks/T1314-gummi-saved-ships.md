# T1314: Saved Gummi ships fly from the save (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode), follows T1313. |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1199 (ship select pages), T1256, T1313. |
| **Build/source identity** | local main after 41ac3342; installed Steam KH2FM PC exe, selected source validated at every run (source manifest 02). |

## Why

Ship select's first page lists the save's own ships (save +0x55a0 flag, 18 ships of 0x710 bytes from +0x160;
FUN_14024f620). Choosing one flew the default ship: the world map dropped it ("[Not built] a custom ship's plans live
in the save"), and the flight took its HP and reach from `planset.bin` entry 0 and its body from the Highwind
blueprint.

## Changes [Rewrite]

- World map: ship select's `Ship::Custom(k)` is kept (`ship_custom`) and handed to the flight as `--custom <k>`; the
  flight hands it back with its result (`--gummi-custom`) so Retry flies it again (as T1313 does for plans).
- Flight: the flown blueprint's bytes are resolved once: the saved ship from the handed save (`--wm --load-image`)
  for `--custom`, the planinfo plan for `--plan`. The ship's HP and pick-up reach (FUN_1401fb8b0 -> FUN_14052e5d0)
  and its body and parts (`body::load`) all come from that blueprint. With neither, the planset entry and Highwind
  body stay as before. A saved ship missing from the handed save is logged and the default flies.
- Before this, a chosen planinfo plan already gave the body but HP and reach still came from planset entry 0; now
  they follow the plan too.

## Runs

Private: `kh2-issues-out/pass-20261215/runs`. The test save is the earlier Gummi menu save with planinfo plan 37
copied into saved ship 0 and re-sealed (`mkship.py`, private).

| Run | Arguments | Result |
|---|---|---|
| `cs0` | route 1-1, no ship | planset entry 0, HP 177; body 238 corners, 7 of 7 parts |
| `cs1` | route 1-1, `--custom 0` with the test save | saved ship 0, HP 1468; body 1000 corners, 10 of 10 parts |

## Checks

- rustfmt --check on the changed files: PASS.
- cargo build --release -p main --locked: PASS.
- Tests: none cover this; the runs are the check.

## Uncertainty

- The test ship is a planinfo plan copied into a save slot, not one built in the game's own garage; a real saved ship
  may use fields the planinfo plans leave at zero. NOT RUN on a real garage save.
- Captures at 60 and 300 were covered by the opening tips window; the body was checked by its log, not by eye.
- A saved ship's Teeny ships are not flown (the rewrite has none).

## Verdict

PASS at build and unattended-run level; a real garage ship NOT RUN.

## Next

The rest of #142: the parts' motions (propellers, guns), the ship pictures and the 3D preview.
