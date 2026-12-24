# T1168 — The Gummi menu's World Map enters the map again at the route's entrance (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("keep working through github issues").
Gate: the world map's Gummi menu and the map's entry from a save on the map; no gate moves. Prerequisites: T1157 (the
leave window), T1164. Build identity: local `main` at `daaf6f74` plus this change, Rust 1.99.0 Windows MSVC, a release
build (another thread's uncommitted edits were in the working tree; this change touches none of their files). Source:
the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_140153160, FUN_140151b20, FUN_140154e20, and the tables at
  0x1405b15e8 and 0x1405b1900;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\re1` .. `re5` (`wm.sh`, `gummi-menu.sav`,
  `KH2RW_GUMMI_KEYS`, `KH2RW_CHAIN`, `KH2RW_SAVE_DIR`).

## What was left

T1157 built the leave window. Its Yes closed the Gummi menu and left the map running where it was. #164 named the
map's re-entry at entrance 13 and the route as still to do.

## What the game does

- Yes in the leave window (FUN_14024e4e0) runs FUN_140153160: world 0xf, area 0, and the entrance from the table at
  0x1405b15e8 at the current route (DAT_1409a8788, FUN_140151b20): 13..21 for routes 1..9. The world map area is
  entered again at that entrance. A flight's return uses the same place.
- The entrances a field leaves to the map by come from the (entrance, world) table at 0x1405b1900 (FUN_140154e20);
  13, 14 and 15 are also worlds 9, 13 and 17's entrances there.

## Changes

- `world_map`: Yes on World Map sets `reenter`. When the map closes, it writes the hand-over save at the route's
  place and starts the map part again with its own other arguments (`reenter_map`; an unattended run's capture
  folder is left out).
- The hand-over save made from the loaded save (no field hand-over) is moved to the route's place: world, area and
  entrance. Before this change it stayed where it was loaded, for the flight's return too.
- The map's launch: a save on the map itself enters at the save's entrance. Before, the entrance was found through
  the world-to-entrance table, which has no row for 16..21, so routes 4..9 came back to entrance 1.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `re2`: route 1's menu, down, down, decide, Left, decide, with `KH2RW_CHAIN=1` | PASS. `Chosen(Top(WorldMap))`, the menu closes at 688, `map_reenter` route 1 entrance 13 with the save; the map loads again at entrance 13. The hand-over save holds world 15, area 0, entrance 13 |
| `re3`: that save alone, without `--at` | PASS. Entrance 13; the cursor at (5443, −400, −6019), by route 1's gate (5458, −800, −5744) |
| `re4` / `re5`: the same keys unattended without the chain, this build and the one before | PASS. No re-entry in an unattended run without the chain; both exit 0 |
| The chain's first process exit code | 1, because the test's keys and `--decide` repeat in the map that opens again, and its third run finds its capture folder in use. Not a fault of the change |
| Routes 4..9 (entrances 16..21) | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The game changes area in one process with its own fade. In the game's window the rewrite's host loads the next
  part in place; its fade is the host's.
- `from` (the world the map says the player left) for entrance 13..15 reads worlds 9, 13 and 17 from the same table,
  as the game's table does.

## Verdict

PASS at run level for route 1's re-entry.

## Next

#164: the EX prompt's button glyph; the rest of the list.
