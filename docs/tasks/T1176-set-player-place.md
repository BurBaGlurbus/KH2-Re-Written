# T1176 — A spawn set's player entity also places the player (#194)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: Agrabah's carpet ride; no gate moves. Prerequisites: T1171. Build
identity: local `main` at `4e7fc539` plus this change, Rust 1.99.0 Windows MSVC, a release build (another thread's
uncommitted edits were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM
build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- the plain-Ghidra decompile of FUN_1403a7cb0 read for T1171;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\al5b` (before), `al5c` and `al5d` (after) (`room.sh`,
  `carpet-al05.json`, `KH2RW_AREA_ENEMIES=1`).

## What was left

T1171 made a set's player entity Sora's body but left him at the entrance ("FUN_1403a7cb0 also places the player at
the entity's position and turn. Here Sora keeps the entrance's place").

## What the game does

FUN_1403a7cb0, which makes the player as the set's entity, stands it on the entity's place and turns it as the entity
is turned.

## Changes

- `test_room::area_enemies::player_body`: Sora stands on the entity's place (engine → scene: `[x, -y, -z]`) and takes
  its turn (scene yaw `π − Y`). The log `area_player_body` now has `position` and `yaw`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --locked -- -D warnings`; `rustfmt --check` on the touched file | PASS |
| release build | PASS |
| `al5c`: al05 program 62, 160 frames, captures at 20, 60 and 150 | PASS. `area_player_body` 1279 at 30 with position (300, 25000, 3300) and yaw −π; the ride starts at 31. The fight camera's anchor moves with him: (300, 25000, 3300) here, (−38, 22400, 241) at the entrance in `al5b` |
| `al5d`: the same, 620 frames, captures at 250, 400 and 600 | PASS. The view from far above is the mission's start shot (AL05_MS203's overlay, to 596). At 600 the room's camera is back and shows Sora on the carpet above the palace's domes |
| Compared with the installed game | NOT RUN |

## Uncertainty

- Whether the ride's own update keeps him at that height or brings him to the carpet's floor was not checked beyond
  the first frames.
- T1171's note that the fight's camera is not built was wrong: the view from above is the start shot, and the field camera follows Sora once it ends.

## Verdict

PASS at run level for the place and turn, seen at 600.

## Next

#194: a run through the end of AL05_MS203 into the next place.
